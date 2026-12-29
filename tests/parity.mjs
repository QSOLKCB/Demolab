import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {soundEngine} from '../web/engine.js';

const run = await soundEngine(readFileSync('target/wasm32-unknown-unknown/release/demolab_core.wasm'));
const hash = bytes => createHash('sha256').update(bytes).digest('hex');
const root = process.argv[2];
const queries = [];
for (const preset of ['relay','pursuit','orbital','launch','rollcall','cries','foundry','steps','engine','dockyard']) {
  const recipe = JSON.parse(readFileSync('examples/'+preset+'.json','utf8'));
  const voice = ['rollcall','cries'].includes(preset);
  const noise = ['foundry','steps','engine','dockyard'].includes(preset);
  if (voice||noise) queries.push({id:preset+'-freeze',op:'freeze',recipe});
  for (const select of voice ? ['mix','speech'] : noise ? ['mix','sfx'] : ['mix','speech','sfx','music']) {
    queries.push({id:preset+'-'+select,op:'render',recipe,select});
  }
  queries.push({id:preset,op:'plan',recipe});
}
for(const mode of ['direct','continuous']){
  const recipe=JSON.parse(readFileSync('examples/revs.json'));
  Object.assign(recipe.cues[0].sound.drive,{mode,ramp_ms:mode==='direct'?0:10});
  queries.push({op:'render',id:'revs-'+mode,recipe},{op:'plan',recipe},{op:'inspect',recipe,at:24000});
}
const one = sound => ({format:'demolab.v1',name:'Test',cues:[{id:'test',sound}]});
for(const patch of ['laser','explosion','pickup','siren','lock','ignition','hit','jump'])
  queries.push({id:patch,op:'render',recipe:one({kind:'sfx',patch,tone:200,duration_ms:800})});
for(const style of ['drift','disco'])
  queries.push({id:style,op:'render',recipe:one({kind:'music',style,root:55,bpm:137})});
const yard=JSON.parse(readFileSync('examples/switchyard.json'));
queries.push({op:'plan',recipe:yard},{op:'render',recipe:yard,id:'switchyard'},{op:'example',preset:'switchyard'});
for(const interpolate of ['midi','velocity']){
  queries.push({op:'cell',recipe:yard,cell:{cue:'score',pattern:'east',instrument:'bell',row:0,note:{interpolate,end_row:12}}});
}
for(const bpm of [60,137,220]){
  const recipe=structuredClone(yard);
  recipe.cues[0].at=317;
  recipe.cues[0].sound.bpm=bpm;
  queries.push({op:'render',recipe,id:'automated-'+bpm});
}
queries.push({id:'catalog',op:'voices'});
for(const [i,recipe] of [JSON.parse(readFileSync('examples/refinery.json')),
  one({kind:'voice',text:'Airlock?',refinery:{join_ms:50,expression:150,formant_pct:120}}),
  one({kind:'voice',character:'droid',delivery:'fall',radio:100,refinery:{join_ms:0,band_hz:1800}})
].entries()){
  queries.push({op:'plan',recipe},{op:'freeze',recipe},{op:'render',id:'refinery-'+i,recipe});
}
queries.push({id:'custom',op:'render',recipe:one({kind:'voice',radio:93,pitch:65,speed:60,
  phones:[{symbol:'a',ms:450,bend:-120,stress:2},{symbol:'_',ms:80},{symbol:'S',ms:90}]})});
queries.push({id:'callsign',op:'render',recipe:one({kind:'voice',text:'QSOL!',accent:'broad',
  pronunciations:{qsol:'kUsOl'}})});
for(const patch of ['shatter','press','turbine','hail','reactor']){
  const recipe=one({kind:'noise',patch,variation:4294967295,duration_ms:1337});
  queries.push({op:'plan',recipe},{op:'render',recipe,id:'design-'+patch});
}
queries.push({op:'render',id:'particles-max',recipe:one({kind:'noise',patch:'hail',duration_ms:12000,
  layers:[{id:'tap',source:'particles',hz:10000,level:100,particles:{density:96,decay_ms:250,scatter:100,hardness:100}}]})});
queries.push({id:'patches',op:'patches'});
queries.push({id:'family',op:'variants',recipe:one({kind:'noise',patch:'footstep',surface:'metal',variation:99}),count:8});
for (const job of readFileSync('examples/noise-bank.jsonl','utf8').trim().split('\n')) queries.push(JSON.parse(job));
queries.push({id:'custom-noise',op:'render',recipe:one({kind:'noise',patch:'impact',variation:4294967295,
  layers:[{id:'whip',source:'noise',level:80,hz:7300,end_hz:110,attack_pct:5,release_pct:95,pulse_hz:21}]})});
for(const preset of ['suite','title','stage','boss']){
  const recipe=run({op:'example',preset}).json.result;
  queries.push({id:preset,op:'example',preset},{id:preset+'-plan',op:'plan',recipe});
  for(const select of ['mix','music'])queries.push({id:preset+'-'+select,op:'render',recipe,select});
}
const score=JSON.parse(readFileSync('examples/suite.json','utf8'));
const edit={op:'cell',recipe:score,cell:{cue:'score',pattern:'title',row:0,instrument:'lead',note:{midi:75,length:2,velocity:88}}};
queries.push(edit);
const edited=run(edit).json.result;
edited.cues[0].sound.instruments[0].wave[7]=-127;
edited.cues[0].sound.bpm=137;
queries.push({id:'custom-tracker',op:'render',recipe:edited});
queries.push({op:'mappings'});
for (const mapping of ['linear','delta','rank','quadratic']){
  const recipe=run({op:'example',preset:'orbit'}).json.result;
  recipe.cues[0].sound.mapping=mapping;
  const frozen=run({op:'freeze',recipe}).json.result;
  const curve={op:'curve',recipe:frozen,cue:'signal',curve:{points:[{row:0,value:89},{row:1,value:55}]}};
  const derive={op:'derive',recipe:run(curve).json.result};
  const cell={op:'cell',recipe:run(derive).json.result,cell:{cue:'signal',pattern:'series',instrument:'bass',
    row:0,note:{midi:51,length:2,velocity:69}}};
  const take=run(cell).json.result;
  queries.push(curve,derive,cell,{op:'undo',recipe:take},{op:'original',recipe:take},{op:'remap',recipe:take},
    {op:'render',recipe:take,id:'derived-'+mapping});
  queries.push({op:'plan',recipe},{op:'freeze',recipe},{op:'render',recipe:frozen,id:'spectral-'+mapping},
    {op:'inspect',recipe,select:'music',at:54000},{op:'inspect',recipe:frozen});
}
queries.push({op:'inspect',recipe:score,select:'speech'});
const tone=JSON.parse(readFileSync('examples/oscillator.json'));
const detailed={op:'inspect',recipe:tone,at:12000,workbench:{midi:93}};
const bench=run(detailed).json.result.workbench;
queries.push(detailed,
  {op:'inspect',recipe:tone,select:'speech',workbench:{midi:24}},
  {op:'inspect',recipe:tone,at:23999,workbench:{start:23999,midi:99}},
  {op:'inspect',recipe:yard,workbench:{start:157423,end:157905}},
  {op:'render',id:'harmonics',recipe:bench.patch},
  {op:'render',id:'rms-series',recipe:bench.envelope});
for(const [grid,bpm] of [['half_beat',137],['beat',150],['bar',143]]){
  const recipe=run({op:'example',preset:'chase'}).json.result;
  Object.assign(recipe.cues[0].sound,{grid,bpm});
  recipe.cues[0].at=311;
  const frozen=run({op:'freeze',recipe}).json.result;
  queries.push({op:'plan',recipe},{op:'conduct',recipe},{op:'freeze',recipe},
    {op:'render',recipe:frozen,id:'run-'+grid},{op:'render',recipe,select:'music',id:'music-'+grid});
}
for(const [grid,bpm,fade_rows] of [['half_beat',137,2],['beat',150,4],['bar',143,16]]){
  const recipe=run({op:'example',preset:'living'}).json.result;
  Object.assign(recipe.cues[0].sound,{grid,bpm,fade_rows});
  recipe.cues[0].at=317;
  const frozen=run({op:'freeze',recipe}).json.result;
  queries.push({op:'conduct',recipe},{op:'freeze',recipe},{op:'render',recipe:frozen,id:'living-'+grid});
}
queries.push({op:'mixer'});
for(const frequency_hz of [40,18000]){
  const recipe=run({op:'example',preset:'master'}).json.result;
  Object.assign(recipe.mixer.master,{frequency_hz,q_tenths:80,width:200,gain_db:12,trim_db:12,release_ms:0});
  queries.push({op:'meters',recipe},{op:'render',id:'bell-'+frequency_hz,recipe});
}
for(const preset of ['indoor','outdoor','master']){
  const recipe=run({op:'example',preset}).json.result;
  queries.push({op:'example',preset},{op:'mix',preset:'neutral',recipe},{op:'meters',recipe},
    {op:'inspect',recipe,select:'sfx'},{op:'plan',recipe});
  for(const select of ['mix','speech','sfx','music']){
    queries.push({op:'render',id:preset+'-'+select,recipe,select,monitor:select==='mix'});
  }
}
for(const preset of ['indoor','outdoor']){
  const recipe=run({op:'example',preset}).json.result;
  recipe.cues[0].spatial.acoustics={y_cm:75,to_y_cm:-20,listener_cm:[40,15,-50],facing:'right',
    end_occlusion:65,reflections:40};
  queries.push({op:'plan',recipe},{op:'meters',recipe},{op:'render',recipe,id:'space-'+preset},
    {op:'render',recipe,select:'sfx',id:'space-sfx-'+preset});
}
for(const oscillator of [{kind:'table'},{kind:'additive',partials:[90,0,-30,12,0,0,0,2]},
                         {kind:'fm',ratio:2,depth:100},{kind:'pm',ratio:8,depth:90}]){
  const recipe=run({op:'example',preset:'title'}).json.result;
  Object.assign(recipe.cues[0].sound.instruments[0],{oscillator,cutoff_hz:2700,sweep_pct:400});
  queries.push({op:'plan',recipe},{op:'render',id:'osc-'+oscillator.kind,recipe});
}
for(const source of ['sine','band_triangle','band_motor','band_saw','band_square']){
  const recipe=JSON.parse(readFileSync('examples/revs.json'));
  recipe.cues[0].sound.layers=[{source,id:'motor',level:55,hz:2900}];
  queries.push({op:'render',id:'drive-'+source,recipe},{op:'render',id:'hit-'+source,
    recipe:one({kind:'noise',patch:'blaster',layers:[{id:'hit',source,hz:10000,end_hz:10,
      level:80,attack_pct:1,release_pct:99}]})});
}
queries.push({op:'render',id:'approaching-saw',recipe:{format:'demolab.v1',name:'Approach',
  cues:[{id:'saw',spatial:{x_cm:6960,to:[100,0],acoustics:{}},sound:{kind:'noise',patch:'machinery',
    duration_ms:1000,layers:[{id:'one',source:'band_saw',hz:3600,level:50}]}}]}});
const native=spawnSync('target/release/demolab',['api','--out',root],
  {input:queries.map(q=>JSON.stringify(q)).join('\n'),encoding:'utf8',maxBuffer:8*1024*1024});
assert.equal(native.status,0,native.stderr+native.stdout.slice(-400));
const lines=native.stdout.trim().split('\n').map(s=>JSON.parse(s));
assert.equal(lines.length,queries.length);
for(const [i,q] of queries.entries()){
  const {json,wav}=run(q);
  assert(json.ok,JSON.stringify(json.error));
  const expected=lines[i];
  delete expected.result.files;
  delete expected.result.output;
  assert.deepEqual(json,expected);
  if(q.op==='render'){
    const disk=readFileSync(join(root,q.id,q.select||'mix')+'.wav');
    assert(Buffer.from(wav).equals(disk),q.id);
    assert.equal(hash(wav),json.result.wav_sha256);
    assert(json.result.peak>0);
    console.log(q.id,json.result.frames,json.result.clipped,hash(wav));
  }else assert.equal(wav.length,0);
}
const failure=run({op:'render',recipe:one({kind:'sfx',patch:'missing'})});
assert(!failure.json.ok);
assert.equal(failure.wav.length,0);
console.log('Native/WASM parity',queries.length);
