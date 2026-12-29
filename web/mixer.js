// SPDX-License-Identifier: Apache-2.0
// The desk edits recipes. Only the shared Rust engine measures or processes PCM.
let emitterId, eqPair, eqCache=[];
const deskPanels=new Set();
const reduction=n=>(n?'−':'')+n+'%';
const deskDb=value=>value?(20*Math.log10(value/32768)).toFixed(1):'−∞';
const newNode=(tag,parent,cls='')=>{
  const node=document.createElement(tag);
  node.className=cls;parent.append(node);
  return node;
};
function deskInput(parent,id,caption,value,min,max,apply,unit){
  const label=newNode('label',parent);
  const line=newNode('span',label);
  line.textContent=caption;
  const slider=unit!==undefined;
  const out=slider?newNode('output',line):null;
  const input=newNode('input',label);
  input.id=id;input.type=slider?'range':'number';input.min=min;input.max=max;input.value=value;
  input.setAttribute('aria-label',caption);
  if(slider){
    input.oninput=()=>{
      out.textContent=input.value+unit;
      input.style.setProperty('--p',100*(input.value-min)/(max-min)+'%');
    };
    input.oninput();
  }
  input.onchange=()=>{
    if(input.value===''||!input.checkValidity()){
      input.value=value;input.oninput?.();
      setHint(caption+' accepts integers from '+min+' to '+max+'.',true);
      return;
    }
    apply(Number(input.value));
  };
  return input;
}
function deskGroup(parent,key,title){
  const details=newNode('details',parent);
  const summary=newNode('summary',details);summary.textContent=title;
  details.open=deskPanels.has(key);
  details.ontoggle=()=>{
    if(details.isConnected)details.open?deskPanels.add(key):deskPanels.delete(key);
  };
  return newNode('div',details,'deskInputs');
}
function buildStrip(parent,bus,i,m,meters){
  const ch=m[bus],meter=meters[bus],key=m.sidechain.key===bus;
  const card=newNode('div',parent,'mixChannel');
  card.style.setProperty('--t',colours[i]);
  const head=newNode('div',card,'deskTop');
  newNode('h3',head).innerHTML=art(icons[i])+labels[i];
  const status=newNode('span',head,'mixBadge');
  status.textContent=key?'KEY':meter.duck_pct?'−'+meter.duck_pct+'% DUCK':'BUS '+(i+1);
  const mute=newNode('button',head);
  mute.id='mute-'+bus;mute.textContent='Mute';mute.setAttribute('aria-pressed',ch.mute);
  mute.setAttribute('aria-label','Mute '+bus);
  const edit=fn=>change(r=>fn(r.mixer[bus]));
  mute.onclick=()=>edit(c=>c.mute=!c.mute);
  const levels=newNode('div',card,'mixLevel');
  for(let j=0;j<2;j++){
    const track=newNode('div',levels);
    const bar=newNode('b',track);
    const level=meter.peak[j];
    bar.style.width=Math.max(0,Math.min(100,100+Number(deskDb(level))*100/54||0))+'%';
    track.title='LR'[j]+' peak '+deskDb(level)+' dBFS · RMS '+deskDb(meter.rms[j])+' dBFS';
  }
  const caption=newNode('div',card,'mixCaption');
  newNode('span',caption).textContent=deskDb(Math.max(...meter.peak))+' dBFS';
  newNode('span',caption).textContent=meter.clipped?meter.clipped+' clips':'Comp '+reduction(meter.compression_pct);
  const face=newNode('div',card,'mixFace');
  for(const [field,name,min,max,unit] of [['gain','Gain',0,200,'%'],['pan','Pan',-100,100,''],['duck','Duck',0,100,'%'],['send','Room',0,100,'%']]){
    const el=deskInput(face,'bus-'+bus+'-'+field,name,ch[field],min,max,v=>edit(c=>c[field]=v),unit);
    if(key&&field==='duck'){el.disabled=true;el.parentElement.title='The sidechain key never ducks itself';el.parentElement.classList.add('inactive')}
  }
  const extra=deskGroup(card,bus,'Filters & compression');
  for(const [k,label] of [['highpass_hz','HP Hz'],['lowpass_hz','LP Hz']]){
    deskInput(extra,bus+'-'+k,label,ch[k],0,20000,v=>edit(c=>c[k]=v)).title='0 bypasses the filter · 20–20000 Hz';
  }
  for(const [k,label,lo,hi] of [['threshold','Threshold',1,32767],['ratio','Ratio',1,20],['attack_ms','Attack ms',0,500],['release_ms','Release ms',0,3000]]){
    deskInput(extra,bus+'-'+k,label,ch.compressor[k],lo,hi,v=>edit(c=>c.compressor[k]=v));
  }
}
function masterSection(m,meters){
  const parent=$('masterControls');parent.replaceChildren();
  const sc=m.sidechain;
  const group=deskGroup(parent,'sc','Sidechain · '+labels[lanes.indexOf(sc.key)]+' key · '+(meters.keyed_frames/rate).toFixed(2)+' s active');
  const label=newNode('label',group);
  newNode('span',label).textContent='Key bus';
  const key=newNode('select',label);key.id='keyBus';
  lanes.forEach((s,i)=>key.add(new Option(labels[i],s)));
  key.value=sc.key;
  key.onchange=()=>change(r=>r.mixer.sidechain.key=key.value);
  for(const [k,name,lo,hi] of [['threshold','Threshold',1,32767],['attack_ms','Attack ms',0,500],['hold_ms','Hold ms',0,2000],['release_ms','Release ms',0,3000]]){
    deskInput(group,'sc-'+k,name,sc[k],lo,hi,v=>change(r=>r.mixer.sidechain[k]=v));
  }
  const room=deskGroup(parent,'room','Room · '+m.room.size_ms+' ms  /  Tail · '+m.tail_ms+' ms  /  Limiter · '+(m.ceiling?reduction(meters.limiter_reduction_pct):'off'));
  for(const [k,name,lo,hi] of [['size_ms','Size ms',15,90],['feedback','Feedback %',0,90],['damping','Damping %',0,100]]){
    deskInput(room,'room-'+k,name,m.room[k],lo,hi,v=>change(r=>r.mixer.room[k]=v));
  }
  deskInput(room,'tail','Tail ms',m.tail_ms,0,3000,v=>change(r=>r.mixer.tail_ms=v));
  deskInput(room,'ceiling','Ceiling',m.ceiling,0,32767,v=>change(r=>r.mixer.ceiling=v)).title='0 disables limiting · 1000–32767 PCM';
}

function drawMaster(cfg,meters){
  const report=meters.master;
  $('masterToggle').textContent=cfg?'Remove':'Enable';
  $('masterToggle').onclick=()=>change(r=>{
    if(cfg)delete r.mixer.master;
    else r.mixer.master=invoke({op:'mixer'}).master;
  });
  $('masterBypass').hidden=$('masterPanel').hidden=!cfg;
  $('masterStatus').textContent=cfg?'':'Add neutral processing and full mix meters';
  if(!cfg)return;
  const edit=fn=>change(r=>fn(r.mixer.master));
  $('masterBypass').setAttribute('aria-pressed',cfg.bypass);
  $('masterBypass').onclick=()=>edit(c=>c.bypass=!c.bypass);
  const fields=$('masterFields');fields.replaceChildren();
  for(const [k,name,min,max] of [['frequency_hz','Bell Hz',40,18000],['q_tenths','Q × 10',3,80],
      ['gain_db','Bell dB',-12,12],['width','Width %',0,200],['trim_db','Trim dB',-12,12],
      ['release_ms','Limit release ms',0,3000]]){
    deskInput(fields,'master-'+k,name,cfg[k],min,max,v=>edit(c=>c[k]=v)).disabled=cfg.bypass;
  }
  for(const [k,name,min,max] of [['threshold','Threshold',1,32767],['ratio','Ratio',1,20],
      ['attack_ms','Attack ms',0,500],['release_ms','Release ms',0,3000]]){
    deskInput(fields,'master-comp-'+k,name,cfg.compressor[k],min,max,v=>edit(c=>c.compressor[k]=v)).disabled=cfg.bypass;
  }
  const peak=Math.max(...meters.mix.peak);
  const clips=[...lanes,'mix'].reduce((n,key)=>n+meters[key].clipped,0);
  $('masterStatus').textContent=(cfg.bypass?'Bypassed · ':'')+'Full mix · '+clips+' clipped samples across mix and stems';
  const stats=$('masterStats');stats.replaceChildren();
  for(const [name,value] of [['Before limiter',deskDb(report.pre_limiter_peak)+' dBFS'],
      ['K estimate',report.estimated_loudness_centi_db==null?'—':(report.estimated_loudness_centi_db/100).toFixed(2)+' dB'],
      ['Headroom',peak?(-Number(deskDb(peak))).toFixed(1)+' dB':'∞'],
      ['Compression',reduction(report.compression_pct)],['Limited',(report.limited_frames/rate).toFixed(3)+' s'],
      ['Correlation',report.correlation_milli==null?'—':(report.correlation_milli/1000).toFixed(3)],
      ['Mid RMS',deskDb(report.mid_rms)+' dBFS'],['Side RMS',deskDb(report.side_rms)+' dBFS']]){
    const node=newNode('span',stats);node.textContent=name;newNode('b',node).textContent=value;
  }
  const history=$('masterHistory'),readout=$('masterWindow');
  history.replaceChildren();
  readout.textContent='Stereo RMS · 400 ms windows · −60 to 0 dBFS · Select a bar to seek';
  report.stereo_rms.forEach((rms,i)=>{
    const start=i*report.window_frames,end=Math.min(current.frames,start+report.window_frames);
    const b=newNode('button',history);
    b.style.setProperty('--duration',end-start);
    b.style.setProperty('--level',Math.max(0,100+(rms?Number(deskDb(rms)):-60)*100/60)+'%');
    b.title=(start/rate).toFixed(3)+'–'+(end/rate).toFixed(3)+' s · Stereo RMS '+deskDb(rms)+' dBFS';
    b.setAttribute('aria-label',b.title);
    b.onfocus=b.onmouseenter=()=>readout.textContent=b.title;
    b.onclick=()=>{stop();frame=start;showTime(current,frame);inspectCursor()};
  });
}

function drawMixer(){
  const m=current.recipe.mixer;
  $('openMixer').hidden=!!m;
  $('desk').hidden=!m;
  if(!m)return;
  const meters=current.meters;
  $('deskReadout').textContent='Master '+deskDb(Math.max(...meters.mix.peak))+' dBFS';
  $('saveMeters').onclick=()=>{
    const {wav,...report}=invoke({op:'meters',recipe:current.recipe});
    download(pretty(report),'application/json','.meters.json');
  };
  const parent=$('busStrips');parent.replaceChildren();
  lanes.forEach((bus,i)=>buildStrip(parent,bus,i,m,meters));
  for(const b of $('roomPresets').children){
    const match=b.value==='neutral'?invoke({op:'mixer'}).defaults:presets.get(b.value).mixer;
    b.setAttribute('aria-pressed',JSON.stringify(m)===JSON.stringify(match));
  }
  masterSection(m,meters);
  drawMaster(m.master,meters);
  drawEmitter();
  measureEQ();
}
function setupMixer(){
  $('openMixer').onclick=()=>change(r=>r.mixer=invoke({op:'mixer'}).defaults);
  for(const preset of ['neutral','indoor','outdoor']){
    const button=newNode('button',$('roomPresets'));
    button.value=preset;button.textContent=titleCase(preset);
    button.title='Replace bus and room settings with '+preset+' defaults';
    button.onclick=()=>change(r=>{
      r.mixer=preset==='neutral'?invoke({op:'mixer'}).defaults:structuredClone(presets.get(preset).mixer);
    });
  }
  lanes.forEach((s,i)=>{
    $('eqBus').add(new Option(labels[i],s));
    $('route').add(new Option(labels[i],s));
  });
  $('route').add(new Option('Auto','auto'),0);
  $('eqBus').value='music';$('eqBus').onchange=measureEQ;
  $('eqFlat').onclick=()=>change(r=>r.mixer[$('eqBus').value].eq_db=[0,0,0]);
  $('eqReport').onclick=()=>download(pretty(eqPair),'application/json','.eq.json');
  $('emitter').onchange=()=>{emitterId=$('emitter').value;drawEmitter()};
  window.addEventListener('resize',()=>{
    if($('studio').hidden||!current?.recipe.mixer)return;
    paintEQ(current.recipe.mixer[$('eqBus').value].eq_db);
    drawEmitter();
  });
}

// Cache only a few reports. A change to another channel can still affect
// ducking or limiting, so the key includes the entire normalized recipe.
function measureEQ(){
  const select=$('eqBus').value;
  const after=current.recipe,before=structuredClone(after);
  before.mixer[select].eq_db=[0,0,0];
  function inspect(recipe){
    const key=select+JSON.stringify(recipe);
    const hit=eqCache.find(e=>e.key===key);
    if(hit)return hit.report;
    const {wav,...report}=invoke({op:'inspect',recipe,select});
    eqCache=[{key,report},...eqCache.slice(0,5)];
    return report;
  }
  eqPair={select,before:inspect(before),after:inspect(after)};
  const db=after.mixer[select].eq_db;
  const parent=$('eqInputs');parent.replaceChildren();
  ['Low dB','Mid dB','High dB'].forEach((name,i)=>
    deskInput(parent,'eq-'+i,name,db[i],-12,12,v=>change(r=>r.mixer[select].eq_db[i]=v)));
  paintEQ(db);
}
function gesture(canvas,begin,move,finish,cancel){
  let active=null;
  canvas.onpointerdown=e=>{
    if(e.button!==0||active!==null)return;
    active=e.pointerId;
    canvas.setPointerCapture(active);begin(e);move(e);
  };
  canvas.onpointermove=e=>{if(e.pointerId===active)move(e)};
  canvas.onpointercancel=e=>{if(e.pointerId===active){active=null;cancel()}};
  canvas.onpointerup=e=>{
    if(e.pointerId!==active)return;
    active=null;move(e);finish();
  };
}
function paintEQ(db){
  const {ctx,el,w,h}=specCanvas('eqView');
  const flat=eqPair.before.spectrum.power_q20,processed=eqPair.after.spectrum.power_q20;
  const top=Math.max(1,...flat,...processed);
  const x=hz=>8+Math.log2(hz*4096/rate)*(w-43)/11;
  const y=gain=>16+(12-gain)*(h-48)/24;
  const anchors=[90,950,9500].map(x);
  const curve=gains=>{
    ctx.fillStyle='#111316';ctx.fillRect(0,0,w,h);
    for(const gain of [-12,-6,0,6,12]){
      ctx.fillStyle=gain?'#26292c':'#41444b';ctx.fillRect(0,y(gain),w-32,1);
      ctx.fillStyle='#a6acb4';ctx.fillText((gain>0?'+':'')+gain,w-26,y(gain)+4);
    }
    for(const hz of [30,100,400,1600,6400,16000]){
      ctx.fillStyle='#26292c';ctx.fillRect(x(hz),8,1,h-36);
      ctx.fillStyle='#acafb4';ctx.fillText(hz<1000?hz:hz/1000+'k',x(hz)-10,h-8);
    }
    for(const [power,col] of [[flat,'#858c99'],[processed,'#68d9c4']]){
      ctx.beginPath();ctx.moveTo(8,h-30);
      for(let k=1;k<power.length;k++){
        const d=power[k]?Math.max(-72,10*Math.log10(power[k]/top)):-72;
        ctx.lineTo(x(k*rate/4096),12-d*(h-42)/72);
      }
      ctx.strokeStyle=col;ctx.lineWidth=1.15;ctx.stroke();
      ctx.lineTo(w-35,h-30);ctx.fillStyle=col+'17';ctx.fill();
    }
    ctx.lineWidth=2;ctx.strokeStyle='#d4fa85';
    ctx.beginPath();ctx.moveTo(8,y(gains[0]));
    anchors.forEach((a,i)=>{
      if(i){
        const mid=(anchors[i-1]+a)/2;
        ctx.bezierCurveTo(mid,y(gains[i-1]),mid,y(gains[i]),a,y(gains[i]));
      }else ctx.lineTo(a,y(gains[i]));
    });
    ctx.lineTo(w-35,y(gains[2]));ctx.stroke();
    anchors.forEach((a,i)=>{
      ctx.fillStyle='#d4fa85';ctx.beginPath();ctx.arc(a,y(gains[i]),5,0,Math.PI*2);ctx.fill();
    });
  };
  curve(db);
  const next=[...db];
  let band;
  gesture(el,e=>{band=anchors.reduce((k,a,i)=>Math.abs(a-e.offsetX)<Math.abs(anchors[k]-e.offsetX)?i:k,0)},
    e=>{
      next[band]=Math.max(-12,Math.min(12,Math.round(12-(e.offsetY-16)*24/(h-48))));
      $('eq-'+band).value=next[band];curve(next);
    },()=>change(r=>r.mixer[eqPair.select].eq_db=next),measureEQ);
}

function drawEmitter(){
  const cues=current.recipe.cues;
  const cue=cues.find(c=>c.id===emitterId)||cues.find(c=>c.spatial)||cues[0];
  emitterId=cue.id;
  const edit=fn=>change(r=>fn(r.cues.find(c=>c.id===cue.id)));
  $('emitter').replaceChildren(...cues.map(c=>new Option(c.id,c.id)));
  $('emitter').value=cue.id;
  $('route').value=cue.bus||'auto';
  $('route').onchange=()=>edit(c=>{
    if($('route').value==='auto')delete c.bus;else c.bus=$('route').value;
  });
  const s=cue.spatial;
  $('spatialToggle').setAttribute('aria-pressed',!!s);
  $('spatialToggle').onclick=()=>edit(c=>{
    if(s)delete c.spatial;else c.spatial={x_cm:0,z_cm:100};
  });
  $('moveCue').setAttribute('aria-pressed',!!s?.to||s?.acoustics?.to_y_cm!=null);
  $('moveCue').disabled=!s;
  $('moveCue').onclick=()=>edit(c=>{
    if(s.to||s.acoustics?.to_y_cm!=null){
      delete c.spatial.to;
      if(c.spatial.acoustics)delete c.spatial.acoustics.to_y_cm;
    }else c.spatial.to=s.acoustics?[s.x_cm,s.z_cm]:[s.x_cm>0?-150:150,s.z_cm];
  });
  const a=s?.acoustics;
  const listener=a?.listener_cm||[0,0,0];
  const facing=a?.facing||'front';
  const rotation=['front','right','back','left'].indexOf(facing);
  drawAcoustics(cue,edit,rotation);
  const parent=$('mapInputs');parent.replaceChildren();
  const {ctx,el,w,h}=specCanvas('mapView');
  const start=s?[s.x_cm,s.z_cm]:[0,0];
  const points=s?.to||a?.to_y_cm!=null?[start,[...(s.to||start)]]:[start];
  const origin=[listener[0],listener[2]];
  const scale=Math.max(200,...points.flatMap(pt=>pt.map((x,i)=>Math.abs(x-origin[i]))));
  const k=Math.max(1,Math.min(w-50,h-52))/(2*scale);
  const xy=([x,z])=>[w/2+(x-origin[0])*k,h/2-(z-origin[1])*k];
  const path=()=>{
    ctx.fillStyle='#111316';ctx.fillRect(0,0,w,h);
    ctx.strokeStyle='#30353a';ctx.lineWidth=1;
    for(const factor of [.5,1,1.5,2]){
      ctx.beginPath();ctx.arc(w/2,h/2,k*scale*factor,0,Math.PI*2);ctx.stroke();
    }
    ctx.fillStyle='#31373b';ctx.fillRect(w/2,0,1,h);ctx.fillRect(0,h/2,w,1);
    ctx.fillStyle='#aeb7c4';ctx.fillText(a?'+Z':'FRONT',w/2-16,14);
    ctx.fillText(a?'−Z':'REAR',w/2-12,h-7);ctx.fillText(a?'−X':'L',10,h/2-6);ctx.fillText(a?'+X':'R',w-18,h/2-6);
    ctx.save();ctx.translate(w/2,h/2);ctx.rotate(rotation*Math.PI/2);ctx.translate(-w/2,-h/2);
    ctx.fillStyle='#eee';ctx.beginPath();ctx.moveTo(w/2,h/2-9);ctx.lineTo(w/2-6,h/2+6);ctx.lineTo(w/2,h/2+3);ctx.lineTo(w/2+6,h/2+6);ctx.fill();ctx.restore();
    if(!s){ctx.fillText('Enable Spatial to place this cue',12,30);return}
    if(points.length>1){
      ctx.beginPath();ctx.setLineDash([5,4]);ctx.moveTo(...xy(points[0]));ctx.lineTo(...xy(points[1]));
      ctx.strokeStyle='#77e4d2';ctx.lineWidth=2;ctx.stroke();ctx.setLineDash([]);
    }
    points.forEach((pt,i)=>{
      const [x,y]=xy(pt);
      ctx.fillStyle=i?'#ffad74':'#6fe6ce';ctx.beginPath();ctx.arc(x,y,6,0,Math.PI*2);ctx.fill();
      ctx.fillText(i?'END':'START',Math.min(w-36,Math.max(3,x-12)),y-12);
    });
  };
  path();
  $('mapScale').textContent='Ring '+(scale/200).toFixed(2)+' m';
  el.style.cursor=s?'crosshair':'default';
  el.style.touchAction=s?'none':'auto';
  if(!s){el.onpointerdown=el.onpointermove=el.onpointerup=el.onpointercancel=null;return}
  points.forEach((pt,i)=>pt.forEach((v,j)=>{
    const key=j?'z_cm':'x_cm';
    deskInput(parent,'pos-'+i+j,(i?'End ':'')+(j?'Z':'X')+' cm',v,-10000,10000,n=>edit(c=>{
      if(i)(c.spatial.to??=[...start])[j]=n;else c.spatial[key]=n;
    }));
  }));
  deskInput(parent,'occlusion','Block %',s.occlusion,0,100,v=>edit(c=>c.spatial.occlusion=v));
  let index;
  gesture(el,e=>{
    const dist=p=>{const [x,y]=xy(p);return Math.hypot(x-e.offsetX,y-e.offsetY)};
    index=points.length===2&&dist(points[1])<dist(points[0])?1:0;
  },e=>{
    points[index]=[(e.offsetX-w/2)/k,(h/2-e.offsetY)/k].map((v,j)=>{
      const n=Math.max(-10000,Math.min(10000,Math.round(v+origin[j])));
      $('pos-'+index+j).value=n;
      return n;
    });
    path();
  },()=>edit(c=>{
    if(index)c.spatial.to=points[1];
    else [c.spatial.x_cm,c.spatial.z_cm]=points[0];
  }),drawEmitter);
}

// Coordinates stay in world space while the listener turns. Mirror across
// the listener's forward axis, leaving every other cue untouched.
function drawAcoustics(cue,edit,rotation){
  const s=cue.spatial,a=s?.acoustics;
  const fields=$('acousticInputs'),info=$('arrivalTime');
  fields.replaceChildren();
  $('acousticActions').hidden=!s;
  fields.hidden=info.hidden=!a;
  if(!s)return;
  $('propagate').setAttribute('aria-pressed',!!a);
  $('propagate').onclick=()=>edit(c=>{
    if(a)delete c.spatial.acoustics;
    else c.spatial.acoustics={reflections:35};
  });
  $('reflectPath').onclick=()=>edit(c=>{
    const j=rotation%2,axis=j?'z_cm':'x_cm';
    const mirror=x=>2*(a?.listener_cm[j*2]??0)-x;
    c.spatial[axis]=mirror(s[axis]);
    if(s.to)c.spatial.to[j]=mirror(s.to[j]);
  });
  $('previewStereo').onclick=()=>play(current,0,false,.2);
  $('previewMono').onclick=()=>{
    const pcm=current.pcm.slice();
    for(let i=0;i<pcm.length;i+=2)pcm[i]=pcm[i+1]=Math.trunc((pcm[i]+pcm[i+1])/2);
    play({...current,pcm},0,false,.2);
  };
  if(!a)return;
  const set=fn=>edit(c=>fn(c.spatial.acoustics));
  const field=(key,label,value,min=-10000,max=10000)=>
    deskInput(fields,'space-'+key,label,value,min,max,v=>set(o=>o[key]=v));
  field('y_cm','Y cm',a.y_cm);
  if(s.to||a.to_y_cm!=null)field('to_y_cm','End Y cm',a.to_y_cm??a.y_cm);
  field('reflections','Early %',a.reflections,0,100);
  field('end_occlusion','End block %',a.end_occlusion??s.occlusion,0,100);
  for(const [i,axis] of ['X','Y','Z'].entries()){
    deskInput(fields,'ear-'+axis,'Listener '+axis+' cm',a.listener_cm[i],-10000,10000,
      v=>set(o=>o.listener_cm[i]=v));
  }
  const label=newNode('label',fields);
  label.textContent='Facing';
  const direction=newNode('select',label);
  direction.id='space-facing';
  for(const [key,name] of [['front','+Z'],['right','+X'],['back','−Z'],['left','−X']]){
    direction.add(new Option(name,key));
  }
  direction.value=a.facing;
  direction.onchange=()=>set(o=>o.facing=direction.value);
  const arrival=current.arrivals.find(x=>x.cue===cue.id).arrival;
  const [l,r]=arrival.first_frame_lr;
  info.textContent='Arrival frames · L '+l+' / R '+r+' · Last with early reflections '+(arrival.end_exclusive-1);
}
