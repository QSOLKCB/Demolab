// SPDX-License-Identifier: Apache-2.0
// The editor uses the Rust plan for timing. It never tokenizes or synthesizes text.
let catalog, phoneIndex=0, activeCue;
const titleCase=s=>s[0].toUpperCase()+s.slice(1);
function setupFactory(){
  catalog=invoke({op:'voices'});
  for(const [id,values] of Object.entries({
    character:catalog.characters.map(c=>c.id),accent:catalog.accents,delivery:catalog.deliveries
  })){
    for(const s of values)$(id).add(new Option(titleCase(s),s));
  }
  for(const s of catalog.symbols)$('symbol').add(new Option(s==='_'?'Pause':s,s));
}

function dictionary(value){
  const words=Object.create(null);
  if(value.trim())for(const pair of value.split(',')){
    const [word,symbols,...extra]=pair.split('=').map(s=>s.trim());
    if(!word||!symbols||extra.length||Object.hasOwn(words,word))throw Error('Enter unique word=phones pairs separated by commas.');
    words[word]=symbols;
  }
  return words;
}

function drawFactory(cue){
  const v=cue?.sound;
  $('factory').hidden=v?.kind!=='voice';
  if($('factory').hidden){activeCue=null;return}
  if(activeCue!==cue.id){phoneIndex=0;activeCue=cue.id}
  const single={format:current.recipe.format,name:cue.id,seed:current.recipe.seed,cues:[{...cue,at:0}]};
  const track=invoke({op:'plan',recipe:single}).plan.tracks[0];
  const events=track.events;
  phoneIndex=Math.min(phoneIndex,events.length-1);
  const event=events[phoneIndex];
  const frozen=!!v.phones.length;
  const edit=fn=>change(r=>fn(r.cues.find(c=>c.id===cue.id).sound));
  const freeze=s=>{
    if(!s.phones.length)s.phones=invoke({op:'freeze',recipe:single}).cues[0].sound.phones;
    return s.phones;
  };
  $('cast').replaceChildren();
  for(const item of current.recipe.cues.filter(c=>c.sound.kind==='voice')){
    const btn=document.createElement('button');
    btn.textContent=titleCase(item.id);
    btn.title=item.id+' · '+item.sound.character;
    btn.setAttribute('aria-pressed',item.id===cue.id);
    btn.onclick=()=>{stop();chosen.speech=item.id;drawControls()};
    $('cast').append(btn);
  }
  // Crop after rendering the cue in isolation. This preserves its seed,
  // adjacent-phone context and envelopes, even under overlapping scene cues.
  function audition(start,frames){
    try{
      const {wav}=invoke({op:'render',recipe:single});
      const pcm=decodePcm(wav).slice(start*2,(start+frames)*2);
      const signal=[Int16Array.from({length:frames},(_,i)=>pcm[2*i]||pcm[2*i+1]),
        new Int16Array(frames),new Int16Array(frames)];
      play({pcm,signal,frames},0,false,0.2);
    }catch(err){setHint(err.message,true)}
  }
  $('exportCue').onclick=()=>{
    try{
      const {wav}=invoke({op:'render',recipe:single});
      download(wav,'audio/wav','.wav',{recipe:single,solo:'voice'});
    }catch(err){setHint(err.message,true)}
  };
  $('audition').onclick=()=>audition(0,track.frames);
  $('hear-phone').onclick=()=>audition(event.at,event.frames);
  $('hear-phone').disabled=event.symbol==='_';
  for(const key of ['character','accent','pitch','speed','radio']){
    const node=$(key);
    node.value=v[key]??'';
    node.onchange=()=>edit(s=>{
      if(node.type==='number'){
        if(!node.value&&key!=='pitch')throw Error('Enter a value for '+key);
        s[key]=node.value===''?null:Number(node.value);
      }else s[key]=node.value;
    });
  }
  const settings=v.refinery;
  $('voiceMode').value=settings?'connected':'classic';
  $('voiceMode').onchange=()=>edit(s=>{
    if($('voiceMode').value==='classic')delete s.refinery;
    else s.refinery={...catalog.refinery.defaults};
    phoneIndex=0;
  });
  for(const key of Object.keys(catalog.refinery.defaults)){
    const node=$(key);
    node.parentElement.hidden=!settings;
    if(!settings)continue;
    node.value=settings[key];
    node.disabled=key==='band_hz'&&!v.radio;
    node.onchange=()=>edit(s=>{
      if(!node.value)throw Error('Enter a value for '+key);
      s.refinery[key]=Number(node.value);
    });
  }
  const join=event.transition;
  $('hearJoin').hidden=$('joinInfo').hidden=!join;
  if(join){
    const prev=events[phoneIndex-1];
    $('hearJoin').disabled=!join.connected;
    $('hearJoin').onclick=()=>{
      const lead=Math.min(prev.frames,5760);
      audition(event.at-lead,lead+Math.min(event.frames,5760));
    };
    const from=join.connected?prev.formants.join(' / ')+' → ':'';
    $('joinInfo').textContent=event.symbol==='_'?'Silent pause · voice state resets':
      (join.connected?prev.symbol+' → '+event.symbol+' · '+join.frames+' transition frames':'Phrase start')+
      ' · F1 / F2 / F3 · '+from+event.formants.join(' / ')+' Hz';
  }
  $('pitch').placeholder=catalog.characters.find(c=>c.id===v.character).pitch+' auto';
  $('delivery').value=v.delivery;
  $('delivery').onchange=()=>edit(s=>{
    s.delivery=$('delivery').value;
    s.text=s.delivery==='speech'?'Relay online!':'';
    s.pronunciations={};s.phones=[];phoneIndex=0;
  });
  $('scriptLine').hidden=v.delivery!=='speech';
  $('callout').value=v.text;
  $('dictionary').value=Object.entries(v.pronunciations).map(kv=>kv.join('=')).join(', ');
  $('callout').disabled=$('dictionary').disabled=frozen;
  $('callout').onchange=()=>edit(s=>{s.text=$('callout').value;phoneIndex=0});
  $('dictionary').onchange=()=>edit(s=>{s.pronunciations=dictionary($('dictionary').value);phoneIndex=0});
  $('roll').onclick=()=>{
    try{
      const r={...single,name:'Cast comparison',cues:[]};
      let at=0;
      for(const {id} of catalog.characters){
        const sound={...v,character:id,pitch:null};
        r.cues.push({...cue,id,at,sound});
        at+=track.frames+12000;
      }
      const ready=render(r);
      base??=current;
      chosen.speech=v.character;
      commit(ready);
    }catch(err){setHint(err.message,true)}
  };
  $('freeze').disabled=frozen;
  $('freeze').textContent=frozen?'Frozen':'Freeze phones';
  $('freeze').onclick=()=>edit(freeze);
  $('revert').hidden=!frozen;
  $('revert').disabled=!v.text&&v.delivery==='speech';
  $('revert').onclick=()=>edit(s=>{s.phones=[];phoneIndex=0});
  $('guide').textContent=frozen
    ? (v.text||v.delivery!=='speech'?'Phone edits are active. Reset to script discards them.':'This take uses explicit phones without a script.')
    : 'Select a phone to edit. The first change freezes this cue. A dash is a pause.';
  $('phone-count').textContent=events.length+' phones · '+(frozen?'Frozen':'Auto');
  $('position').textContent='Frame '+(event.at+cue.at).toLocaleString('en-US')+' · '+
    (event.frames/48).toFixed(1)+' ms'+(event.symbol==='_'?' · Pause':' · '+event.pitch+' → '+event.end_pitch+' Hz');
  const strip=$('phones');
  strip.replaceChildren();
  for(const [i,p] of events.entries()){
    const btn=document.createElement('button');
    const pause=p.symbol==='_';
    btn.textContent=pause?'–':p.symbol;
    btn.className=pause?'pause':catalog.vowels.includes(p.symbol)?'vowel':'';
    btn.style.flexGrow=p.frames;
    btn.dataset.stress=p.stress;
    btn.title=(pause?'Pause':p.symbol)+' · '+p.ms+' ms · Stress '+p.stress;
    btn.setAttribute('aria-label','Phone '+(i+1)+' '+btn.title);
    btn.setAttribute('aria-pressed',i===phoneIndex);
    btn.onclick=()=>{
      phoneIndex=i;drawFactory(cue);
      strip.children[i].focus({preventScroll:true});
    };
    strip.append(btn);
  }
  const selected=strip.children[phoneIndex];
  if(selected.offsetLeft<strip.scrollLeft||selected.offsetLeft+selected.offsetWidth>strip.scrollLeft+strip.clientWidth)
    strip.scrollLeft=selected.offsetLeft-strip.clientWidth/2;
  for(const key of ['symbol','ms','stress','bend']){
    const node=$(key);
    node.value=event[key];
    node.disabled=event.symbol==='_'&&['stress','bend'].includes(key);
    node.onchange=()=>edit(s=>{
      if(!node.value)throw Error('Enter a value for '+key);
      freeze(s)[phoneIndex][key]=key==='symbol'?node.value:Number(node.value);
    });
  }
  $('insert').disabled=events.length>=256;
  $('insert').onclick=()=>edit(s=>freeze(s).splice(++phoneIndex,0,{symbol:'a',ms:100,stress:0,bend:0}));
  $('delete').disabled=events.length===1;
  $('delete').onclick=()=>edit(s=>freeze(s).splice(phoneIndex,1));
}
