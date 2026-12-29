// SPDX-License-Identifier: Apache-2.0
// Pattern data belongs to the recipe. Only selection and playback highlighting
// are local to this editor.
let tr={},trClock=null;
function resetTracker(){tr={order:0,row:0,lane:0,point:0};trClock=null}
const pitchName=m=>['C','C♯','D','D♯','E','F','F♯','G','G♯','A','A♯','B'][m%12]+(Math.floor(m/12)-1);
const two=i=>String(i).padStart(2,'0');
function setupTracker(){
  resetTracker();
  for(let i=1;i<=8;i++){
    const label=document.createElement('label');
    label.textContent='H'+i;
    const node=document.createElement('input');
    Object.assign(node,{id:'partial'+i,type:'number',min:-100,max:100});
    label.append(node);$('partials').append(label);
  }
  for(let i=24;i<=99;i++)$('note').add(new Option(pitchName(i)+' · '+i,i));
  for(let i=0;i<16;i++)$('waveIndex').add(new Option(two(i),i));
}
function showTrackerTime(b,n){
  if(!trClock)return;
  const {spans,bpm}=trClock;
  const active=source&&b===current?spans.filter(s=>s.at<=n&&n<s.at+s.frames):[];
  const focus=active.find(s=>s.order===tr.order);
  const row=focus?Math.floor(((n-trClock.start+1)*bpm-1)/720000)-focus.first_row:-1;
  const cursor=b?.previewPattern&&source?Math.floor(((n+1)*bpm-1)/720000):row;
  const stamp=active.map(s=>s.order).join(',')+'-'+cursor;
  if(stamp===trClock.stamp)return;
  trClock.stamp=stamp;
  for(const [i,node] of Array.from($('chain').children).entries())
    node.classList.toggle('running',active.some(s=>s.order===i));
  $('grid').querySelector('.running')?.classList.remove('running');
  $('grid').rows[cursor+1]?.classList.toggle('running',cursor>=0);
  const last=active.at(-1);
  $('tr-position').textContent=last?'Playing '+last.pattern+' · '+(last.iteration+1):trClock.info;
}

function drawTracker(cue){
  const t=cue?.sound;
  $('tracker').hidden=t?.kind!=='tracker';
  if($('tracker').hidden){resetTracker();return}
  if(tr.cue!==cue.id){resetTracker();tr.cue=cue.id}
  tr.order=Math.min(tr.order,t.order.length-1);
  tr.lane=Math.min(tr.lane,t.instruments.length-1);
  const entry=t.order[tr.order];
  const pattern=t.patterns.find(p=>p.id===entry.pattern);
  const ins=t.instruments[tr.lane];
  tr.row=Math.min(tr.row,pattern.rows-1);
  const covering=pattern.notes.find(n=>n.instrument===ins.id&&n.row<=tr.row&&tr.row<n.row+n.length);
  if(covering)tr.row=covering.row;
  const single={format:current.recipe.format,name:cue.id,seed:current.recipe.seed,cues:[cue]};
  const timeline=invoke({op:'plan',recipe:single}).plan.tracks[0].tracker;
  const spans=timeline.spans;
  const here=spans.find(s=>s.order===tr.order);
  const info='Order '+two(tr.order+1)+' · '+(here.at/rate).toFixed(3)+' s';
  trClock={spans,bpm:t.bpm,start:cue.at,info};
  $('tr-position').textContent=info;
  $('tr-message').textContent=t.origin&&pattern.id==='series'?'Set a note in series to record the edit. Clear a neighbouring note to make room for a longer sound.':'Changes to a pattern affect every use. Clone to edit one copy.';
  const error=err=>{$('tr-message').textContent=err.message;setHint(err.message,true)};
  const update=fn=>{
    const selection={...tr};
    const r=structuredClone(current.recipe);
    try{
      const score=r.cues.find(c=>c.id===cue.id).sound;
      fn(score,score.order[tr.order],score.instruments[tr.lane]);
      commit(render(r,current.solo));
    }catch(err){tr=selection;drawTracker(cue);error(err)}
  };
  const numeric=(id,value,fn)=>{
    $(id).value=value;
    $(id).onchange=()=>{
      const node=$(id);
      if(!node.value||!node.checkValidity()){node.value=value;error(Error('Use an integer from '+node.min+' to '+node.max));return}
      fn(Number(node.value));
    };
  };
  numeric('trackerBpm',t.bpm,x=>update(score=>score.bpm=x));
  numeric('repeats',entry.repeat,x=>update((_,e)=>e.repeat=x));
  numeric('transpose',entry.transpose,x=>update((_,e)=>e.transpose=x));
  numeric('transitionRows',entry.transition_rows,x=>update((_,e)=>e.transition_rows=x));
  $('transitionRows').disabled=entry.transition==='cut';
  $('transition').disabled=tr.order===0;
  $('transition').value=entry.transition;
  $('transition').onchange=()=>update((_,e)=>{
    e.transition=$('transition').value;
    e.transition_rows=e.transition==='cut'?0:1;
  });
  const choose=(id,options,index)=>{
    $(id).replaceChildren(...options.map(item=>new Option(item.id,item.id)));
    $(id).value=index;
  };
  choose('pattern',t.patterns,pattern.id);
  $('pattern').onchange=()=>update((_,e)=>{e.pattern=$('pattern').value;tr.row=0});
  const chain=$('chain');
  chain.replaceChildren();
  t.order.forEach((s,i)=>{
    const b=document.createElement('button');
    const index=document.createElement('span'),name=document.createElement('strong');
    index.textContent=two(i+1)+(s.transition==='cut'?'':s.transition==='gap'?' · GAP':' · XF');
    name.textContent=s.pattern+(s.repeat>1?' ×'+s.repeat:'')+(s.transpose?' '+(s.transpose>0?'+':'')+s.transpose:'');
    b.title=name.textContent+' · '+s.transition+' · '+s.transition_rows+' rows';
    b.setAttribute('aria-pressed',i===tr.order);
    b.append(index,name);
    b.onclick=()=>{stop();tr.order=i;tr.row=0;drawTracker(cue);$('tr-scroll').scrollTop=0};
    chain.append(b);
  });
  const selected=chain.children[tr.order];
  if(selected.offsetLeft<chain.scrollLeft||selected.offsetLeft+selected.offsetWidth>chain.scrollLeft+chain.clientWidth)
    chain.scrollLeft=selected.offsetLeft-chain.clientWidth/2;
  function nextId(list,prefix){
    let n=1;
    while(list.some(x=>x.id===prefix+n))n++;
    return prefix+n;
  }
  // Transitions describe joins at order slots. Move the music, keeping those joins.
  for(const [key,delta] of [['orderEarlier',-1],['orderLater',1]]){
    const dest=tr.order+delta;
    $(key).disabled=dest<0||dest>=t.order.length;
    $(key).onclick=()=>update((s,e)=>{
      const other=s.order[dest];
      for(const field of ['pattern','repeat','transpose']){
        [e[field],other[field]]=[other[field],e[field]];
      }
      tr.order=dest;
    });
  }
  $('addOrder').disabled=t.order.length>=32;
  $('clonePattern').disabled=t.patterns.length>=32||t.order.length>=32;
  $('removeOrder').disabled=t.order.length===1;
  for(const id of ['addOrder','clonePattern']){
    $(id).onclick=()=>update((s,e)=>{
      const next={...e,transition:'cut',transition_rows:0,repeat:1};
      if(id==='clonePattern'){
        next.pattern=nextId(s.patterns,'pattern');
        s.patterns.push({...structuredClone(pattern),id:next.pattern});
      }
      s.order.splice(tr.order+1,0,next);
      tr.order++;
    });
  }
  $('removeOrder').onclick=()=>update(s=>{
    s.order.splice(tr.order,1);
    Object.assign(s.order[0],{transition:'cut',transition_rows:0});
  });
  const grid=$('grid');
  const scroll=$('tr-scroll'),top=scroll.scrollTop,left=scroll.scrollLeft;
  grid.replaceChildren();
  grid.style.minWidth=(37+t.instruments.length*56)+"px";
  $('patternName').textContent=pattern.id+' · '+pattern.rows+' rows';
  const header=grid.insertRow();
  const head=(name,color)=>{
    const th=document.createElement('th');
    th.textContent=name;
    th.title=name;
    th.scope='col';
    if(color)th.style.color=color;
    header.append(th);
  };
  const palette=['#c8acff','#6fe6ce','#ffad74','#8fc4ff','#d4fa85','#ffa4b1','#ede5b1'];
  head('#');
  t.instruments.forEach((s,i)=>head(s.id,palette[i%palette.length]));
  const occupied=new Map();
  for(const cell of pattern.notes){
    for(let step=0;step<cell.length;step++)occupied.set((cell.row+step)+'/'+cell.instrument,cell);
  }
  function selectCell(row,lane,focus){
    const name=t.instruments[lane].id;
    tr.row=occupied.get(row+'/'+name)?.row??row;
    tr.autoRow=row;
    tr.lane=lane;
    drawTracker(cue);
    if(focus)$('grid').querySelector('button[aria-pressed=true]').focus({preventScroll:true});
  }
  for(let row=0;row<pattern.rows;row++){
    const line=grid.insertRow();
    if(!(row%4))line.className='beat';
    line.insertCell().textContent=two(row);
    t.instruments.forEach((s,lane)=>{
      const v=occupied.get(row+'/'+s.id);
      const b=document.createElement('button');
      const label=v?(v.row===row?pitchName(v.midi):'─'):'·';
      b.textContent=label;
      b.setAttribute('aria-label','Row '+row+' '+s.id+' '+(v?pitchName(v.midi):'empty'));
      b.setAttribute('aria-pressed',row===tr.row&&tr.lane===lane);
      b.tabIndex=row===tr.row&&lane===tr.lane?0:-1;
      if(v)b.style.color=palette[lane%palette.length];
      b.onclick=()=>selectCell(row,lane,true);
      b.onkeydown=e=>{
        const move={ArrowLeft:[0,-1],ArrowRight:[0,1],ArrowUp:[-1,0],ArrowDown:[v?.length||1,0]}[e.key];
        if(e.key==='Delete'){e.preventDefault();$('clearCell').click();return}
        if(!move)return;
        e.preventDefault();
        const r=row+move[0],l=lane+move[1];
        if(r>=0&&r<pattern.rows&&l>=0&&l<t.instruments.length)selectCell(r,l,true);
      };
      line.insertCell().append(b);
    });
  }
  scroll.scrollTop=top;scroll.scrollLeft=left;
  const focus=grid.querySelector('button[aria-pressed=true]');
  const bounds=scroll.getBoundingClientRect(),cellBox=focus.getBoundingClientRect();
  if(cellBox.top<bounds.top+26||cellBox.bottom>bounds.bottom)scroll.scrollTop+=cellBox.top-bounds.top-bounds.height/2;
  if(cellBox.left<bounds.left+32||cellBox.right>bounds.right)scroll.scrollLeft+=cellBox.left-bounds.left-bounds.width/2;
  const note=occupied.get(tr.row+'/'+ins.id);
  $('note').value=note?.midi??60;
  $('noteRows').value=note?.length??1;
  $('noteRows').max=pattern.rows-tr.row;
  $('velocity').value=note?.velocity??90;
  $('clearCell').disabled=!note;
  function write(value){
    const cell={cue:cue.id,pattern:pattern.id,row:tr.row,instrument:ins.id,note:value};
    try{
      const {wav,...recipe}=invoke({op:'cell',recipe:current.recipe,cell});
      commit(render(recipe,current.solo));
    }catch(err){error(err)}
  }
  $('writeCell').onclick=()=>{
    if(!$('velocity').value||!$('noteRows').value)return error(Error('Enter a length and velocity.'));
    write({midi:Number($('note').value),length:Number($('noteRows').value),velocity:Number($('velocity').value)});
  };
  $('clearCell').onclick=()=>write('off');

  const ends=pattern.notes.filter(n=>n.instrument===ins.id&&n.row>tr.row).sort((a,b)=>a.row-b.row).slice(1);
  $('fillEnd').replaceChildren(...ends.map(n=>new Option(two(n.row)+' · '+pitchName(n.midi),n.row)));
  $('fillEnd').disabled=$('fillNotes').disabled=!note||!ends.length;
  $('fillNotes').onclick=()=>write({interpolate:$('fillField').value,end_row:Number($('fillEnd').value)});
  drawAutomation(pattern,ins,here,update,error);
  choose('instrument',t.instruments,ins.id);
  $('instrument').onchange=()=>selectCell(tr.row,$('instrument').selectedIndex,false);
  $('copyInstrument').disabled=t.instruments.length>=12;
  $('copyInstrument').onclick=()=>update(s=>{
    const copy=structuredClone(ins);
    copy.id=nextId(s.instruments,'synth');
    s.instruments.push(copy);
    tr.lane=s.instruments.length-1;
  });
  for(const [id,key] of Object.entries({envAttack:'attack_ms',envDecay:'decay_ms',envSustain:'sustain',envRelease:'release_ms',synthLevel:'level',synthPan:'pan',synthNoise:'noise',synthSweep:'sweep_pct'})){
    numeric(id,ins[key],x=>update((_,e,i)=>i[key]=x));
  }
  $('fixedPitch').checked=ins.fixed_pitch;
  $('fixedPitch').onchange=()=>update((_,e,i)=>i.fixed_pitch=$('fixedPitch').checked);
  drawOscillator(ins,timeline.spectra?.[tr.lane]?.partials,numeric,fn=>update((_,e,i)=>fn(i)),error);
  for(const [id,transform] of Object.entries({
    waveLeft:w=>w.push(w.shift()),waveRight:w=>w.unshift(w.pop()),
    waveReverse:w=>w.reverse(),waveInvert:w=>w.forEach((v,i)=>w[i]=-v)
  }))$(id).onclick=()=>update((_,e,i)=>transform(i.wave));
  drawWave(ins.wave,wave=>update((_,e,i)=>i.wave=wave));
  function audition(mode){
    try{
      const recipe=structuredClone(single);
      // Only isolated playback and export start at zero. Keep plan targets absolute.
      recipe.cues[0].at=0;
      const synth=recipe.cues[0].sound;
      recipe.name=pattern.id;
      synth.order=[{...entry,transition:'cut',transition_rows:0,repeat:1}];
      if(mode==='instrument'){
        delete synth.origin;
        synth.patterns=[{id:pattern.id,rows:4,notes:[{row:0,instrument:ins.id,midi:Number($('note').value),length:4}]}];
        synth.order[0].transpose=0;
      }
      const b=render(recipe,cue.bus||'music');
      if(mode==='export')download(b.wav,'audio/wav','.wav',b);
      else play({...b,previewPattern:mode==='pattern'},0,false,mode==='instrument' ? 0.2 : null);
    }catch(err){error(err)}
  }
  $('hearInstrument').onclick=()=>audition('instrument');
  $('patternPlay').onclick=()=>audition('pattern');
  $('patternExport').onclick=()=>audition('export');
}

function drawWave(samples,save){
  const svg=$('tableWave');
  const wave=samples.slice();
  let pointer=null;
  function paintTable(){
    const points=wave.map((v,i)=>[i*24+12,61-v*54/127]);
    const line=points.map(p=>p.join(',')).join(' ');
    svg.innerHTML='<polyline points="-12,'+points.at(-1)[1]+' '+line+' 396,'+points[0][1]+'"/>'+
      points.map(([x,y],i)=>'<circle cx="'+x+'" cy="'+y+'" r="'+(i===tr.point?5:3)+'"/>').join('');
    $('waveIndex').value=tr.point;
    $('waveValue').value=wave[tr.point];
  }
  function point(e){
    const r=svg.getBoundingClientRect();
    tr.point=Math.max(0,Math.min(15,Math.floor((e.clientX-r.left)*16/r.width)));
    wave[tr.point]=Math.max(-127,Math.min(127,Math.round((61-(e.clientY-r.top)*122/r.height)*127/54)));
    paintTable();
  }
  svg.onpointerdown=e=>{if(pointer===null){pointer=e.pointerId;svg.setPointerCapture(pointer);point(e)}};
  svg.onpointermove=e=>{if(pointer===e.pointerId)point(e)};
  svg.onpointerup=e=>{if(pointer===e.pointerId){point(e);pointer=null;save(wave)}};
  svg.onpointercancel=()=>{pointer=null;wave.splice(0,16,...samples);paintTable()};
  $('waveIndex').onchange=()=>{tr.point=Number($('waveIndex').value);paintTable()};
  $('waveValue').onchange=()=>{
    const input=$('waveValue');
    if(!input.value||!input.checkValidity()){paintTable();return}
    wave[tr.point]=Number(input.value);
    save(wave);
  };
  paintTable();
}

// Coefficients come from the Rust plan. The measured output, including
// pitch, envelope, filter and mixer, is available under Spectrum.
function drawOscillator(ins,spectrum,numeric,edit,error){
  const op=ins.oscillator,mode=op?.kind??'legacy';
  const isTable=mode==='legacy'||mode==='table';
  $('waveTools').hidden=$('waveBox').hidden=$('waveSamples').hidden=!isTable;
  $('harmonicView').hidden=!op;
  $('partials').hidden=mode!=='additive';
  $('operators').hidden=mode!=='fm'&&mode!=='pm';
  $('synthMode').value=mode;
  $('synthMode').onchange=()=>edit(i=>{
    const kind=$('synthMode').value;
    if(kind==='legacy')delete i.oscillator;
    else if(kind==='table')i.oscillator={kind};
    else if(kind==='additive')i.oscillator={kind,partials:[70,0,20,0,10,0,0,0]};
    else i.oscillator={kind,ratio:op?.ratio??2,depth:op?.depth??50};
  });
  const cutoff=$('synthCutoff');
  cutoff.value=ins.cutoff_hz??'';
  cutoff.onchange=()=>{
    if(!cutoff.checkValidity()){
      cutoff.value=ins.cutoff_hz??'';
      error(Error('Choose 20–20000 Hz or clear to bypass.'));
      return;
    }
    edit(i=>{if(cutoff.value==='')delete i.cutoff_hz;else i.cutoff_hz=cutoff.valueAsNumber});
  };
  if(!op)return;
  if(mode==='additive'){
    op.partials.forEach((p,j)=>numeric('partial'+(j+1),p,v=>edit(i=>i.oscillator.partials[j]=v)));
  }else if(!isTable){
    numeric('synthRatio',op.ratio,v=>edit(i=>i.oscillator.ratio=v));
    numeric('synthDepth',op.depth,v=>edit(i=>i.oscillator.depth=v));
  }
  const width=384/(isTable||mode==='additive'?8:24);
  $('harmonics').innerHTML=spectrum.map(([h,s,c])=>{
    const magnitude=Math.hypot(s,c),height=75*magnitude/32768;
    return '<rect x="'+((h-1)*width+2)+'" y="'+(78-height)+'" width="'+(width-4)+'" height="'+height+
      '" fill="#6fe6ce"><title>H'+h+' · '+(magnitude/327.68).toFixed(1)+'%</title></rect>';
  }).join('');
  $('partialText').textContent=spectrum.length?
    'Harmonics before pitch limiting · '+spectrum.length+' active. Open Spectrum for measured output.':
    'No AC harmonics. Only the noise mix can sound.';
}

// The graph uses musical rows. Exact frame positions come from the compiled span.
function drawAutomation(pattern,ins,span,update,error){
  const param=$('autoParam'),shape=$('autoShape'),row=$('autoRow'),value=$('autoValue');
  const graph=$('autoGraph'),parameter=param.value;
  const match=c=>c.instrument===ins.id&&c.parameter===parameter;
  const curve=pattern.automation?.find(match);
  const points=curve?.points??[];
  const targets=span.automation?.find(match)?.points;
  const [min,max,base]={
    gain:[0,100,100],pan:[-100,100,ins.pan],cutoff_hz:[20,20000,ins.cutoff_hz??5000]
  }[parameter];
  row.max=pattern.rows;
  value.min=min;value.max=max;
  shape.value=curve?.shape??'linear';
  $('autoTitle').textContent='Automation · '+ins.id;
  $('autoCount').textContent=points.length+(points.length===1?' point':' points')+' · rows 0–'+pattern.rows;
  $('autoClear').disabled=!curve;
  param.onchange=()=>drawAutomation(pattern,ins,span,update,error);

  function save(next){
    update(s=>{
      const pat=s.patterns.find(p=>p.id===pattern.id);
      const curves=pat.automation??=[];
      const index=curves.findIndex(match);
      if(next.length){
        const replacement={instrument:ins.id,parameter,shape:shape.value,points:next};
        curves[index<0?curves.length:index]=replacement;
      }else if(index>=0)curves.splice(index,1);
      if(!curves.length)delete pat.automation;
    });
  }
  const without=r=>points.filter(p=>p.row!==r);
  function put(){
    if(!row.value||!value.value||!row.checkValidity()||!value.checkValidity())
      return error(Error('Enter a row from 0 to '+pattern.rows+' and a value from '+min+' to '+max+'.'));
    const r=row.valueAsNumber;
    tr.autoRow=r;
    save([...without(r),{row:r,value:value.valueAsNumber}].sort((a,b)=>a.row-b.row));
  }
  shape.onchange=()=>{if(curve)save(points)};
  $('autoDelete').onclick=()=>save(without(row.valueAsNumber));
  $('autoClear').onclick=()=>save([]);
  $('autoSet').onclick=put;
  const x=r=>8+464*r/pattern.rows,y=v=>102-94*(v-min)/(max-min);
  function paint(r,preview){
    const i=points.findIndex(p=>p.row===r);
    const left=points.filter(p=>p.row<r).at(-1),right=points.find(p=>p.row>r);
    const guess=left&&right&&shape.value==='linear'
      ? Math.round(left.value+(right.value-left.value)*(r-left.row)/(right.row-left.row))
      : left?.value??right?.value??base;
    row.value=r;value.value=preview??points[i]?.value??guess;
    $('autoDelete').disabled=i<0;
    $('autoHint').textContent=i<0?'Click the graph or set a point. The first and last values extend to the edges.':
      'Row '+r+' · frame '+targets[i].at.toLocaleString('en-US')+' in the first pass · '+points[i].value;
    graph.replaceChildren();
    function draw(tag,attrs){
      const el=document.createElementNS(graph.namespaceURI,tag);
      for(const [key,v] of Object.entries(attrs))el.setAttribute(key,v);
      graph.append(el);
    }
    for(let k=0;k<=pattern.rows;k++)draw('line',{x1:x(k),x2:x(k),y1:5,y2:105,stroke:k===r?'#fff':k%4?'#24282e':'#414650'});
    if(points.length){
      let path='M8 '+y(points[0].value);
      for(const p of points)path+=shape.value==='hold'?' H'+x(p.row)+' V'+y(p.value):' L'+x(p.row)+' '+y(p.value);
      draw('path',{d:path+' H472',stroke:'#6fe6ce','stroke-width':2,fill:'none'});
      for(const p of points)draw('circle',{cx:x(p.row),cy:y(p.value),r:4,fill:'#6fe6ce'});
    }
    draw('circle',{cx:x(r),cy:y(Number(value.value)),r:5,fill:'#ffad74'});
  }
  row.onchange=()=>{
    if(row.value&&row.checkValidity())paint(tr.autoRow=row.valueAsNumber);
    else $('autoDelete').disabled=true;
  };
  function position(e){
    const b=graph.getBoundingClientRect();
    const fraction=n=>Math.max(0,Math.min(1,n));
    const r=Math.round(pattern.rows*fraction(((e.clientX-b.left)*480/b.width-8)/464));
    paint(r,Math.round(min+(max-min)*fraction((102-(e.clientY-b.top)*110/b.height)/94)));
  }
  graph.onpointerdown=e=>{
    if(e.button!==0||!e.isPrimary)return;
    graph.setPointerCapture(e.pointerId);
    position(e);
  };
  graph.onpointermove=e=>{if(graph.hasPointerCapture(e.pointerId))position(e)};
  graph.onpointerup=e=>{if(graph.hasPointerCapture(e.pointerId)){position(e);put()}};
  graph.onpointercancel=()=>paint(Math.min(tr.autoRow??tr.row,pattern.rows));
  paint(Math.min(tr.autoRow??tr.row,pattern.rows));
}
