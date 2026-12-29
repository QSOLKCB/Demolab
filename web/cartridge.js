// SPDX-License-Identifier: Apache-2.0
function setupCartridge(){
  let device,opening,bank,bytes,log,selected,desired=0,overhead=false,run=null;
  let pose={lane:0,cells:0},shownTick=42;
  const empty=()=>({lane:0,cells:0});
  const status=(text,error=false)=>{
    $('cartStatus').textContent=text;
    $('cartStatus').classList.toggle('error',error);
  };
  const redraw=()=>drawRoad(shownTick,pose,overhead);
  const guard=fn=>async()=>{
    try{await fn()}catch(e){status(e.message,true)}
  };
  const save=(data,type,ext)=>download(data,type,ext,{recipe:bank.manifest,solo:'bank'});
  const playCommand=asset=>({op:'play',slot:0,asset,gain:100,pan:0});
  function soloLog(a){
    return {format:'demolab.events.v1',bank_sha256:bank.bank_sha256,frames:a.frames,
      events:[{frame:0,command:playCommand(a.id)}]};
  }
  function showLog(){
    $('voiceReport').hidden=true;
    $('voiceSave').onclick=null;
    $('voiceHistory').replaceChildren();
    $('logMeta').textContent=log.events.length+' events · '+(log.frames/rate).toFixed(3)+' s';
    const grid=$('logLanes');grid.replaceChildren();
    const slots=[...new Set(log.events.map(e=>e.command.slot).filter(Number.isInteger))].sort((a,b)=>a-b);
    for(const slot of slots){
      const row=newNode('div',grid,'eventRow');
      const list=log.events.filter(e=>e.command.slot===slot||e.command.op==='stop_all');
      const name=list.find(e=>e.command.op==='play')?.command.asset;
      newNode('span',row).textContent=String(slot).padStart(2,'0')+'  '+(name||'slot');
      const track=newNode('div',row,'eventTrack');
      for(const [index,e] of list.entries()){
        const cmd=e.command;
        const mark=newNode('b',track);
        const asset=bank.assets.find(a=>a.id===cmd.asset);
        const end=list.slice(index+1).find(n=>n.command.op!=='set')?.frame??log.frames;
        const duration=asset?Math.min(end-e.frame,asset.looped?log.frames:asset.frames):0;
        mark.style.left=(100*e.frame/log.frames)+'%';
        mark.style.width=(duration/log.frames*100)+'%';
        mark.style.background=cmd.op==='set'?'#f6f6ee':cmd.op!=='play'?'#e6eaec':
          cmd.asset==='crash'?'#ff9c76':['#6fe6ce','#b7a2ff','#ffad74','#d4fa85'][slot%4];
        mark.title='Frame '+e.frame+' · '+cmd.op+' '+(cmd.asset||'');
      }
    }
    status('Bank verified · '+log.frames.toLocaleString('en-US')+' stereo frames · 48 kHz');
  }
  function enable(busy){
    for(const el of document.querySelectorAll('#cartridge button:not(#raceStop):not([data-lane]):not(#road2):not(#road3)'))el.disabled=busy;
    $('raceDemo').disabled=$('raceStart').disabled=busy||!canRace();
    $('raceStop').hidden=!busy;
  }
  function canRace(){
    return ['score','motor','cell','crash','ready','finish'].every(id=>bank.assets.some(a=>a.id===id));
  }
  function showBank(){
    $('bankTitle').textContent=bank.name;
    $('bankCount').textContent=bank.assets.length+' / 32';
    $('bankStats').replaceChildren();
    for(const [label,value] of [['Bank',bank.bank_bytes.toLocaleString('en-US')+' B'],
      ['Stored PCM',(bank.resident_pcm_bytes/1048576).toFixed(2)+' MiB'],['Clips',bank.unique_clips+' / '+bank.assets.length]]){
      const line=newNode('div',$('bankStats'));
      newNode('span',line).textContent=label;newNode('b',line).textContent=value;
    }
    const aliases=bank.assets.filter(a=>a.pcm_source!==a.id).map(a=>a.id+' → '+a.pcm_source);
    $('bankReuse').textContent=bank.pcm_bytes.toLocaleString('en-US')+' B logical · '+
      bank.saved_pcm_bytes.toLocaleString('en-US')+' B saved'+(aliases.length?' · '+aliases.join(', '):'');
    $('bankHash').textContent='Bank SHA-256  '+bank.bank_sha256.slice(0,24)+'…';
    $('bankHash').title=bank.bank_sha256;
    const parent=$('assets');parent.replaceChildren();
    for(const a of bank.assets){
      const btn=newNode('button',parent);
      btn.dataset.asset=a.id;
      btn.title='Audition '+a.id+' · SHA-256 '+a.wav_sha256;
      btn.innerHTML=art('<path d="M6 4 20 12 6 20Z" fill="currentColor"/>');
      newNode('strong',btn).textContent=a.id;
      newNode('span',btn).textContent=a.looped?'LOOP':'ONE SHOT';
      newNode('span',btn).textContent=(a.frames/rate).toFixed(2)+' s';
      btn.setAttribute('aria-pressed',selected===a.id);
      btn.onclick=guard(()=>{
        selected=a.id;
        for(const item of parent.children)item.setAttribute('aria-pressed',item===btn);
        return start('Audition',soloLog(a));
      });
    }
    $('raceHelp').textContent=canRace()?'Steer with A / S / D, arrow keys or tap a lane. Collect green cells.':'Select an asset to hear it. Reset demo restores the six Relay Run sounds.';
    $('raceMode').textContent=canRace()?'Ready':'Custom bank';
    $('raceTime').textContent='0.00 s';
    pose=empty();shownTick=42;redraw();enable(false);showLog();
  }
  function mount(input){
    const data=input instanceof Uint8Array?input:device.pack(input);
    const result=device.load(data);
    bank=result;bytes=data;selected=bank.assets[0].id;
    log=canRace()?demoLog(bank.bank_sha256):soloLog(bank.assets[0]);
    showBank();
  }
  function stock(){mount(invoke({op:'cartridge'}).example)}
  function stopRun(complete=false){
    if(!run)return;
    const r=run;run=null;
    $('logLanes').classList.remove('playing');
    clearInterval(r.timer);
    for(const node of r.nodes){node.onended=null;node.stop();node.disconnect()}
    if(r.record&&r.tick){
      log={format:'demolab.events.v1',bank_sha256:bank.bank_sha256,frames:r.tick*800,events:r.events};
      showLog();
    }
    $('raceMode').textContent=complete?(r.record?'Finish':'Complete'):'Stopped';
    if(complete)$('raceTime').textContent=(r.frames/rate).toFixed(2)+' s';
    enable(false);
  }
  function enqueue(r,pcm,when){
    const n=pcm.length/2;
    const buffer=context.createBuffer(2,n,rate);
    for(let ch=0;ch<2;ch++){
      const output=buffer.getChannelData(ch);
      for(let j=0;j<n;j++)output[j]=pcm[j*2+ch]/32768;
    }
    const node=context.createBufferSource();
    node.buffer=buffer;node.connect(context.destination);r.nodes.add(node);
    node.onended=()=>{node.disconnect();r.nodes.delete(node)};
    node.start(when);
  }
  function pump(r){
    if(run!==r)return;
    // Keep about four ticks buffered. Audio blocks schedule against a sample
    // origin. Slow hosts rebase the device deadline without skipping events.
    const now=context.currentTime;
    if(r.pos===r.frames&&now>=r.origin+r.frames/rate){stopRun(true);return}
    if(r.pos<r.frames&&r.origin+r.pos/rate<now)r.origin=now+.018-r.pos/rate;
    while(r.pos<r.frames&&r.origin+r.pos/rate<now+.075){
      const n=Math.min(800,r.frames-r.pos);
      if(r.record){
        const lane=r.mode==='Demo'?pilot(r.tick,pose.lane):desired;
        const page=[];
        driveTick(r.tick,pose,lane,command=>page.push({frame:r.pos,command}));
        if(page.length){
          device.queueBatch(page);
          r.events.push(...page);
        }
      }else{
        while(r.log.events[r.eventIndex]?.frame<r.pos+n){
          const cmd=r.log.events[r.eventIndex++].command;
          if(cmd.op==='set'&&cmd.slot===0)pose.lane=Math.sign(cmd.pan);
          if(cmd.asset==='cell')pose.cells++;
        }
      }
      enqueue(r,device.pull(n),r.origin+r.pos/rate);
      r.tick++;r.pos+=n;
    }
    shownTick=Math.max(0,(now-r.origin)*60);
    $('raceTime').textContent=(shownTick/60).toFixed(2)+' s';
    if(r.mode==='Replay')$('logLanes').style.setProperty('--head',100*shownTick*800/r.frames+'%');
    redraw();
  }
  async function start(mode,take){
    if(run)return;
    const r={mode,log:take,record:!take,nodes:new Set(),frames:take?.frames??course.ticks*800,
      pos:0,tick:0,events:[],eventIndex:0};
    run=r;enable(true);pose=empty();desired=0;
    try{
      if(take)device.schedule(take);else device.reset();
      context??=new AudioContext();await context.resume();
      if(run!==r)return;
      r.origin=context.currentTime+.03;
      $('raceMode').textContent=mode;
      $('logLanes').classList.toggle('playing',mode==='Replay');
      r.timer=setInterval(()=>{
        try{pump(r)}catch(e){stopRun();status(e.message,true)}
      },16);
      pump(r);
    }catch(e){if(run===r){stopRun();throw e}}
  }
  // Silent offline pull. Peaks count every command, even short voices
  // that finish between snapshots. No web audio nodes are created.
  function checkVoices(){
    device.schedule(log);
    const history=$('voiceHistory'),points=[];
    history.replaceChildren();
    const stride=Math.ceil(log.frames/96);
    const buffer=new Int16Array(4096*2);
    let frame=0;
    while(frame<log.frames){
      const end=Math.min(frame+stride,log.frames);
      while(frame<end){
        const n=Math.min(end-frame,4096);
        device.pull(n,buffer.subarray(0,n*2));
        frame+=n;
      }
      const {active,active_mask,queued}=device.stats();
      points.push({frame,active,active_mask,queued});
      const b=newNode('button',history);
      b.style.setProperty('--used',100*active/16+'%');
      b.title='After '+frame+' frames · '+active+' active · Mask 0x'+active_mask.toString(16).padStart(4,'0')+' · '+queued+' queued';
      b.setAttribute('aria-label',b.title);
      b.onmouseenter=b.onfocus=b.onclick=()=>$('voicePoint').textContent=b.title;
    }
    const stats=device.stats();
    $('voiceSummary').textContent=stats.max_active+' / 16 peak · '+stats.replacements+' replacements · '+stats.clipped+' clipped samples';
    $('voicePoint').textContent='Snapshot interval · up to '+stride+' frames · Select a bar for details';
    $('voiceSave').onclick=()=>{
      const {manifest,...storage}=bank;
      save(pretty({storage,log,stats,points}),'application/json','.voices.json');
    };
    $('voiceReport').hidden=false;
  }
  function exportRun(){
    device.schedule(log);
    const buf=new Uint8Array(44+log.frames*4);
    const header=new DataView(buf.buffer);
    const put=(offset,x)=>header.setUint32(offset,x,true);
    const word=(offset,s)=>buf.set(new TextEncoder().encode(s),offset);
    word(0,'RIFF');put(4,buf.length-8);word(8,'WAVEfmt ');put(16,16);put(20,1+2*65536);
    put(24,rate);put(28,rate*4);put(32,4+16*65536);word(36,'data');put(40,buf.length-44);
    for(let frame=0;frame<log.frames;frame+=2048){
      const pcm=device.pull(Math.min(2048,log.frames-frame));
      for(let i=0;i<pcm.length;i++)header.setInt16(44+frame*4+i*2,pcm[i],true);
    }
    save(buf,'audio/wav','.wav');
    const stats=device.stats();
    status('Run WAV · peak '+stats.peak+' · '+stats.clipped+' clipped samples');
  }
  function steer(value){
    if(run?.mode!=='Drive')return;
    desired=Math.min(1,Math.max(-1,value));
  }
  for(const b of $('steer').children)b.onclick=()=>steer(Number(b.dataset.lane));
  $('race').onpointerdown=e=>steer(Math.floor(3*e.offsetX/$('race').clientWidth)-1);
  document.addEventListener('keydown',e=>{
    if(!run||e.target.matches('input,select,textarea'))return;
    if(e.code==='Escape'){stopRun();return}
    const lane={KeyA:-1,KeyS:0,KeyD:1,ArrowLeft:-1,ArrowDown:0,ArrowUp:0,ArrowRight:1}[e.code];
    if(lane!==undefined){e.preventDefault();steer(lane)}
  });
  document.addEventListener('visibilitychange',()=>{if(document.hidden)stopRun()});
  for(const id of ['road3','road2'])$(id).onclick=()=>{
    overhead=id==='road2';$('road2').setAttribute('aria-pressed',overhead);
    $('road3').setAttribute('aria-pressed',!overhead);redraw();
  };
  $('raceStart').onclick=guard(()=>start('Drive'));
  $('raceDemo').onclick=guard(()=>start('Demo'));
  $('raceStop').onclick=()=>stopRun();
  $('logPlay').onclick=guard(()=>start('Replay',log));
  $('logSave').onclick=()=>save(JSON.stringify(log),'application/json','.events.json');
  $('logAudit').onclick=guard(checkVoices);
  $('logWav').onclick=guard(exportRun);
  $('bankDownload').onclick=()=>save(bytes,'application/octet-stream','.dmlb');
  $('bankManifest').onclick=()=>save(JSON.stringify(bank.manifest),'application/json','.json');
  $('restoreBank').onclick=guard(stock);
  $('openBank').onclick=()=>$('bankFile').click();
  $('logOpen').onclick=()=>$('logFile').click();
  for(const id of ['bankFile','logFile'])$(id).onchange=guard(async()=>{
    const f=$(id).files[0];$(id).value='';
    if(!f)return;
    if(f.size>65536)throw Error('File exceeds 65536 bytes');
    const data=new Uint8Array(await f.arrayBuffer());
    if(run)throw Error('Stop playback before importing');
    if(id==='bankFile'&&data[0]===68){mount(data);return}
    const obj=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(data));
    if(id==='bankFile'){mount(obj);return}
    device.schedule(obj);log=obj;showLog();
  });
  for(const id of ['addAsset','emptyBank'])$(id).onclick=guard(()=>{
    const a={id:$('assetName').value,recipe:current.recipe,select:current.solo,looped:$('assetLoop').checked};
    const list=id==='addAsset'?[...bank.manifest.assets,a]:[a];
    mount({format:'demolab.bank.v1',name:id==='addAsset'?bank.name:current.recipe.name,assets:list});
    status('Stored '+a.id+' · '+a.select+' · Save .dmlb to keep this bank');
  });
  $('assetEdit').onclick=guard(()=>{
    const a=bank.manifest.assets.find(asset=>asset.id===selected);
    const b=render(a.recipe,a.select);
    base??=current;studio();commit(b);
  });
  function studio(){
    stopRun();$('studio').hidden=$('studioActions').hidden=false;$('cartridge').hidden=true;
    $('studioTab').setAttribute('aria-pressed',true);$('gameTab').setAttribute('aria-pressed',false);
    window.dispatchEvent(new Event('resize'));
  }
  $('studioTab').onclick=studio;
  $('gameTab').onclick=guard(async()=>{
    stop();$('studio').hidden=$('studioActions').hidden=true;$('cartridge').hidden=false;
    $('studioTab').setAttribute('aria-pressed',false);$('gameTab').setAttribute('aria-pressed',true);
    if(!device){
      $('cartridge').inert=true;
      try{
        opening??=createCartridge(binary);
        const player=await opening;
        if(!device){device=player;stock();}
      }finally{$('cartridge').inert=false}
    }
    $('addAsset').title='Append '+current.recipe.name+' · '+current.solo;
    $('emptyBank').title='Replace the bank with '+current.recipe.name+' · '+current.solo;
  });
  window.addEventListener('hashchange',()=>{
    if(location.hash==='#cartridge')$('gameTab').click();
    else if(location.hash==='#studio')studio();
  });
  if(location.hash==='#cartridge')$('gameTab').click();
}
