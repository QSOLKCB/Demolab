// SPDX-License-Identifier: Apache-2.0
// Store-only ZIP for the bounded bank. Fixed DOS timestamp, ASCII names from
// Rust and no platform metadata make downloads reproducible.
function bankZip(jobs){
  const files=jobs.map(job=>[job.id+'.wav',invoke(job).wav]);
  files.push(['jobs.jsonl',new TextEncoder().encode(jobs.map(j=>JSON.stringify(j)+'\n').join(''))]);
  return assetZip(files);
}

// Entry names come only from validated IDs or compiler-generated file names.
function assetZip(entries){
  const text=new TextEncoder(),files=[],directory=[];
  let offset=0,dirSize=0;
  const table=Uint32Array.from({length:256},(_,i)=>{
    for(let j=0;j<8;j++)i=(i>>>1)^((i&1)?0xedb88320:0);
    return i;
  });
  function add(filename,bytes){
    const name=text.encode(filename);
    let crc=0xffffffff;
    for(const b of bytes)crc=(crc>>>8)^table[(crc^b)&255];
    const local=new DataView(new ArrayBuffer(30));
    local.setUint32(0,0x04034b50,true);
    local.setUint16(4,20,true);
    local.setUint16(12,33,true);
    local.setUint32(14,~crc,true);
    local.setUint32(18,bytes.length,true);
    local.setUint32(22,bytes.length,true);
    local.setUint16(26,name.length,true);
    const entry=new DataView(new ArrayBuffer(46));
    entry.setUint32(0,0x02014b50,true);
    entry.setUint16(4,20,true);
    new Uint8Array(entry.buffer,6,26).set(new Uint8Array(local.buffer,4));
    entry.setUint32(42,offset,true);
    files.push(local,name,bytes);
    directory.push(entry,name);
    offset+=30+name.length+bytes.length;
    dirSize+=46+name.length;
  }
  for(const [name,bytes] of entries)add(name,bytes);
  const end=new DataView(new ArrayBuffer(22));
  end.setUint32(0,0x06054b50,true);
  end.setUint16(8,entries.length,true);
  end.setUint16(10,entries.length,true);
  end.setUint32(12,dirSize,true);
  end.setUint32(16,offset,true);
  return new Blob([...files,...directory,end],{type:'application/zip'});
}

let inventory,layerId,noiseId;
function setupFoundry(){
  inventory=invoke({op:'patches'});
  for(const {id} of inventory.patches)$('noisePatch').add(new Option(titleCase(id),id));
  for(const id of inventory.surfaces)$('surface').add(new Option(titleCase(id),id));
  for(const id of inventory.sources)$('osc').add(new Option(titleCase(id),id));
}

function slider(id,out,value,unit){
  const node=$(id);
  node.value=value;
  node.oninput=()=>{
    $(out).textContent=node.value+unit;
    node.style.setProperty('--p',(Number(node.value)-node.min)*100/(node.max-node.min)+'%');
  };
  node.oninput();
}

// The plan gives exact gate lengths. Draw the squared attack and release
// as quadratic curves. A sustained layer spans the full strip.
function envelope(event,frames){
  const x=event.at*300/frames,w=event.frames*300/frames;
  const a=event.attack_frames*300/frames,r=event.release_frames*300/frames;
  const h=event.level*.3;
  const path='M'+x+' 32 q'+a/2+' 0 '+a+' '+(-h)+' H'+(x+w-r)+' q'+r/2+' '+h+' '+r+' '+h+' Z';
  return '<svg viewBox="0 0 300 34" preserveAspectRatio="none" aria-hidden="true"><path d="'+path+'"/></svg>';
}
function drawParticles(cue,event,modify){
  const cloud=event.particles;
  $('particlePanel').hidden=!cloud;
  if(!cloud)return;
  for(const [id,key] of [['grainRate','density'],['grainDecay','decay_ms'],['grainScatter','scatter'],['grainHardness','hardness']]){
    const field=$(id);
    field.value=cloud.settings[key];
    field.onchange=()=>modify(l=>{
      if(!field.value||!field.checkValidity())throw Error('Choose a value from '+field.min+' to '+field.max);
      l.particles={...cloud.settings,[key]:Number(field.value)};
    });
  }
  const bins=$('particleBins'),out=$('particleReadout');
  bins.replaceChildren();
  const top=Math.max(...cloud.onset_bins);
  out.textContent='Strike count · Select an interval to seek in the scene';
  cloud.onset_bins.forEach((count,i)=>{
    const start=cue.at+event.at+Math.min(event.frames-1,Math.ceil(i*event.frames/cloud.onset_bins.length));
    const b=document.createElement('button');
    b.style.setProperty('--height',100*count/top+'%');
    b.title='Frame '+start+' · '+count+(count===1?' strike':' strikes');
    b.setAttribute('aria-label',b.title);
    b.onfocus=b.onmouseenter=()=>out.textContent=b.title;
    b.onclick=()=>{stop();frame=start;showTime(current,frame);inspectCursor();out.textContent=b.title};
    bins.append(b);
  });
  $('resolved').textContent=cloud.count+' strikes · '+(cloud.life_frames/48).toFixed(2)+' ms decay';
  $('layerHint').textContent='Rate sets the body pitch. Scatter varies timing and pitch. Hardness adds a higher resonance.'+
    (cloud.life_frames<cloud.settings.decay_ms*48?' Decay shortened to fit the layer and two strike intervals.':'');
}

function drawFoundry(cue){
  const s=cue?.sound;
  $('foundry').hidden=s?.kind!=='noise';
  if($('foundry').hidden){noiseId=null;return}
  if(cue.id!==noiseId){layerId=null;noiseId=cue.id}
  const patch=inventory.patches.find(p=>p.id===s.patch);
  const single={format:current.recipe.format,seed:current.recipe.seed,name:cue.id,cues:[{...cue,at:0}]};
  const frozen=invoke({op:'freeze',recipe:single}).cues[0].sound;
  const track=invoke({op:'plan',recipe:single}).plan.tracks[0];
  const layers=frozen.layers;
  const layer=layers.find(l=>l.id===layerId)||layers[0];
  layerId=layer.id;
  const eventFor=l=>track.events.find(e=>e.id===l.id);
  const event=eventFor(layer);
  const edit=fn=>change(r=>fn(r.cues.find(c=>c.id===cue.id)));
  const modify=fn=>edit(c=>{
    c.sound.layers=structuredClone(layers);
    fn(c.sound.layers.find(l=>l.id===layer.id),c.sound.layers);
  });
  const run=fn=>{try{fn()}catch(error){setHint(error.message,true)}};
  $('takes').replaceChildren();
  for(const item of current.recipe.cues.filter(c=>c.sound.kind==='noise')){
    const b=document.createElement('button');
    b.textContent=titleCase(item.id);
    b.title=item.id+' · '+item.sound.patch;
    b.setAttribute('aria-pressed',item.id===cue.id);
    b.onclick=()=>{stop();chosen.sfx=item.id;drawControls()};
    $('takes').append(b);
  }
  $('noisePatch').value=s.patch;
  $('noisePatch').onchange=()=>edit(c=>{
    layerId=null;
    c.sound={kind:'noise',patch:$('noisePatch').value,variation:s.variation};
  });
  $('surfaceBox').hidden=s.patch!=='footstep';
  $('surface').value=s.surface??'concrete';
  $('surface').disabled=!!s.layers.length;
  $('surface').onchange=()=>edit(c=>c.sound.surface=$('surface').value);
  drawDrive(cue,track,edit);
  $('throttleBox').hidden=!patch.motor;
  slider('throttle','loadPct',s.throttle??inventory.default_throttle,'%');
  $('throttle').onchange=()=>edit(c=>c.sound.throttle=Number($('throttle').value));
  $('noiseDuration').min=patch.looped?250:20;
  $('noiseDuration').value=s.duration_ms??patch.duration_ms;
  $('noiseDuration').onchange=()=>edit(c=>c.sound.duration_ms=$('noiseDuration').value?Number($('noiseDuration').value):null);
  $('variation').value=s.variation;
  $('variation').onchange=()=>edit(c=>c.sound.variation=Number($('variation').value));
  $('nextTake').disabled=s.variation===4294967295;
  $('nextTake').onclick=()=>edit(c=>c.sound.variation++);
  const variants=count=>invoke({op:'variants',recipe:single,count}).jobs;
  const audition=recipe=>play(render(recipe,cue.bus||'sfx'),0,false,null,.2);
  $('hearNoise').onclick=()=>run(()=>audition(single));
  $('hearLayer').onclick=()=>run(()=>{
    const copy=structuredClone(single);
    copy.cues[0].sound.layers=[layer];
    audition(copy);
  });
  $('saveNoise').onclick=()=>run(()=>{
    const job=variants(1)[0];
    download(invoke(job).wav,'audio/wav','.wav',{recipe:single,solo:job.id});
  });
  $('bank').onclick=()=>run(()=>{
    const jobs=variants(Number($('quantity').value));
    download(bankZip(jobs),'application/zip','.zip',{recipe:single,solo:jobs[0].id+'-bank'});
    setHint('Exported '+jobs.length+' WAVs and jobs.jsonl');
  });
  $('layerCount').textContent=layers.length+' layers · '+(s.layers.length?'Edited':'Preset');
  $('noiseMode').textContent=(s.drive?'Trace':patch.looped?'Loop':'One-shot')+' · '+track.frames.toLocaleString('en-US')+' frames';
  $('layers').replaceChildren();
  for(const [i,l] of layers.entries()){
    const btn=document.createElement('button');
    btn.setAttribute('aria-pressed',l===layer);
    btn.style.setProperty('--ink-layer',['#6fe6ce','#acb2ff','#ffad74','#d4fa85'][i%4]);
    const caption=document.createElement('span'),level=document.createElement('span');
    caption.textContent=titleCase(l.id);
    level.textContent=l.level+'%';
    btn.append(caption);
    btn.insertAdjacentHTML('beforeend',envelope(eventFor(l),track.frames));
    btn.append(level);
    btn.onclick=()=>{layerId=l.id;drawFoundry(cue);$('layers').children[i].focus({preventScroll:true})};
    $('layers').append(btn);
  }
  $('layerName').textContent=layer.id;
  $('resolved').textContent=patch.looped
    ?event.cycles+' cycles · '+(event.cycles*rate/event.frames).toFixed(1)+' Hz'
    :event.hz+' → '+event.end_hz+' Hz · '+(event.frames/48).toFixed(1)+' ms';
  $('endBox').hidden=$('gate').hidden=patch.looped;
  $('layerHint').textContent=patch.looped
    ?'Enable Loop for continuous playback. Rates resolve to whole cycles.'
    :'Start and span use cue time. Attack and release use layer time.';
  if(s.patch==='footstep'&&s.layers.length)$('layerHint').textContent+=' Reset layers to change surface.';
  drawParticles(cue,event,modify);
  $('osc').querySelector('[value=particles]').disabled=!!s.drive;
  slider('layerLevel','levelPct',layer.level,'%');
  slider('layerPan','panPct',layer.pan,'');
  const fields={osc:'source',layerHz:'hz',endHz:'end_hz',pulseHz:'pulse_hz',layerStart:'start_pct',
    layerSpan:'span_pct',layerAttack:'attack_pct',layerRelease:'release_pct',layerLevel:'level',layerPan:'pan'};
  for(const [id,key] of Object.entries(fields)){
    const node=$(id);
    node.value=layer[key]??'';
    node.onchange=()=>modify(l=>{
      if(!node.value&&id!=='endHz')throw Error('Enter a value for '+key);
      l[key]=id==='osc'?node.value:node.value===''?null:Number(node.value);
      if(id==='osc'&&l.source!=='particles')delete l.particles;
      if(id==='layerHz'&&patch.looped)l.end_hz=null;
      if(id==='layerStart')l.span_pct=Math.min(l.span_pct,100-l.start_pct);
      if(id==='layerAttack')l.release_pct=Math.min(l.release_pct,100-l.attack_pct);
      if(id==='layerRelease')l.attack_pct=Math.min(l.attack_pct,100-l.release_pct);
    });
  }
  $('resetLayers').disabled=!s.layers.length;
  $('resetLayers').onclick=()=>edit(c=>{c.sound.layers=[];layerId=null});
  $('duplicate').disabled=layers.length>=inventory.max_layers;
  $('duplicate').onclick=()=>modify((l,list)=>{
    let i=1;
    while(list.some(v=>v.id==='layer'+i))i++;
    layerId='layer'+i;
    list.push({...l,id:layerId,level:Math.floor(l.level/2)});
  });
  $('removeLayer').disabled=layers.length===1;
  $('removeLayer').onclick=()=>modify((l,list)=>list.splice(list.indexOf(l),1));
}

// A join is the difference ending at the selected frame. Do not include
// that difference in either neighbouring maximum.
function joinMetrics(take,at){
  let sum=0;
  const channels=[0,1].map(ch=>{
    const x=i=>take.pcm[2*i+ch];
    let dc=0,power=0,near=0;
    for(let i=0;i<take.frames;i++){dc+=x(i);power+=x(i)**2}
    sum+=power;
    for(let i=Math.max(1,at-240);i<=Math.min(take.frames-1,at+240);i++){
      if(i!==at)near=Math.max(near,Math.abs(x(i)-x(i-1)));
    }
    return {dc:dc/take.frames,rms:Math.sqrt(power/take.frames),
      step:at>0&&at<take.frames?Math.abs(x(at)-x(at-1)):null,near};
  });
  return {channels,rms:Math.sqrt(sum/take.pcm.length),peak:take.peak,clipped:take.clipped,
    sha256:take.wav_sha256,recipe:take.recipe,select:take.solo};
}

function drawDrive(cue,track,edit){
  $('revs').hidden=!inventory.patches.find(p=>p.id===cue.sound.patch).motor;
  if($('revs').hidden)return;
  const d=cue.sound.drive,points=d?.points||[],n=track.frames;
  const mode=$('driveMode'),ramp=$('driveRamp'),list=$('drivePoint');
  mode.value=d?.mode||'steady';
  mode.disabled=track.events.some(e=>e.particles);
  mode.title=mode.disabled?'Replace particle layers before recording a drive':'';

  mode.onchange=()=>edit(c=>{
    if(mode.value==='steady'){delete c.sound.drive;return}
    c.sound.drive={mode:mode.value,ramp_ms:mode.value==='direct'?0:10,
      points:d?.points??[100,0,40].map((throttle,i)=>({frame:Math.floor(n*(i+1)/4),throttle}))};
  });
  ramp.disabled=d?.mode!=='continuous';
  ramp.value=d?.ramp_ms??0;
  ramp.onchange=()=>edit(c=>{
    if(!ramp.value||!ramp.checkValidity())throw Error('Choose a ramp between 0 and 100 ms');
    c.sound.drive.ramp_ms=ramp.valueAsNumber;
  });
  const index=Math.min(Number(list.value),points.length-1);
  list.replaceChildren(...points.map((p,i)=>new Option('#'+(i+1)+' · '+p.frame,i)));
  list.selectedIndex=index;
  list.disabled=!points.length;
  list.onchange=()=>drawDrive(cue,track,edit);
  const point=points[index];
  for(const [id,key] of [['driveFrame','frame'],['driveTarget','throttle'],['driveLoad','load']]){
    const field=$(id);
    field.disabled=!point;
    field.value=point?.[key]??'';
    field.onchange=()=>edit(c=>{
      if(!field.checkValidity()||(!field.value&&key!=='load'))throw Error('Check '+key+' range');
      c.sound.drive.points[index][key]=field.value===''?null:field.valueAsNumber;
    });
  }
  $('driveFrame').max=n-1;
  $('driveView').hidden=!d;
  if(!d)return;
  const next=Math.floor(((point?.frame??-1)+(points[index+1]?.frame??n))/2);
  $('driveAdd').disabled=points.length>=512||next===(point?.frame??-1);
  $('driveAdd').onclick=()=>edit(c=>{
    c.sound.drive.points.splice(index+1,0,{frame:next,throttle:point?.throttle??40});
    list.add(new Option('',points.length));
    list.selectedIndex=index+1;
  });
  $('driveRemove').disabled=!point;
  $('driveRemove').onclick=()=>edit(c=>c.sound.drive.points.splice(index,1));
  const at=cue.at+(point?.frame??0);
  const A=base&&joinMetrics(base,at),B=joinMetrics(current,at);
  const describe=(label,m)=>label+' · '+m.channels.map(({step,near},i)=>
    (i?'R ':'L ')+(step??'—')+' / '+near).join('    ')+' · RMS '+m.rms.toFixed(1)+' · Peak '+m.peak+' · Clips '+m.clipped;
  $('driveStats').textContent=['Frame '+at+' · absolute step / largest nearby step (±240 frames)',
    A&&describe('A',A),describe('B',B)].filter(Boolean).join('\n');
  function plot(){
    const radius=Number($('driveZoom').value),ch=Number($('driveSide').value);
    const scale=65/Math.max(1,A?.peak||0,B.peak);
    function path(take,colour){
      const coords=[];
      for(let i=Math.max(0,at-radius);i<=Math.min(at+radius,take.frames-1);i++){
        coords.push((450+(i-at)*450/radius)+','+(71-take.pcm[i*2+ch]*scale));
      }
      return coords.length?'<polyline fill="none" stroke="'+colour+'" stroke-width="2" points="'+coords.join(' ')+'"/>':'';
    }
    $('driveWave').innerHTML='<path stroke="#748094" stroke-dasharray="4 5" d="M450 0V142 M0 71H900"/>'+
      (base?path(base,'#ffad74'):'')+path(current,'#6fe6ce');
  }
  $('driveSide').onchange=$('driveZoom').onchange=plot;
  plot();
  const target=.2*Math.min(A?.rms||B.rms,B.rms||A?.rms||0);
  const gain=m=>m.rms?target/m.rms:0;
  $('driveA').disabled=$('driveSave').disabled=!base;
  $('driveA').onclick=()=>play(base,0,true,gain(A));
  $('driveB').onclick=()=>play(current,0,false,gain(B));
  $('driveSave').onclick=()=>download(base.wav,'audio/wav','-A.wav',base);
  $('driveReport').onclick=()=>download(JSON.stringify({at,rate,neighbour_radius:240,
    first_difference:base?firstChange(base,current):null,A,B},null,2),'application/json','.joins.json');
}
