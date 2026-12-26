// SPDX-License-Identifier: Apache-2.0
// All mapping, scheduling and spectrum measurements come from Rust.
// These plots display them without resampling the playback device.
let specView=null, specVisible=null;

function resetSpectrum(){
  specVisible=null;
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

function seriesPlot(){
  const {el,ctx,w,h}=specCanvas('mappingPlot');
  const {degrees,source:{values}}=specView.track.spectral;
  const low=Math.min(...values),high=Math.max(...values),step=w/values.length;
  const y=x=>h-15-x*(h-30);
  ctx.fillStyle='#25292e';
  for(let i=0;i<=10;i+=2)ctx.fillRect(0,Math.round(y(i/10)),w,1);
  values.forEach((v,i)=>{
    const top=y(degrees[i]/10);
    ctx.fillStyle='#71639c80';
    ctx.fillRect(i*step+1,top,Math.max(1,step-2),y(0)-top);
    ctx.fillStyle='#c9b6ff';
    ctx.fillRect(i*step+1,top,Math.max(1,step-2),2);
  });
  ctx.strokeStyle='#79edce';ctx.lineWidth=2;ctx.beginPath();
  values.forEach((v,i)=>{
    const x=(i+.5)*step,py=y(high===low ? .5 : (v-low)/(high-low));
    ctx.lineTo(x,py);
    ctx.fillStyle='#79edce';
    ctx.fillRect(x-1.5,py-1.5,3,3);
  });
  ctx.stroke();
  el.onpointermove=e=>readSeries(Math.min(values.length-1,Math.max(0,Math.floor(e.offsetX/step))));
  el.onpointerleave=()=>readSeries(specView.row);
  el.onclick=e=>{
    const i=Math.max(0,Math.min(values.length-1,Math.floor(e.offsetX/step)));
    const {at,spectral:{bpm}}=specView.track;
    stop();frame=at+Math.floor(i*720000/bpm);
    showTime(current,frame);inspectCursor();
  };
}

function readSeries(row){
  const s=specView.track.spectral;
  $('specSample').textContent=row<0?s.degrees.length+' values · 4 rows / beat':
    'Row '+row+' · '+s.source.values[row]+' → degree '+s.degrees[row];
}

function showSpectralTime(b,n){
  if(!specView?.track||b!==current)return;
  const {at,frames,spectral:{bpm,degrees}}=specView.track;
  const row=n<at||n>=at+frames?-1:Math.floor(((n-at+1)*bpm-1)/720000);
  if(specView.row===row)return;
  specView.row=row;
  readSeries(row);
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
  if(!specView||$('specMode').value!=='cursor')return;
  measureSpectrum();
}

function measureSpectrum(){
  const {recipe,solo:select}=current;
  const at=$('specMode').value==='cursor'?frame:undefined;
  const {wav,...report}=invoke({op:'inspect',recipe,select,at});
  if(report.wav_sha256!==current.wav_sha256)throw Error('Spectrum render mismatch');
  specView.report=report;
  $('specBus').textContent=select+' · '+(at===undefined?'4,096 FFT':'Frame '+at.toLocaleString('en-US'));
  $('specDownload').onclick=()=>download(pretty(report),'application/json','.inspect.json');
  fftPlot();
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
    for(let row=0;row<degrees.length;row++){
      const el=document.createElement('span');
      const note=events.find(n=>n.row===row&&(role==='drums'?['kick','snare','hat'].includes(n.instrument):n.instrument===role));
      if(note){
        el.className='hit';
        el.style.height=(35+note.velocity*.65)+'%';
        el.title='Row '+row+' · '+note.instrument+' · '+pitchName(note.midi)+' · '+note.frames+' frames';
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
        edit(s=>s.streams[role][key]=Number(input.value));
      };
      lane.append(input);
    }
    parent.append(lane);
  }
}

function drawSpectral(cue){
  const score=cue?.sound.kind==='spectral'?cue.sound:null;
  const visible=specVisible??!!score;
  $('spectrumToggle').setAttribute('aria-pressed',visible);
  $('spectrumToggle').onclick=()=>{specVisible=!visible;drawSpectral(cue)};
  $('spectral').hidden=!visible;
  specView=null;
  if(!visible)return;
  specView={};
  for(const id of ['specInput','specTools','specBank'])$(id).hidden=!score;
  $('specMode').onchange=measureSpectrum;
  measureSpectrum();
  $('specSource').hidden=true;
  if(!score)return;
  const track=invoke({op:'plan',recipe:current.recipe}).plan.tracks.find(t=>t.id===cue.id);
  specView.track=track;
  const {source,source_sha256}=track.spectral;
  const edit=fn=>change(r=>{
    const s=r.cues.find(c=>c.id===cue.id).sound;
    delete s.frozen;
    fn(s);
  });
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
      const recipe=structuredClone(current.recipe);
      const s=recipe.cues.find(c=>c.id===cue.id).sound;
      delete s.frozen;
      s.source={id,revision,values,parent_sha256:source_sha256};
      commit(render(recipe,current.solo));
    }catch(err){setHint(err.message,true)}
  };
  $('specMap').value=score.mapping;
  $('specMap').onchange=()=>edit(s=>s.mapping=$('specMap').value);
  for(const [id,key] of [['specRoot','root'],['specBpm','bpm']]){
    const field=$(id);
    field.value=score[key];
    field.onchange=()=>{
      if(!field.value||!field.checkValidity()){field.value=score[key];return}
      edit(s=>s[key]=Number(field.value));
    };
  }
  $('specFreeze').onclick=()=>{
    try{
      const {wav,...recipe}=invoke({op:'freeze',recipe:current.recipe});
      download(JSON.stringify(recipe),'application/json','.frozen.json');
    }catch(err){setHint(err.message,true)}
  };
  $('specHashes').replaceChildren();
  for(const [label,key] of [['Data','data_sha256'],['Source','source_sha256'],['Mapping','mapping_sha256'],['Notes','notes_sha256'],['Parent','parent_sha256']]){
    const term=document.createElement('dt'),value=document.createElement('dd');
    term.textContent=label;
    value.textContent=key==='parent_sha256'?source.parent_sha256||'No parent declared':track.spectral[key];
    $('specHashes').append(term,value);
  }
  streamEditor(cue,edit);
  seriesPlot();showSpectralTime(current,frame);
}
window.addEventListener('resize',()=>{
  if(specView?.report)fftPlot();
  if(specView?.track)seriesPlot();
});
