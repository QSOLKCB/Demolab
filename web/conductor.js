// SPDX-License-Identifier: Apache-2.0
// The score, grid and arbitration live in Rust. This view only displays the
// returned frame deadlines and submits timestamped gameplay inputs.
const runParts=['bass','lead','arp','drums'];
const runColours=['#6fe6ce','#b7a2ff','#ffad74','#d4fa85'];
let runView=null, selectedTick=0;
function resetRun(){runView=null;selectedTick=0}

function runSchedule(recipe,id){
  return invoke({op:'conduct',recipe}).schedules.find(item=>item.cue===id).schedule;
}
function runAt(s,n){
  return s.decisions.findLast(d=>d.at<=n);
}
function showRunTime(b,n){
  if(!runView||b!==current)return;
  const {schedule:s}=runView;
  const pos=Math.min(s.frames,Math.max(0,n-s.at));
  $('runNeedle').style.left=100*pos/s.frames+'%';
  const d=runAt(s,n);
  $('runState').textContent=pos===s.frames?'Ended':d?.state||'Waiting';
  const beat=Math.min(s.bars*4-1,Math.floor(((pos+1)*s.bpm-1)/2880000));
  $('runClock').textContent='Tick '+Math.floor(pos/800)+' · Bar '+(1+Math.floor(beat/4))+' · Beat '+(beat%4+1);
}

function plotRun(){
  if(!runView)return;
  const {schedule:s}=runView;
  const el=$('runCanvas'), w=el.clientWidth, h=el.clientHeight, k=Math.min(2,devicePixelRatio||1);
  el.width=w*k;el.height=h*k;
  const c=el.getContext('2d');
  c.scale(k,k);
  c.font='11px monospace';
  const x=at=>w*(at-s.at)/s.frames;
  const line=36;
  for(let bar=0;bar<s.bars;bar++){
    const a=bar*w/s.bars;
    c.fillStyle=bar%2?'#15181b':'#121417';c.fillRect(a,0,w/s.bars,h);
    c.fillStyle='#afb2ba';
    if(w/s.bars>=20||!(bar%2))c.fillText(String(bar+1),a+4,17);
    for(let j=0;j<4;j++){
      c.fillStyle=j?'#25282c':'#393d43';
      c.fillRect(Math.floor(a+j*w/s.bars/4),25,1,h-25);
    }
  }
  runParts.forEach((key,i)=>{
    const bottom=25+line*(i+1)-4;
    const y=v=>bottom-v*.265;
    c.beginPath();
    let old=s.decisions[0].layers[key];
    c.moveTo(0,y(old));
    for(const d of s.decisions){
      c.lineTo(x(d.at),y(old));
      if(s.living){
        // Sample the displayed envelope, including the short attack peak.
        const ease=t=>t*t*(3-2*t);
        const width=s.grid==='half_beat'?2:4;
        const end=d.stinger&&s.living.duck?s.at+Math.floor((d.row+width)*720000/s.bpm)-d.at:0;
        const span=Math.max(end,d.fade_frames);
        const point=t=>{
          const fade=d.fade_frames?ease(Math.min(1,t/d.fade_frames)):1;
          const dip=t>=end?0:ease(t<240?t/240:(end-t)/(end-240));
          c.lineTo(x(d.at+t),y((old+(d.layers[key]-old)*fade)*(1-dip*s.living.duck/100)));
        };
        point(0);
        if(end)point(240);
        for(let j=1;j<=64;j++){
          const t=j*span/64;
          if(t>(end?240:0))point(t);
        }
      }else c.lineTo(x(d.at+d.fade_frames),y(d.layers[key]));
      old=d.layers[key];
    }
    c.lineTo(w,y(old));c.lineWidth=1.65;c.strokeStyle=runColours[i];c.stroke();
    c.lineTo(w,bottom);c.lineTo(0,bottom);c.fillStyle=runColours[i]+'38';c.fill();
  });
  const marks=s.decisions.filter(d=>d.stinger);
  for(const [index,d] of marks.entries()){
    const a=x(d.at),y=h-17;
    c.fillStyle='#f9c281';
    c.beginPath();c.moveTo(a-5,y);c.lineTo(a,y-5);c.lineTo(a+5,y);c.lineTo(a,y+5);c.fill();
    const size=c.measureText(d.stinger).width;
    const limit=marks[index+1]?x(marks[index+1].at)-6:w;
    if(a+size+9<limit)c.fillText(d.stinger,a+7,y+4);
  }
  el.onclick=e=>{
    stop();
    frame=s.at+Math.min(s.frames-1,Math.max(0,Math.floor(e.offsetX*s.frames/w)));
    showTime(current,frame);inspectCursor();
  };
}
window.addEventListener('resize',plotRun);

function drawRun(cue){
  const song=cue?.sound;
  const visible=song?.kind==='conductor';
  $('conductor').hidden=!visible;
  if(!visible){resetRun();return}
  const schedule=runSchedule(current.recipe,cue.id);
  runView={schedule,cue};
  const summary=$('runSummary');
  const stingers=schedule.decisions.filter(d=>d.stinger).length;
  summary.textContent=schedule.decisions.length+' decisions · '+stingers+' stingers';
  plotRun();showRunTime(current,frame);
  const problem=err=>{$('runDecision').textContent=err.message;setHint(err.message,true)};
  const edit=fn=>{
    const recipe=structuredClone(current.recipe);
    const next=recipe.cues.find(c=>c.id===cue.id).sound;
    delete next.frozen;
    try{
      fn(next);
      commit(render(recipe,current.solo));
    }catch(err){drawRun(cue);problem(err)}
  };
  const numeric=(el,value,max,fn)=>{
    el.value=value;el.max=max;
    el.onchange=()=>{
      if(!el.value||!el.checkValidity()){el.value=value;problem(Error('Choose a value from '+el.min+' to '+max));return}
      fn(Number(el.value));
    };
  };
  const widths={half_beat:2,beat:4,bar:16};
  numeric($('runBpm'),song.bpm,220,v=>edit(s=>s.bpm=v));
  numeric($('runFade'),song.fade_rows,widths[song.grid],v=>edit(s=>s.fade_rows=v));
  $('runGrid').value=song.grid;
  $('runGrid').onchange=()=>edit(s=>{
    s.grid=$('runGrid').value;
    s.fade_rows=Math.min(s.fade_rows,widths[s.grid]);
  });
  $('runMode').value=song.living?'living':'classic';
  $('runMode').onchange=()=>edit(s=>{
    if($('runMode').value==='living')s.living=structuredClone(presets.get('living').cues[0].sound.living);
    else delete s.living;
  });
  $('runLiving').hidden=!song.living;
  if(song.living){
    for(const [id,key] of [['runMargin','hysteresis'],['runDuck','duck'],['runGain','stinger_gain']])
      numeric($(id),song.living[key],100,v=>edit(s=>s.living[key]=v));
  }
  const list=$('runInputs');
  list.replaceChildren();
  const maxTick=Math.floor((schedule.frames-1)/800);
  $('runTick').max=maxTick;
  let selected=null;
  function select(i){
    selected=i;
    const input=song.trace[i];
    selectedTick=input?.tick??0;
    const active=list.querySelector('[aria-pressed=true]');
    if(active)active.setAttribute('aria-pressed',false);
    const b=list.children[i];
    if(b){
      b.setAttribute('aria-pressed',true);
      if(b.offsetLeft<list.scrollLeft||b.offsetLeft+b.offsetWidth>list.scrollLeft+list.clientWidth)
        list.scrollLeft=b.offsetLeft-list.clientWidth/2;
    }
    $('runTick').value=selectedTick;
    $('runIntensity').value=input?.intensity??'';
    $('runSignal').value=input?.stinger??'';
    $('runDelete').disabled=$('runApply').disabled=!input;
    const at=schedule.targets[i];
    const d=schedule.decisions.find(d=>d.at===at);
    const info=$('runDecision');
    if(!input)info.textContent='Enter an intensity or stinger and insert the first tick.';
    else if(!d)info.textContent='Past the last grid boundary · No change';
    else {
      const status=[];
      if(input.intensity!=null)status.push(d.intensity_tick===input.tick?d.state:'superseded intensity');
      if(d.intensity_tick===input.tick&&song.states.find(v=>v.id===d.state).min>d.intensity)
        status.push('held by hysteresis');
      if(input.stinger)status.push(d.stinger_tick===input.tick?d.stinger:'superseded stinger');
      info.textContent='Tick '+input.tick+' → '+(d.at/rate).toFixed(3)+' s · Frame '+d.at+' · '+status.join(' · ');
    }
  }
  song.trace.forEach((t,i)=>{
    const b=document.createElement('button'),tag=document.createElement('span'),name=document.createElement('b');
    tag.textContent='T '+String(t.tick).padStart(3,'0');
    name.textContent=[t.intensity,t.stinger].filter(v=>v!=null).join(' · ');
    if(t.stinger)name.className='marked';
    if(schedule.targets[i]===null)tag.textContent+=' · late';
    b.setAttribute('aria-pressed',false);b.append(tag,name);
    b.onclick=()=>select(i);
    list.append(b);
  });
  select(Math.max(0,song.trace.findIndex(v=>v.tick===selectedTick)));
  function write(replace){
    const tick=$('runTick'),level=$('runIntensity'),signal=$('runSignal');
    if(!tick.value||!tick.checkValidity())return problem(Error('Choose a tick from 0 to '+maxTick));
    if(!level.checkValidity())return problem(Error('Intensity must be an integer from 0 to 100.'));
    const event={tick:Number(tick.value)};
    if(level.value!=='')event.intensity=Number(level.value);
    if(signal.value)event.stinger=signal.value;
    if(event.intensity==null&&!event.stinger)return problem(Error('Enter an intensity or a stinger.'));
    if(song.trace.some((t,i)=>t.tick===event.tick&&(!replace||i!==selected)))
      return problem(Error('This tick already exists. Select it to apply changes.'));
    selectedTick=event.tick;
    edit(s=>{
      if(replace)s.trace.splice(selected,1);
      s.trace.push(event);
      s.trace.sort((a,b)=>a.tick-b.tick);
    });
  }
  $('runApply').onclick=()=>write(true);
  $('runInsert').onclick=()=>write(false);
  $('runDelete').onclick=()=>edit(s=>s.trace.splice(selected,1));
  $('runImport').onclick=()=>$('traceFile').click();
  $('traceFile').onchange=async e=>{
    const file=e.target.files[0];e.target.value='';
    if(!file)return;
    const view=runView;
    try{
      if(file.size>65536)throw Error('Trace exceeds 64 KiB');
      const trace=JSON.parse(await file.text());
      if(view===runView)edit(s=>s.trace=trace);
    }catch(err){problem(err)}
  };
  $('runExport').onclick=()=>download(JSON.stringify(song.trace),'application/json','.trace.json');
  $('runSave').onclick=()=>download(pretty(schedule),'application/json','.decisions.json');
  $('runLock').onclick=()=>{
    try{
      const {wav,...recipe}=invoke({op:'freeze',recipe:current.recipe});
      download(JSON.stringify(recipe),'application/json','.frozen.json');
    }catch(err){problem(err)}
  };
  const matrix=$('runMatrix');
  matrix.replaceChildren();
  for(const label of ['State','Min',...runParts]){
    const h=document.createElement('span');h.textContent=titleCase(label);matrix.append(h);
  }
  song.states.forEach((stage,i)=>{
    const h=document.createElement('strong');h.textContent=stage.id;matrix.append(h);
    for(const key of ['min',...runParts]){
      const input=document.createElement('input'),threshold=key==='min';
      input.type='number';input.min=0;input.disabled=threshold&&!i;
      input.setAttribute('aria-label',stage.id+' '+key);
      numeric(input,threshold?stage.min:stage.layers[key],100,v=>edit(s=>{
        const state=s.states[i];
        if(threshold)state.min=v;
        else state.layers[key]=v;
      }));
      matrix.append(input);
    }
  });
  $('runRecord').onclick=()=>performRun(cue);
}

// Audition only the selected cue. Every replacement starts at the Rust
// deadline and reads the matching offset in the new buffer. The unheard
// prefix is identical, so the transport and oscillator phases continue.
async function performRun(cue){
  stop();
  // Hiding the page or starting another take cancels a pending resume.
  const generation=gen;
  const modal=$('performance'), message=$('liveMessage');
  const take=structuredClone(current.recipe);
  const active=take.cues.find(c=>c.id===cue.id);
  delete active.sound.frozen;
  active.sound.trace=[];
  const preview={format:take.format,name:take.name,seed:take.seed,cues:[{...active,at:0}]};
  const nodes=new Set();
  let ended=false,epoch,run,tail,animation;
  function makeBuffer(){
    const {wav,frames}=invoke({op:'render',recipe:preview,select:active.bus||'music'});
    const pcm=decodePcm(wav),buffer=context.createBuffer(2,frames,rate);
    for(let channel=0;channel<2;channel++){
      const out=buffer.getChannelData(channel);
      for(let n=0;n<frames;n++)out[n]=pcm[2*n+channel]/32768;
    }
    return buffer;
  }
  function switchAt(buffer,at){
    const when=epoch+at/rate;
    if(when<context.currentTime+.012)throw Error('Missed the scheduling window. Try the next beat.');
    const next=context.createBufferSource();
    next.buffer=buffer;
    next.connect(context.destination);
    next.onended=()=>{nodes.delete(next);next.disconnect()};
    next.start(when,at/rate);
    if(tail)tail.stop(when);
    nodes.add(next);tail=next;
  }
  function finish(keep){
    if(ended)return;
    let kept;
    if(keep){
      try{kept=render(take,current.solo)}
      catch(err){message.textContent=err.message;return}
    }
    ended=true;
    cancelAnimationFrame(animation);
    for(const node of nodes){node.stop();node.disconnect()}
    document.removeEventListener('visibilitychange',pause);
    modal.close();
    if(kept){
      selectedTick=active.sound.trace.at(-1)?.tick??0;
      commit(kept);
    }
  }
  function pause(){
    if(!document.hidden)return;
    cancelAnimationFrame(animation);
    for(const node of nodes)node.stop();
    for(const b of modal.querySelectorAll('.livePads button'))b.disabled=true;
    message.textContent='Performance stopped while hidden. Keep or discard the take.';
  }
  function input(action){
    // Reserve six game ticks to compile and transfer the new suffix.
    const tick=Math.ceil(Math.max(0,context.currentTime-epoch)*60)+6;
    if(tick*800>=run.frames){message.textContent='No grid changes left in this take.';return}
    const old=active.sound.trace;
    const merge=old.at(-1)?.tick===tick;
    const item=Object.assign({tick},merge?old.at(-1):{},action);
    active.sound.trace=[...(merge?old.slice(0,-1):old),item];
    try{
      // Enforce the budget of the complete scene as well as the solo preview.
      invoke({op:'check',recipe:take});
      const next=runSchedule(preview,active.id);
      const at=next.targets.at(-1);
      if(at==null)throw Error('Past the last grid boundary.');
      const d=next.decisions.find(v=>v.at===at);
      switchAt(makeBuffer(),at);
      run=next;
      message.textContent='Tick '+tick+' → '+(at/rate).toFixed(3)+' s · '+d.state+(d.stinger?' + '+d.stinger:'');
    }catch(err){active.sound.trace=old;message.textContent=err.message}
  }
  function pads(id,items){
    const parent=$(id);
    parent.replaceChildren();
    for(const [name,action] of items){
      const b=document.createElement('button');
      b.textContent=name;b.onclick=()=>input(action);parent.append(b);
    }
  }
  function refresh(){
    if(ended)return;
    const at=Math.max(0,Math.floor((context.currentTime-epoch)*rate));
    $('liveProgress').value=Math.min(1,at/run.frames);
    $('liveState').textContent=runAt(run,at).state;
    $('liveClock').textContent=(Math.min(at,run.frames)/rate).toFixed(2)+' s · '+active.sound.trace.length+' inputs';
    if(at<run.frames)animation=requestAnimationFrame(refresh);
    else{
      for(const b of modal.querySelectorAll('.livePads button'))b.disabled=true;
      message.textContent='Performance complete. Keep the take to replay or export it.';
    }
  }
  try{
    context??=new AudioContext();
    await context.resume();
    if(generation!==gen||document.hidden)return;
    run=runSchedule(preview,active.id);
    const buffer=makeBuffer();
    pads('liveStates',active.sound.states.map(s=>[s.id,{intensity:s.min}]));
    pads('liveSignals',['spot','boost','hit','clear'].map(stinger=>[stinger,{stinger}]));
    $('liveKeep').onclick=()=>finish(true);
    $('liveCancel').onclick=()=>finish(false);
    modal.oncancel=e=>{e.preventDefault();finish(false)};
    message.textContent='Listening for input · 6 ticks of scheduling lead';
    modal.showModal();
    document.addEventListener('visibilitychange',pause);
    epoch=context.currentTime+.08;
    switchAt(buffer,0);
    refresh();
  }catch(err){if(generation===gen){finish(false);setHint(err.message,true)}}
}
