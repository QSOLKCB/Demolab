// SPDX-License-Identifier: Apache-2.0
const $=id=>document.getElementById(id);
const labels=["Speech","SFX","Music"],colours=["#ffad74","#6fe6ce","#b7a2ff"];
const icons=[
  '<rect x="9" y="2" width="6" height="13" rx="3"/><path d="M5 10v2a7 7 0 0014 0v-2M12 19v3M9 22h6"/>',
  '<path d="M2 12h4l3-9 5 18 3-9h5"/>',
  '<path d="M9 17V5l12-3v13M9 9l12-3"/><ellipse cx="6" cy="17" rx="3" ry="2.5"/><ellipse cx="18" cy="15" rx="3" ry="2.5"/>'
];
const art=(inner)=>'<svg class="icon" viewBox="0 0 24 24" aria-hidden="true">'+inner+'</svg>';
const lanes = ['speech', 'sfx', 'music'], rate = 48000;
let current, base, source, context, started, hearing, send, isA=false;
let gen=0, frame=0, loop=false, raf=0;
const chosen = {};
const presets = new Map();

function invoke(request) {
  const { json, wav } = send(request);
  if (!json.ok) throw Error(json.error.path + ' — ' + json.error.message);
  return { ...json.result, wav };
}
function decodePcm(wav) {
    const data=new DataView(wav.buffer,wav.byteOffset+44);
    return Int16Array.from({length:data.byteLength/2},(_,i)=>data.getInt16(i*2,true));
  }
function render(recipe, solo='mix') {
  const normalized = invoke({op:'check',recipe}).recipe;
  if(normalized.mixer||normalized.cues.some(c=>c.spatial||c.bus)){
    const result=invoke({op:'render',recipe:normalized,select:solo,monitor:true});
    const signal=lanes.map(bus=>Int16Array.from(result.meters[bus].envelope.flat()));
    return {...result, pcm:decodePcm(result.wav),recipe:normalized,solo,signal};
  }
  const read = select => invoke({op:'render',recipe:normalized,select});
  // A score-only mix equals its music stem. Avoid rendering the arrangement twice.
  const onlyScore=normalized.cues.every(c=>['tracker','spectral','conductor'].includes(c.sound.kind));
  const stems = lanes.map(bus=>onlyScore&&bus!==solo&&(bus!=='music'||solo==='mix')?null:read(bus));
  const result = solo==='mix' ? read('mix') : stems[lanes.indexOf(solo)];
  const signal=stems.map((stem,i)=>{
    if(!stem&&!(i===2&&solo==='mix'))return new Int16Array(0);
    const {wav}=stem||result;
    const samples=decodePcm(wav), mono=new Int16Array(result.frames);
    for(let i=0;i<mono.length;i++){
      const l=samples[2*i], r=samples[2*i+1];
      mono[i]=Math.abs(l)>Math.abs(r)?l:r;
    }
    return mono;
  });
  return {...result, pcm:decodePcm(result.wav), recipe:normalized, solo, signal};
}
function firstChange(a,b) {
  for(let i=0;i<Math.min(a.pcm.length,b.pcm.length);i++){
    if(a.pcm[i]!==b.pcm[i])return Math.floor(i/2);
  }
  return a.frames===b.frames?-1:Math.min(a.frames,b.frames);
}
function setHint(message,problem=false) {
  $('hint').textContent=message;
  $('hint').classList.toggle('warn',problem);
}
function change(edit) {
  const recipe=structuredClone(current.recipe);
  try {
    edit(recipe);
    commit(render(recipe,current.solo));
  } catch(err) {
    drawControls();
    setHint(err.message,true);
  }
}
function field(parent,caption,node) {
  const group=document.createElement('div'), line=document.createElement('div');
  const label=document.createElement('label');
  group.className='field';
  line.className='label';
  label.htmlFor=node.id;
  label.textContent=caption;
  line.append(label);
  group.append(line,node);
  parent.append(group);
  return line;
}
function drawControls() {
  const focus=document.activeElement?.id;
  $('rack').replaceChildren();
  lanes.forEach((bus,i)=>{
    const cues=current.recipe.cues.filter(c=>c.sound.kind===bus||(i===0&&c.sound.kind==='voice')||(i===1&&c.sound.kind==='noise')||(i===2&&['tracker','spectral','conductor'].includes(c.sound.kind)));
    const cue=cues.find(c=>c.id===chosen[bus])||cues[0];
    if(i===0)drawFactory(cue);
    if(i===1)drawFoundry(cue);
    if(i===2){drawTracker(cue);drawSpectral(cue);drawRun(cue)}
    const strip=document.createElement('div');
    strip.className='strip';
    strip.style.setProperty('--t',colours[i]);
    strip.innerHTML='<h2>'+art(icons[i])+labels[i]+'</h2>';
    $('rack').append(strip);
    const add=document.createElement('button');
    add.textContent='+';
    add.setAttribute('aria-label','Add '+labels[i]);
    add.onclick=()=>change(r=>{
      const fresh=structuredClone(i===0?presets.get('rollcall').cues[0]:i===1?presets.get('foundry').cues[0]:presets.get('relay').cues.find(c=>c.sound.kind===bus));
      let n=1;
      while(r.cues.some(c=>c.id===bus+n))n++;
      fresh.id=bus+n;
      fresh.at=frame;
      r.cues.push(fresh);
      chosen[bus]=fresh.id;
    });
    const pick=document.createElement('select');
    pick.className='pick';
    pick.setAttribute('aria-label',labels[i]+' cue');
    cues.forEach(c=>pick.add(new Option(c.id,c.id)));
    pick.disabled=!cue;
    if(cue)pick.value=cue.id;
    pick.onchange=()=>{chosen[bus]=pick.value;drawControls()};
    strip.firstChild.append(pick,add);
    if(!cue){
      pick.hidden=true;
      const empty=document.createElement('div');
      empty.className='empty';
      const caption=document.createElement('p');
      caption.textContent='Add at the playhead';
      empty.append(caption);
      for(const [label,sound] of [
        [['Voice',{kind:'voice',text:'Relay online!'}],['Cry',{kind:'voice',delivery:'fall'}]],
        [['Foundry',{kind:'noise',patch:'blaster'}],['Pickup',{kind:'sfx',patch:'pickup'}],['Siren',{kind:'sfx',patch:'siren'}]],
        [['Conductor',presets.get('chase').cues[0].sound],['Spectral',presets.get('orbit').cues[0].sound],['Tracker',presets.get('title').cues[0].sound],['Drift',{kind:'music',style:'drift'}]]
      ][i]){
        const button=document.createElement('button');
        button.textContent=label;
        button.onclick=()=>change(r=>{
          let n=1;
          while(r.cues.some(c=>c.id===bus+n))n++;
          chosen[bus]=bus+n;
          r.cues.push({id:chosen[bus],at:frame,sound});
        });
        empty.append(button);
      }
      strip.append(empty);
      return;
    }
    const edit=fn=>change(r=>{
      const take=r.cues.find(c=>c.id===cue.id);
      if(take.sound.kind==='conductor')delete take.sound.frozen;
      fn(take);
    });
    function control(key,caption,options,top,unit='') {
      const sound=Object.hasOwn(cue.sound,key);
      const v=(sound?cue.sound:cue)[key];
      const node=document.createElement(Array.isArray(options)?'select':'input');
      node.id=bus+'-'+key;
      const row=field(strip,caption,node);
      if(Array.isArray(options)){
        for(const option of options)node.add(new Option(option,option));
      }else if(options==='text'){
        node.type='text';node.maxLength=96;
      }else if(options==='number'){
        node.type='number';node.min=0;node.max=top;
      }else{
        node.type='range';node.min=options;node.max=top;
        const out=document.createElement('output');
        row.append(out);
        node.oninput=()=>{
          out.textContent=node.value+unit;
          node.style.setProperty('--p',(Number(node.value)-options)*100/(top-options)+'%');
        };
      }
      node.value=v;
      node.oninput?.();
      node.onchange=()=>{
        if(node.type==='number'&&!node.value){node.value=v;return}
        edit(c=>{(sound?c.sound:c)[key]=typeof v==='number'?Number(node.value):node.value});
      };
    }
    if(cue.sound.kind==='conductor'){
      const label=document.createElement('p');
      label.className='cue-info';
      label.textContent=cue.sound.bars+' bars · '+cue.sound.trace.length+' inputs';
      strip.append(label);
      control('style','Generator',['demoscene','industrial','drift','disco']);
    }else if(cue.sound.kind==='spectral'){
      const label=document.createElement('p');
      label.className='cue-info';
      label.textContent=titleCase(cue.sound.mapping)+' · '+cue.sound.source.values.length+' values';
      strip.append(label);
    }else if(cue.sound.kind==='tracker'){
      const label=document.createElement('p');
      label.className='cue-info';
      label.textContent=cue.sound.patterns.length+' patterns · '+cue.sound.instruments.length+' instruments';
      strip.append(label);
    }else if(cue.sound.kind==='noise'){
      const label=document.createElement('p');
      label.className='cue-info';
      label.textContent=titleCase(cue.sound.patch)+' · Variation '+cue.sound.variation;
      strip.append(label);
    }else if(cue.sound.kind==='voice'){
      const label=document.createElement('p');
      label.className='cue-info';
      label.textContent=titleCase(cue.sound.character)+' · '+(cue.sound.text||titleCase(cue.sound.delivery));
      strip.append(label);
    }else if(i===0){
      control('text','Radio line','text');
      control('pitch','Pitch',65,260,' Hz');
      control('speed','Speed',60,180,'%');
      const convert=document.createElement('button');
      convert.textContent='Open in Voice Factory';
      convert.className='convert';
      convert.onclick=()=>edit(c=>{c.sound={...c.sound,kind:'voice'}});
      strip.append(convert);
    }else if(i===1){
      control('patch','Effect',['laser','explosion','pickup','siren','lock','ignition','hit','jump']);
      control('tone','Tone',50,200,'%');
      control('duration_ms','Duration',20,8000,' ms');
    }else{
      control('style','Generator',['demoscene','industrial','drift','disco']);
      control('bpm','Tempo',60,220,' BPM');
      const group=document.createElement('div');
      group.className='parts';
      ['Bass','Lead','Arp','Drums'].forEach((part,j)=>{
        const btn=document.createElement('button');
        btn.textContent=part;
        btn.setAttribute('aria-pressed',!!(cue.sound.parts & (1<<j)));
        btn.onclick=()=>edit(c=>c.sound.parts^=1<<j);
        group.append(btn);
      });
      strip.append(group);
    }
    control('gain','Level',0,100,'%');
    const more=document.createElement('details');
    more.innerHTML='<summary>Timing, seed &amp; pan</summary>';
    more.open=!!chosen[bus+'-details'];
    more.ontoggle=()=>{if(more.isConnected)chosen[bus+'-details']=more.open};
    strip.append(more);
    function extra(...args){control(...args);more.append(strip.lastChild)}
    extra('at','Start frame','number',1439999);
    extra('seed','Seed','number',4294967295);
    extra('pan','Pan',-100,100);
    if(['music','conductor'].includes(cue.sound.kind)){extra('bars','Bars',1,16);extra('root','Root MIDI',28,55)}
    const remove=document.createElement('button');
    remove.textContent='Remove cue';
    remove.disabled=current.recipe.cues.length===1;
    remove.onclick=()=>change(r=>r.cues=r.cues.filter(c=>c.id!==cue.id));
    more.append(remove);
  });
  drawMixer();
  if(focus)$(focus)?.focus({preventScroll:true});
}
function commit(b) {
  stop();
  current=b;frame=0;
  const entry=Array.from(presets).find(([,r])=>JSON.stringify(r)===JSON.stringify(b.recipe));
  $('custom').textContent=entry?'Custom':b.recipe.name+' · Edited';
  $('scene').value=entry?entry[0]:'custom';
  for(const [i,k] of lanes.entries()){
    $('track'+i).hidden=!b.meters&&b.solo!==k&&((i>0&&b.recipe.cues.every(c=>c.sound.kind==='voice'))||(i!==1&&b.recipe.cues.every(c=>c.sound.kind==='noise'))||(i!==2&&b.recipe.cues.every(c=>['tracker','spectral','conductor'].includes(c.sound.kind))));
    $('solo'+i).setAttribute('aria-pressed',k===b.solo);
    $('track'+i).classList.toggle('dim',b.solo!=='mix'&&b.solo!==k);
  }
  $('hearA').hidden=$('undo').hidden=!base;
  $('pin').textContent=base?'Clear A':'Pin A';
  if(base){
    const d=firstChange(base,b);
    setHint(d<0?'Identical PCM':'First change at frame '+d.toLocaleString('en-US')+' · '+(d/rate).toFixed(4)+' s');
  }else setHint(b.solo==='mix'?'Pin a mix to compare edits.':'Exporting only the '+b.solo+' stem.');
  $('meter').textContent=b.frames.toLocaleString('en-US')+' frames · '+(b.clipped?b.clipped+' clipped':b.peak?(20*Math.log10(b.peak/32768)).toFixed(1)+' dBFS':'Silent');
  $('meter').style.color=b.clipped?'#ff987d':'';
  $('hash').textContent='SHA-256  '+b.wav_sha256.slice(0,14)+'…';
  $('digest').textContent=b.wav_sha256;
  $('verified').textContent='';
  drawControls();playLabels();paint(b);showTime(b,0);
}
function paint(b){
  if(!b)return;
  $("ruler").innerHTML=Array.from({length:8},(_,i)=>"<span>"+(b.frames*i/8/rate).toFixed(2)+"</span>").join("");
  b.signal.forEach((data,i)=>{
    const canvas=$("wave"+i),w=canvas.clientWidth,h=canvas.clientHeight,k=Math.min(devicePixelRatio||1,2);
    canvas.width=w*k;canvas.height=h*k;
    const c=canvas.getContext("2d");c.scale(k,k);
    for(let n=0;n<64;n++){
      c.fillStyle=n%16===0?"#3a3c41":n%4===0?"#2b2d32":"#1e2023";
      c.fillRect(Math.floor(w*n/64),0,1,h);
    }
    c.fillStyle="#36383a";c.fillRect(0,Math.floor(h/2),w,1);
    c.fillStyle=colours[i];
    let at=0;
    for(let x=0;x<w;x+=2){
      let lo=0,hi=0;
      const end=Math.min(data.length,Math.floor((x+2)*data.length/w));
      while(at<end){const s=data[at++];lo=Math.min(lo,s);hi=Math.max(hi,s)}
      if(lo===hi)continue;
      const up=Math.min(.47,hi/51000)*h,down=Math.min(.47,-lo/51000)*h;
      c.fillRect(x,h/2-up,1.5,Math.max(1,up+down));
    }
  });
}
function showTime(b,n){
  showTrackerTime(b,n);
  showSpectralTime(b,n);
  showRunTime(b,n);
  $("now").textContent=(n/rate).toFixed(3);$("length").textContent=(b.frames/rate).toFixed(3);
  $("marker").style.left="calc(var(--label) + (100% - var(--label)) * "+(n/b.frames)+")";
}
function playLabels(){
  const active=isA;
  for(const id of ['curveListen','scoreListen'])$(id).textContent=hearing?.original?'Stop original':'Play original';
  $("play").innerHTML=source?art('<rect x="5" y="5" width="14" height="14" fill="currentColor"/>')+(active?"Stop A":"Stop"):art('<path d="M6 4 20 12 6 20Z" fill="currentColor"/>')+"Play "+(current?.solo==="mix"?"mix":"solo");
  $("hearA").textContent=active?"Stop A":"Play A";
}
function stop(){
  gen++;cancelAnimationFrame(raf);
  if(source){source.onended=null;source.stop();source.disconnect();source=null}
  if(current){if(hearing)paint(current);frame=0;showTime(current,0)}
  hearing=null;isA=false;playLabels();
}
async function play(b,offset=0,pinned=false,preview=null,volume=1){
  stop();const id=gen;
  try{
    context??=new AudioContext();await context.resume();if(id!==gen)return;
    const buf=context.createBuffer(2,b.frames,rate);
    for(let j=0;j<2;j++){
      const channel=buf.getChannelData(j);
      for(let n=0;n<b.frames;n++)channel[n]=b.pcm[n*2+j]/32768*
        (preview===null?volume:preview*Math.min(1,n/240,(b.frames-1-n)/240));
    }
    source=context.createBufferSource();source.buffer=buf;source.loop=preview===null&&loop;
    source.connect(context.destination);source.onended=()=>{if(id===gen)stop()};
    started=context.currentTime;source.start(started,offset/rate);
    hearing=b;isA=pinned;paint(b);playLabels();
    function tick(){if(id!==gen)return;const n=offset+Math.floor(Math.max(0,context.currentTime-started)*rate);showTime(b,source.loop?n%b.frames:Math.min(n,b.frames));raf=requestAnimationFrame(tick)}
    tick();
  }catch(e){if(id===gen){stop();setHint(e.message,true)}}
}
function download(data,type,ext,b=current){
  const a=document.createElement("a"),url=URL.createObjectURL(new Blob([data],{type}));
  a.href=url;a.download=b.recipe.name.toLowerCase().replace(/[^a-z0-9]+/g,"-")+"-"+b.solo+ext;
  document.body.append(a);a.click();a.remove();setTimeout(()=>URL.revokeObjectURL(url),20000);
}
const pretty=v=>JSON.stringify(v,null,2)+"\n";
function bindAgent(){
  const field=$('jobsText'),status=$('jobsSummary'),list=$('jobsReport');
  const reset=()=>{status.textContent='';list.replaceChildren()};
  field.oninput=reset;
  const run=async action=>{
    reset();
    try{await action()}catch(error){status.textContent=error.message}
  };
  $('queueJob').onclick=()=>run(()=>{
    const job={id:$('jobId').value,op:'render',select:$('jobBus').value,recipe:JSON.parse($('code').value)};
    const prefix=field.value;
    const jsonl=prefix+(prefix&&!prefix.endsWith('\n')?'\n':'')+JSON.stringify(job)+'\n';
    const rows=invoke({op:'preflight',jsonl}).jobs,last=rows.at(-1);
    if(!last.ok)throw Error(last.error.path+' — '+last.error.message);
    field.value=jsonl;
    $('jobId').value='take-'+(rows.length+1);
    status.textContent='Added '+last.id+' · '+last.frames+' frames';
  });
  $('openJobs').onclick=()=>$('jobsFile').click();
  $('jobsFile').onchange=e=>run(async()=>{
    const file=e.target.files[0];
    e.target.value='';
    if(!file)return;
    if(file.size>65536)throw Error('File exceeds 65,536 bytes');
    const text=new TextDecoder('utf-8',{fatal:true}).decode(await file.arrayBuffer());
    if(/\r/.test(text))status.textContent='Line endings normalized to LF';
    field.value=text;
  });
  $('saveJobs').onclick=()=>download(field.value,'application/x-ndjson','.jsonl');
  function compile(op){
    const jsonl=field.value,{wav,...report}=invoke({op,jsonl});
    status.textContent=report.succeeded+' ready · '+report.failed+' failed · '+report.frames+' frames';
    const files=[];
    for(const job of report.jobs){
      const item=document.createElement('li');
      const label=[job.id||'Missing ID'];
      if(!job.ok){
        item.className='error';
        label.push(job.error.path+' — '+job.error.message);
      }else{
        label.push(job.select,job.frames+' frames');
        if(job.file){
          label.push('peak '+job.peak,job.clipped+' clipped');
          if(job.silent)label.push('silent');
          if(job.same_audio_as)label.push('same audio as '+job.same_audio_as);
          files.push([job.file,wav.subarray(job.offset,job.offset+job.bytes)]);
        }
      }
      item.textContent=label.join(' · ');
      list.append(item);
    }
    if(op==='batch'){
      const encoder=new TextEncoder();
      files.push(['jobs.jsonl',encoder.encode(jsonl)],['report.json',encoder.encode(JSON.stringify(report))]);
      download(assetZip(files),'application/zip','-batch.zip');
    }
  }
  $('dryJobs').onclick=()=>run(()=>compile('preflight'));
  $('buildJobs').onclick=()=>run(()=>compile('batch'));
}
function bind() {
  bindAgent();
  for(const [i,key] of lanes.entries()){
    $("rows").insertAdjacentHTML("beforeend",'<div class="track" id="track'+i+'" style="--t:'+colours[i]+'"><div class="side"><span class="dot"></span>'+labels[i]+'<button aria-label="Solo '+labels[i]+'" aria-pressed="false" class="solo" id="solo'+i+'">Solo</button></div><div class="wave"><canvas id="wave'+i+'" aria-label="'+labels[i]+' waveform"></canvas></div></div>');
    $('solo'+i).onclick=()=>commit(render(current.recipe,current.solo===key?'mix':key));
  }
  for(const n of document.querySelectorAll('.wave,#ruler')){
    n.onclick=e=>{
      if(isA)stop();
      const rect=n.getBoundingClientRect(),pos=Math.max(0,Math.min(1,(e.clientX-rect.left)/rect.width));
      const resume=!!source;
      stop();
      frame=Math.min(current.frames-1,Math.floor(current.frames*pos));
      showTime(current,frame);
      inspectCursor();
      if(resume)play(current,frame);
    };
  }
  $('scene').onchange=()=>{
    emitterId=null;activeCue=null;resetTracker();resetSpectrum();resetRun();
    for(const lane of lanes)delete chosen[lane];
    commit(render(presets.get($('scene').value)));
  };
  $('play').onclick=()=>source?stop():play(current,frame);
  $('loop').onclick=()=>{loop=!loop;$('loop').setAttribute('aria-pressed',loop);if(source)source.loop=loop};
  $('pin').onclick=()=>{base=base?null:current;commit(current)};
  $('hearA').onclick=()=>isA?stop():play(base,0,true);
  $('undo').onclick=()=>commit(base);
  $('verify').onclick=()=>{
    stop();
    const {wav}=invoke({op:'render',recipe:current.recipe,select:current.solo});
    const ok=wav.length===current.wav.length&&wav.every((v,i)=>v===current.wav[i]);
    $('verified').textContent=ok?'✓ Identical WAV':'Mismatch detected';
  };
  $('export').onclick=()=>download(current.wav,'audio/wav','.wav');
  $('about').onclick=()=>$('info').showModal();
  $('edit').onclick=()=>{
    stop();
    $('code').value=pretty(current.recipe);
    $('invalid').textContent='';
    $('editor').showModal();
  };
  for(const id of ['apply','save','plan']){
    $(id).onclick=()=>{
      try{
        const recipe=JSON.parse($('code').value);
        const normalized=invoke({op:'check',recipe}).recipe;
        if(id==='apply'){
          const b=render(normalized);
          resetSpectrum();resetTracker();
          for(const lane of lanes)delete chosen[lane];
          commit(b);
          $('editor').close();
        }else{
          const data=id==='save'?normalized:invoke({op:'plan',recipe}).plan;
          const formatted=pretty(data);
          const safe=id==='save'&&new TextEncoder().encode(formatted).length>65400?JSON.stringify(data):formatted;
          download(safe,'application/json',id==='save'?'.json':'.plan.json',{recipe:normalized,solo:'mix'});
        }
        $('invalid').textContent='';
      }catch(err){$('invalid').textContent=err.message}
    };
  }
  $('load').onclick=()=>$('file').click();
  $('file').onchange=async e=>{
    const f=e.target.files[0];e.target.value='';
    if(!f)return;
    if(f.size>65536){$('invalid').textContent='Recipe exceeds 64 KiB';return}
    $('code').value=await f.text();
    $('invalid').textContent='';
  };
  for(const n of document.querySelectorAll('[data-close]'))n.onclick=()=>n.closest('dialog').close();
  window.addEventListener('keydown',e=>{
    if(!$('studio').hidden&&e.code==='Space'&&!e.repeat&&!document.querySelector('dialog[open]')&&!e.target.closest('input,textarea,select,button,summary')){
      e.preventDefault();$('play').click();
    }
  });
  window.addEventListener('resize',()=>paint(hearing||current));
  document.addEventListener('visibilitychange',()=>{if(document.hidden)stop()});
}
try {
  send=await soundEngine(binary);
  for(const preset of invoke({op:'describe'}).presets){
    const {wav,...r}=invoke({op:'example',preset});
    presets.set(preset,r);
    $('scene').add(new Option(r.name,preset));
  }
  const custom=new Option('Custom','custom');
  custom.disabled=true;custom.id='custom';$('scene').add(custom);
  $('offline').hidden=!['http:','https:'].includes(location.protocol);
  setupFactory();
  setupFoundry();
  setupTracker();
  bind();
  setupMixer();
  commit(render(presets.get(location.hash==='#curve'?'orbit':'indoor')));
  document.querySelector('main').inert=false;
  setupCartridge();
}catch(err){
  setHint('Startup failed. '+err.message,true);
  console.error(err);
}
