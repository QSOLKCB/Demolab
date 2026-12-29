// SPDX-License-Identifier: Apache-2.0
// All mapping, scheduling and spectrum measurements come from Rust.
// These plots display them without resampling the playback device.
let specView=null, specVisible=null;

function resetSpectrum(){
  specVisible=null;curveRow=0;drawMode=false;redoSteps=[];curveCue=null;
  $('specMode').value='all';
  $('specSource').hidden=true;
}

function specCanvas(id){
  const el=$(id), w=el.clientWidth, h=el.clientHeight;
  const scale=Math.min(2,devicePixelRatio||1);
  el.width=w*scale;el.height=h*scale;
  const ctx=el.getContext('2d');
  ctx.scale(scale,scale);
  ctx.font='11px monospace';
  ctx.lineWidth=1;
  ctx.fillStyle='#111316';
  ctx.fillRect(0,0,w,h);
  return {el,w,h,ctx};
}

// Keep the scale fixed for the duration of a gesture. Only the Rust plan
// maps the draft data to degrees. Commit one sparse edit on release.
let curveRow=0,drawMode=false,redoSteps=[],curveCue=null;
function seriesPlot(){
  const view=specView, {track,cue}=view;
  const {source:{values},degrees}=track.spectral;
  const original=cue.sound.history?.source.values;
  const el=$('mappingPlot'), count=values.length;
  const min=Math.min(...values),max=Math.max(...values);
  const low=min===max?Math.max(-1000000,min-50):min;
  const high=min===max?Math.min(1000000,max+50):max;
  const clamp=(v,a,b)=>Math.min(b,Math.max(a,v));
  curveRow=clamp(curveRow,0,count-1);
  let gesture=null;
  function paintCurve(data=values,bars=degrees){
    const {ctx,w,h}=specCanvas('mappingPlot');
    const step=w/count, x=i=>(i+.5)*step, y=t=>h-15-t*(h-30);
    const level=v=>y((v-low)/(high-low));
    ctx.fillStyle='#25292e';
    for(let i=0;i<=10;i+=2)ctx.fillRect(0,Math.round(y(i/10)),w,1);
    bars.forEach((degree,i)=>{
      const top=y(degree/10);
      ctx.fillStyle=i===curveRow?'#947ad9aa':'#71639c70';
      ctx.fillRect(i*step+1,top,Math.max(1,step-2),y(0)-top);
      ctx.fillStyle='#c9b6ff';ctx.fillRect(i*step+1,top,Math.max(1,step-2),2);
    });
    function line(points,color,width){
      ctx.beginPath();ctx.strokeStyle=color;ctx.lineWidth=width;
      points.forEach((value,i)=>ctx.lineTo(x(i),level(value)));
      ctx.stroke();
    }
    if(original?.length===count){
      ctx.setLineDash([3,4]);line(original,'#a0a8b5',1.3);ctx.setLineDash([]);
    }
    ctx.fillStyle='#d4fa8566';ctx.fillRect(x(curveRow),0,1,h);
    line(data,'#79edce',2);
    data.forEach((v,i)=>{
      const active=i===curveRow;
      ctx.beginPath();ctx.arc(x(i),level(v),active?5:Math.min(3,step*.31),0,Math.PI*2);
      ctx.fillStyle=active?'#d4fa85':'#79edce';ctx.fill();
      ctx.strokeStyle='#152022';ctx.lineWidth=1;ctx.stroke();
    });
    $('pointRow').max=count-1;
    $('pointRow').value=curveRow;
    $('pointValue').value=data[curveRow];
    readSeries(curveRow,data,bars);
  }
  function mode(draw){
    drawMode=draw;
    $('pointTool').setAttribute('aria-pressed',!draw);
    $('drawTool').setAttribute('aria-pressed',draw);
    el.style.cursor=draw?'crosshair':'ns-resize';
    $('curveTip').textContent=(draw?'Draw across rows. Release to apply one stroke.':'Drag up or down, or tap to seek. Arrow keys select and adjust points.')+
      ' Range '+low+' to '+high+'.'+(original?.length===count?' Dashed line shows the original.':'');
  }
  function seek(row){
    stop();curveRow=row;
    frame=track.at+Math.floor(row*720000/track.spectral.bpm);
    showTime(current,frame);inspectCursor();paintCurve();
  }
  function commitPoints(data){
    const points=data.flatMap((value,row)=>value===values[row]?[]:[{row,value}]);
    if(points.length)view.edit({points});
    else paintCurve();
  }
  function exact(value){
    const data=values.slice();
    data[curveRow]=clamp(value,-1000000,1000000);
    commitPoints(data);
  }
  $('pointTool').onclick=()=>mode(false);
  $('drawTool').onclick=()=>mode(true);
  for(const id of ['pointRow','pointValue']){
    const field=$(id);
    field.onchange=()=>{
      if(!field.value||!field.checkValidity()){paintCurve();return}
      if(id==='pointRow')seek(Number(field.value));
      else exact(Number(field.value));
    };
    field.onkeydown=e=>{if(e.key==='Enter')field.blur()};
  }
  function pointerRow(e){
    return clamp(Math.floor((e.clientX-el.getBoundingClientRect().left-el.clientLeft)*count/el.clientWidth),0,count-1);
  }
  function preview(e){
    const g=gesture;
    if(!g.draw&&!g.moved&&Math.abs(e.clientY-g.y)<2)return;
    g.moved=true;
    const index=g.draw?pointerRow(e):g.first;
    const h=el.clientHeight;
    const raw=g.draw?high-(e.clientY-el.getBoundingClientRect().top-el.clientTop-15)*(high-low)/(h-30):
      values[index]+(g.y-e.clientY)*(high-low)/(h-30);
    const value=clamp(Math.round(raw),low,high);
    const from=g.data[g.last],distance=Math.abs(index-g.last);
    for(let i=1;i<distance;i++){
      g.data[g.last+i*Math.sign(index-g.last)]=Math.round(from+(value-from)*i/distance);
    }
    g.data[index]=value;g.last=index;curveRow=index;
    const {history,frozen,...sound}=cue.sound;
    const recipe={format:current.recipe.format,name:'Preview',seed:current.recipe.seed,
      cues:[{id:cue.id,seed:cue.seed,sound:{...sound,source:{...sound.source,values:g.data}}}]};
    const draft=invoke({op:'plan',recipe}).plan.tracks[0].spectral;
    paintCurve(g.data,draft.degrees);
  }
  function cancel(){
    if(!gesture)return;
    const {id,previous}=gesture;gesture=null;
    if(el.hasPointerCapture(id))el.releasePointerCapture(id);
    curveRow=previous;paintCurve();
  }
  el.onpointerdown=e=>{
    if(gesture||!e.isPrimary||e.button!==0)return;
    stop();
    el.focus({preventScroll:true});
    const row=pointerRow(e);
    gesture={id:e.pointerId,previous:curveRow,first:row,last:row,y:e.clientY,draw:drawMode,data:values.slice()};
    el.setPointerCapture(e.pointerId);
    curveRow=row;paintCurve();
    if(drawMode)preview(e);
  };
  el.onpointermove=e=>{
    if(view!==specView)return;
    if(!gesture)readSeries(pointerRow(e),values,degrees);
    else if(gesture.id===e.pointerId)preview(e);
  };
  // A keyboard handoff can hide the canvas while the pointer is over it.
  el.onpointerleave=()=>{if(view===specView&&!gesture)readSeries(curveRow,values,degrees)};
  el.onpointerup=e=>{
    if(gesture?.id!==e.pointerId)return;
    preview(e);
    const g=gesture;gesture=null;
    if(g.moved)commitPoints(g.data);
    else seek(g.first);
  };
  el.onpointercancel=el.onlostpointercapture=e=>{if(e.pointerId===gesture?.id)cancel()};
  el.onkeydown=e=>{
    if(e.key==='Escape'){cancel();return}
    if(gesture||!['ArrowLeft','ArrowRight','ArrowDown','ArrowUp'].includes(e.key))return;
    e.preventDefault();
    if(e.key==='ArrowLeft'||e.key==='ArrowRight')seek(clamp(curveRow+(e.key==='ArrowRight'?1:-1),0,count-1));
    else exact(values[curveRow]+(e.key==='ArrowUp'?1:-1)*(e.shiftKey?10:1));
  };
  view.cancel=cancel;
  mode(drawMode);paintCurve();
}

function readSeries(row,values,bars){
  if(row<0)row=curveRow;
  $('specSample').textContent='Row '+row+' · '+values[row]+' → degree '+bars[row];
}

function showSpectralTime(b,n){
  if(!specView?.track||b!==current)return;
  const {at,frames,spectral:{bpm,degrees}}=specView.track;
  const row=n<at||n>=at+frames?-1:Math.floor(((n-at+1)*bpm-1)/720000);
  if(specView.row===row)return;
  specView.row=row;
  readSeries(row,specView.track.spectral.source.values,degrees);
  $('specLanes').style.setProperty('--cursor',row<0?'-5%':((row+.5)/degrees.length*100)+'%');
}

function fftPlot(){
  const {el,ctx,w,h}=specCanvas('fftPlot');
  const {power_q20:p,fft_size:size,peaks,centroid_millihz:centroid}=specView.report.spectrum;
  const hz=rate/size, max=Math.max(...p);
  const db=v=>v?10*Math.log10(v/max):-Infinity;
  const y=d=>12+Math.min(1,-d/72)*(h-37);
  const x=bin=>29+Math.log2(bin)/11*(w-36);
  for(let d=0;d>=-72;d-=24){
    ctx.fillStyle='#282b30';ctx.fillRect(29,Math.round(y(d)),w-35,1);
    ctx.fillStyle='#a9aeba';ctx.fillText(String(d),4,y(d)+4);
  }
  for(const f of (w<390?[32,250,2000,16000]:[25,100,400,1600,6400,16000])){
    const left=x(f/hz);
    ctx.fillStyle='#282b30';ctx.fillRect(Math.round(left),10,1,h-35);
    ctx.fillStyle='#a9aeba';ctx.fillText(f<1000?f:f/1000+'k',left-10,h-7);
  }
  const gradient=ctx.createLinearGradient(0,0,w,0);
  gradient.addColorStop(0,'#b39bff');gradient.addColorStop(.48,'#70e4d5');gradient.addColorStop(1,'#d4fa85');
  ctx.beginPath();ctx.moveTo(x(1),y(-72));
  for(let k=1;k<p.length;k++)ctx.lineTo(x(k),y(db(p[k])));
  ctx.lineTo(w-7,y(-72));ctx.strokeStyle=gradient;ctx.lineWidth=1.4;ctx.stroke();
  ctx.globalAlpha=.15;ctx.fillStyle=gradient;ctx.fill();ctx.globalAlpha=1;
  const peak=peaks[0];
  if(peak?.bin){
    ctx.fillStyle='#d4fa85';ctx.beginPath();ctx.arc(x(peak.bin),y(0),3,0,2*Math.PI);ctx.fill();
  }
  const stats=$('specStats');
  el.onpointerleave=()=>stats.textContent=peak?'Peak '+(peak.millihz/1000).toFixed(1)+' Hz · Centroid '+Math.round(centroid/1000)+' Hz':'No spectral energy';
  el.onpointerleave();
  el.onpointermove=e=>{
    const k=Math.max(1,Math.min(p.length-1,Math.round(2**((e.offsetX-29)*11/(w-36)))));
    stats.textContent=(k*hz).toFixed(1)+' Hz · '+(p[k]?db(p[k]).toFixed(1):'−∞')+' dB rel · Bin '+k;
  };
}

function inspectCursor(){
  if(!specView||$('specMode').value==='all')return;
  if($('specMode').value==='work')return benchSeek(frame);
  measureSpectrum();
}

function measureSpectrum(){
  const {recipe,solo:select}=current;
  const mode=$('specMode').value;
  const workbench=mode==='work'?specView.range:undefined;
  const at=mode==='cursor'?frame:workbench?specView.center:undefined;
  const {wav,...report}=invoke({op:'inspect',recipe,select,at,workbench});
  if(report.wav_sha256!==current.wav_sha256)throw Error('Spectrum render mismatch');
  specView.report=report;
  $('specBus').textContent=select+' · '+(at===undefined?'4,096 FFT':'Frame '+at.toLocaleString('en-US'));
  $('specDownload').onclick=()=>download(pretty(report),'application/json','.inspect.json');
  fftPlot();
  $('bench').hidden=!workbench;
  if(workbench)drawBench(report.workbench);
}

function streamEditor(cue,edit){
  const {events,spectral:{seeds,degrees}}=specView.track;
  const {streams}=cue.sound;
  const parent=$('specLanes');
  parent.replaceChildren();
  for(const [i,role] of ['lead','bass','harmony','drums'].entries()){
    const lane=document.createElement('div'), label=document.createElement('strong'), steps=document.createElement('div');
    lane.className='specLane';
    lane.style.setProperty('--lane',['#c2acff','#75e3ca','#ffb47d','#d4fa85'][i]);
    label.textContent=titleCase(role);
    label.title='Resolved seed '+seeds[role];
    steps.className='specSteps';
    steps.style.gridTemplateColumns='repeat('+degrees.length+',1fr)';
    const hits=[];
    for(let row=0;row<degrees.length;row++){
      const note=events.find(n=>n.row===row&&(role==='drums'?['kick','snare','hat'].includes(n.instrument):n.instrument===role));
      const el=document.createElement(note?'button':'span');
      if(note){
        el.className='hit';
        el.style.height=(35+note.velocity*.65)+'%';
        el.title='Row '+row+' · '+note.instrument+' · '+pitchName(note.midi)+' · '+note.frames+' frames · Edit in tracker';
        el.setAttribute('aria-label',el.title);
        el.onclick=()=>openNotes(cue,row,note.instrument);
        const index=hits.length;
        el.tabIndex=index===0?0:-1;
        el.onkeydown=e=>{
          const next={ArrowLeft:index-1,ArrowRight:index+1,Home:0,End:hits.length-1}[e.key];
          if(next===undefined)return;
          e.preventDefault();
          if(hits[next]){
            el.tabIndex=-1;hits[next].tabIndex=0;hits[next].focus();
          }
        };
        hits.push(el);
      }
      steps.append(el);
    }
    lane.append(label,steps);
    for(const key of ['seed','density']){
      const input=document.createElement('input');
      input.type='number';input.min=0;input.max=key==='seed'?4294967295:100;
      input.id=role+'-'+key;input.value=streams[role][key];
      input.setAttribute('aria-label',titleCase(role)+' '+key);
      input.onchange=()=>{
        if(!input.value||!input.checkValidity()){input.value=streams[role][key];return}
        edit({streams:{...streams,[role]:{...streams[role],[key]:Number(input.value)}}});
      };
      lane.append(input);
    }
    parent.append(lane);
  }
}

function revised(cue,op,curve){
  const {wav,...recipe}=invoke({op,recipe:current.recipe,cue:cue.id,curve});
  return recipe;
}

function openNotes(cue,row=curveRow,instrument='lead'){
  try{
    const b=render(revised(cue,'derive'),current.solo);
    const score=b.recipe.cues.find(c=>c.id===cue.id).sound;
    const lane=score.instruments.findIndex(i=>i.id===instrument);
    tr={cue:cue.id,order:0,row,lane:Math.max(0,lane),point:0};
    specVisible=null;
    commit(b);
    $('tracker').scrollIntoView({block:'start'});
    $('grid').querySelector('[aria-pressed=true]')?.focus({preventScroll:true});
  }catch(err){setHint(err.message,true)}
}

// Undo reads the persisted log. Redo holds cue snapshots only while the
// corresponding parent is selected. Other cues and desk settings stay live.
function editionControls(cue){
  const score=cue?.sound,derived=score?.origin;
  $('scoreOrigin').hidden=!derived;
  if(!derived&&score?.kind!=='spectral')return;
  if(cue.id!==curveCue){curveRow=0;curveCue=cue.id;redoSteps=[]}
  const take=derived?.take??score, prefix=derived?'score':'curve';
  const info=current.lineage.find(r=>r.cue===cue.id);
  const count=take.history?.edits.length||0;
  const notes=derived?.edits.length||0;
  const key=JSON.stringify(score);
  if(redoSteps.at(-1)?.key!==key)redoSteps=[];
  const guard=fn=>()=>{try{fn()}catch(err){setHint(err.message,true)}};
  const save=(op,suffix)=>guard(()=>download(JSON.stringify(revised(cue,op)),'application/json',suffix));
  $(prefix+'Count').textContent=count+' curve edit'+(count===1?'':'s')+
    (derived?' · '+notes+' note edit'+(notes===1?'':'s'):'');
  $(prefix+'Original').onclick=save('original','.original.json');
  $(prefix+'Listen').onclick=guard(()=>{
    if(hearing?.original){stop();return}
    const a=render(revised(cue,'original'),current.solo);
    play({...a,original:true});
    const delta=firstChange(a,current);
    setHint(delta<0?'Original and edit have identical PCM.':'Original vs edit · first change at frame '+delta.toLocaleString('en-US'));
  });
  const undo=$(prefix+'Undo'),redo=$(prefix+'Redo');
  undo.disabled=!(derived?notes:count);
  redo.disabled=!redoSteps.length;
  const rewind=op=>{
    const b=render(revised(cue,op),current.solo);
    const parent=b.recipe.cues.find(c=>c.id===cue.id).sound;
    redoSteps.push({key:JSON.stringify(parent),score});
    if(op==='remap')specVisible=null;
    commit(b);
  };
  undo.onclick=guard(()=>rewind('undo'));
  const returning=!!redoSteps.at(-1)?.score.origin&&!derived;
  redo.textContent=returning?'Return to score':'Redo';
  redo.onclick=guard(()=>{
    const r=structuredClone(current.recipe);
    r.cues.find(c=>c.id===cue.id).sound=redoSteps.at(-1).score;
    const b=render(r,current.solo);
    redoSteps.pop();
    if(returning)specVisible=null;
    commit(b);
  });
  if(derived){
    $('scoreSource').textContent=info.source+' · '+info.revision+' / '+titleCase(info.mapping);
    $('scoreSave').onclick=()=>download(JSON.stringify(current.recipe),'application/json','.score.json');
    $('scoreMapping').onclick=save('remap','.mapping.json');
    $('scoreRemap').onclick=guard(()=>{
      rewind('remap');
      $('spectral').scrollIntoView({block:'start'});
      setHint('Return to score restores your tracker edits until you change the mapping.');
    });
  }
  const list=derived?$('scoreHashes'):$('specHashes');
  list.replaceChildren();
  for(const [label,value] of [
    ['Data',info.data_sha256],['Source',info.source_sha256],['Parent',info.parent_sha256||'No parent declared'],
    ['Mapping',info.mapping_sha256],['Generated notes',info.notes_sha256],
    ['Original mapping',info.edition?.original_mapping_sha256],['History',info.edition?.history_sha256],['Score',info.edition?.score_sha256]
  ]){
    if(!value)continue;
    const term=document.createElement('dt'),field=document.createElement('dd');
    term.textContent=label;field.textContent=value;
    list.append(term,field);
  }
}

function drawSpectral(cue){
  const previous=specView?.report?.workbench;
  specView?.cancel?.();
  editionControls(cue);
  const score=cue?.sound.kind==='spectral'?cue.sound:null;
  const visible=specVisible??!!score;
  $('spectrumToggle').setAttribute('aria-pressed',visible);
  $('spectrumToggle').onclick=()=>{specVisible=!visible;drawSpectral(cue)};
  $('spectral').hidden=!visible;
  specView=null;
  if(!visible)return;
  specView={cue};
  for(const id of ['specInput','specTools','specBank','curveTools','curveTip'])$(id).hidden=!score;
  $('specMode').onchange=()=>{
    if($('specMode').value==='work'){
      const at=frame||Math.floor(current.frames/2);
      return benchMeasure(0,current.frames,at,specView.range?.midi??69);
    }
    measureSpectrum();
  };
  if($('specMode').value==='work'&&previous&&previous.end<=current.frames)
    benchMeasure(previous.start,previous.end,previous.center_frame,previous.midi);
  else $('specMode').onchange();
  $('specSource').hidden=true;
  if(!score)return;
  const track=invoke({op:'plan',recipe:current.recipe}).plan.tracks.find(t=>t.id===cue.id);
  specView.track=track;
  const {source}=score;
  const edit=specView.edit=curve=>{
    try{
      commit(render(revised(cue,'curve',curve),current.solo));
    }catch(err){drawSpectral(cue);setHint(err.message,true)}
  };
  $('derive').onclick=()=>openNotes(cue);
  $('seriesName').textContent=source.id+' · '+source.revision;
  $('specEdit').onclick=()=>{
    $('specSource').hidden=!$('specSource').hidden;
    $('seriesId').value=source.id;
    $('seriesRev').value=source.revision;
    $('seriesValues').value=source.values.join(', ');
  };
  $('seriesApply').onclick=()=>{
    const raw=$('seriesValues').value.trim();
    try{
      const values=JSON.parse(raw.startsWith('[')?raw:'['+raw+']');
      const id=$('seriesId').value,revision=$('seriesRev').value;
      if(id===source.id&&revision===source.revision&&JSON.stringify(values)===JSON.stringify(source.values)){
        $('specSource').hidden=true;return;
      }
      commit(render(revised(cue,'curve',{id,revision,values}),current.solo));
    }catch(err){setHint(err.message,true)}
  };
  $('specMap').value=score.mapping;
  $('specMap').onchange=()=>edit({mapping:$('specMap').value});
  for(const [id,key] of [['specRoot','root'],['specBpm','bpm']]){
    const field=$(id);
    field.value=score[key];
    field.onchange=()=>{
      if(!field.value||!field.checkValidity()){field.value=score[key];return}
      edit({[key]:Number(field.value)});
    };
  }
  $('specFreeze').onclick=()=>{
    try{
      const {wav,...recipe}=invoke({op:'freeze',recipe:current.recipe});
      download(JSON.stringify(recipe),'application/json','.frozen.json');
    }catch(err){setHint(err.message,true)}
  };
  streamEditor(cue,edit);
  showSpectralTime(current,frame);seriesPlot();
}
window.addEventListener('resize',()=>{
  if(specView?.report)fftPlot();
  if(specView?.report?.workbench)benchPlots(specView.report.workbench);
  if(specView?.track){specView.cancel?.();seriesPlot()}
});
window.addEventListener('keydown',e=>{
  if(!(e.metaKey||e.ctrlKey)||e.key.toLowerCase()!=='z'||$('studio').hidden||
    document.querySelector('dialog[open]')||e.target.closest('input,textarea,select'))return;
  const group=!$('scoreOrigin').hidden?'score':specView?.track?'curve':null;
  if(group){e.preventDefault();$(group+(e.shiftKey?'Redo':'Undo')).click()}
});
