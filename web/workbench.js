// SPDX-License-Identifier: Apache-2.0
// All measurements and transferable recipes come from the Rust inspector.
function benchMeasure(start,end,at,midi){
  if(![start,end,at,midi].every(Number.isInteger)||start<0||start>=end||end>current.frames||
      at<start||at>=end||midi<24||midi>99){
    $('benchRead').textContent='Use whole frames with start ≤ cursor < end ≤ '+current.frames+' and MIDI 24–99.';
    return;
  }
  specView.range={start,end,midi};
  specView.center=at;
  measureSpectrum();
}

function benchSeek(at){
  const {start,end,midi}=specView.range;
  if(at<start||at>=end)benchMeasure(0,current.frames,at,midi);
  else benchMeasure(start,end,at,midi);
}

function benchPlots(report){
  const {start,end,center_frame:at,signal:{wave},spectrogram:{columns,bin_edges:edges}}=report;
  const info=$('benchRead');
  const size=end-start;
  const left=44,top=8;
  const max=columns.reduce((p,c)=>Math.max(p,...c.power_q20),0);
  const db=p=>p?10*Math.log10(p/max):-Infinity;
  for(const id of ['benchWave','benchMap']){
    const {el,w,h,ctx}=specCanvas(id);
    const width=w-left-6,height=h-top-20;
    if(width<=0||height<=0)continue;
    const x=i=>left+(i-start)*width/size;
    const label=(text,dx,dy)=>{ctx.fillStyle='#c0c6ce';ctx.fillText(text,dx,dy)};
    const waveView=id==='benchWave';
    if(waveView){
      for(let ch=0;ch<2;ch++){
        const mid=top+height*(.25+.5*ch);
        const y=v=>mid-v*height/131072;
        label(ch?'R':'L',18,mid+3);
        ctx.fillStyle='#39414a';ctx.fillRect(left,mid,width,1);
        ctx.fillStyle=ctx.strokeStyle=ch?'#bca3ff':'#70e4d5';
        ctx.beginPath();
        for(const [a,b,l,h,r,s] of wave){
          const lo=ch?r:l,hi=ch?s:h;
          if(size<=512)ctx.lineTo((x(a)+x(b))/2,y(lo));
          ctx.fillRect(x(a),y(hi),Math.max(1,x(b)-x(a)),Math.max(1,y(lo)-y(hi)));
        }
        ctx.stroke();
      }
    }else{
      const y=k=>top+height*(1-k/128);
      for(const c of columns)c.power_q20.forEach((p,k)=>{
        const v=Math.max(0,1+db(p)/84);
        ctx.fillStyle='hsl('+(260-208*v)+' 80% '+(5+65*v)+'%)';
        ctx.fillRect(x(c.start),y(k+1),Math.ceil(x(c.end)-x(c.start)),Math.ceil(height/128));
      });
      for(const k of [0,32,64,96,128]){
        const f=Math.min(2048,edges[k])*rate/4096;
        label(f>=1000?(f/1000).toFixed(1)+'k':String(f),3,y(k)+3);
        ctx.fillStyle='#ffffff29';ctx.fillRect(left,y(k),width,1);
      }
    }
    ctx.fillStyle='#fff';ctx.fillRect(x(at+.5),top,1,height);
    for(const t of [start,Math.floor((start+end)/2),end]){
      const name=size<480?String(t):(t/rate).toFixed(3)+'s';
      label(name,Math.min(w-ctx.measureText(name).width-4,x(t)),h-4);
    }
    const index=e=>Math.min(end-1,Math.max(start,start+Math.floor((e.offsetX-left)*size/width)));
    el.onpointerleave=()=>info.textContent='Frames '+start+'–'+(end-1)+' · Hz · peak power −84 to 0 dB rel · click to move cursor';
    el.onpointerleave();
    el.onpointermove=e=>{
      const t=index(e);
      if(waveView){
        const [a,b,l,h,r,s]=wave.find(p=>p[1]>t);
        info.textContent='Frames '+a+'–'+(b-1)+' · L '+l+'…'+h+' · R '+r+'…'+s;
      }else{
        const col=columns.find(c=>c.end>t);
        const k=Math.max(0,Math.min(127,127-Math.floor((e.offsetY-top)*128/height)));
        info.textContent='Frames '+col.start+'–'+(col.end-1)+' · bins '+edges[k]+'–'+(edges[k+1]-1)+
          ' · '+(edges[k]*rate/4096).toFixed(1)+'–'+((edges[k+1]-1)*rate/4096).toFixed(1)+
          ' Hz · '+db(col.power_q20[k]).toFixed(1)+' dB rel';
      }
    };
    el.onclick=e=>{const t=index(e);stop();frame=t;showTime(current,t);benchSeek(t)};
  }
}

function drawBench(report){
  const {start,end,midi,center_frame:at,signal,harmonics}=report;
  const ids=['benchStart','benchEnd','benchAt','benchMidi'];
  ids.forEach((id,i)=>$(id).value=[start,end,at,midi][i]);
  $('benchApply').onclick=()=>benchMeasure(...ids.map(id=>$(id).valueAsNumber));
  $('benchFull').onclick=()=>benchMeasure(0,current.frames,at,midi);
  const zoom=(t,n)=>{
    const a=Math.max(start,Math.min(end-n,t-Math.floor(n/2)));
    benchMeasure(a,Math.min(end,a+n),t,midi);
  };
  $('benchZoom').disabled=end-start===1;
  $('benchZoom').onclick=()=>zoom(at,Math.max(1,Math.floor((end-start)/4)));
  const strongest=signal.channels.reduce((a,b)=>a.max_step>=b.max_step?a:b);
  $('benchStep').disabled=strongest.step_frame===null;
  $('benchStep').onclick=()=>zoom(strongest.step_frame,Math.min(481,end-start));
  benchPlots(report);
  const meters=$('benchMeters');
  meters.replaceChildren();
  for(const [i,c] of signal.channels.entries()){
    const line=document.createElement('div');
    line.textContent=(i?'R':'L')+' · Peak '+c.peak+' · RMS '+(c.rms_milli/1000).toFixed(2)+
      ' · DC '+(c.dc_milli/1000).toFixed(3)+' · Rails '+c.rail_samples+' · Seam '+c.seam+
      ' · Step '+c.max_step+' at '+(c.step_frame??'—')+' · Nearby '+(c.near_step??'—');
    meters.append(line);
  }
  meters.append('Stereo correlation '+(signal.correlation_ppm===null?'—':(signal.correlation_ppm/1e6).toFixed(4))+' · includes DC');
  $('benchProbe').textContent='MIDI '+midi+' · '+(harmonics[0].millihz/1000).toFixed(2)+' Hz · frame '+at;
  const bars=$('benchHarmonics'),max=Math.max(1,...harmonics.map(p=>p.stereo_milli));
  bars.replaceChildren();
  for(const p of harmonics){
    const bar=document.createElement('div');
    bar.style.setProperty('--power',p.stereo_milli/max*100+'%');
    bar.textContent='H'+p.harmonic+' · '+(p.stereo_milli/1000).toFixed(1);
    bar.title=(p.millihz/1000)+' Hz · L / R '+p.amplitude_milli.map(v=>(v/1000).toFixed(2)).join(' / ');
    bars.append(bar);
  }
  const diff=$('benchDiff');
  diff.textContent=base?'Cursor beyond A':'Pin A to compare FFT bins';
  if(base&&at<base.frames){
    const other=invoke({op:'inspect',recipe:base.recipe,select:base.solo,at});
    const a=other.spectrum.power_q20,b=specView.report.spectrum.power_q20;
    let k=0;
    for(let i=1;i<a.length;i++)if(Math.abs(b[i]-a[i])>Math.abs(b[k]-a[k]))k=i;
    diff.textContent=a[k]===b[k]?'Identical bin powers to A':'Largest power change from A · '+(k*rate/4096).toFixed(2)+' Hz · '+((b[k]-a[k])/1048576).toFixed(2)+' counts²';
  }
  function open(recipe){
    try{
      const next=render(recipe);
      base??=current;
      resetSpectrum();resetTracker();commit(next);
    }catch(err){setHint(err.message,true)}
  }
  $('benchPatch').disabled=harmonics.every(h=>!h.stereo_milli);
  $('benchPatch').onclick=()=>open(report.patch);
  $('benchSeries').onclick=()=>open(report.envelope);
}
