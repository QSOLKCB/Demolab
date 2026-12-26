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
for (const preset of ['relay','pursuit','orbital','launch','rollcall','cries','foundry','steps','engine']) {
  const recipe = JSON.parse(readFileSync('examples/'+preset+'.json','utf8'));
  const voice = ['rollcall','cries'].includes(preset);
  const noise = ['foundry','steps','engine'].includes(preset);
  if (voice||noise) queries.push({id:preset+'-freeze',op:'freeze',recipe});
  for (const select of voice ? ['mix','speech'] : noise ? ['mix','sfx'] : ['mix','speech','sfx','music']) {
    queries.push({id:preset+'-'+select,op:'render',recipe,select});
  }
  queries.push({id:preset,op:'plan',recipe});
}
const one = sound => ({format:'demolab.v1',name:'Test',cues:[{id:'test',sound}]});
for(const patch of ['laser','explosion','pickup','siren','lock','ignition','hit','jump'])
  queries.push({id:patch,op:'render',recipe:one({kind:'sfx',patch,tone:200,duration_ms:800})});
for(const style of ['drift','disco'])
  queries.push({id:style,op:'render',recipe:one({kind:'music',style,root:55,bpm:137})});
queries.push({id:'catalog',op:'voices'});
queries.push({id:'custom',op:'render',recipe:one({kind:'voice',radio:93,pitch:65,speed:60,
  phones:[{symbol:'a',ms:450,bend:-120,stress:2},{symbol:'_',ms:80},{symbol:'S',ms:90}]})});
queries.push({id:'callsign',op:'render',recipe:one({kind:'voice',text:'QSOL!',accent:'broad',
  pronunciations:{qsol:'kUsOl'}})});
queries.push({id:'patches',op:'patches'});
queries.push({id:'family',op:'variants',recipe:one({kind:'noise',patch:'footstep',surface:'metal',variation:99}),count:8});
for (const job of readFileSync('examples/noise-bank.jsonl','utf8').trim().split('\n')) queries.push(JSON.parse(job));
queries.push({id:'custom-noise',op:'render',recipe:one({kind:'noise',patch:'impact',variation:4294967295,
  layers:[{id:'whip',source:'noise',level:80,hz:7300,end_hz:110,attack_pct:5,release_pct:95,pulse_hz:21}]})});
const native=spawnSync('target/release/demolab',['api','--out',root],
  {input:queries.map(q=>JSON.stringify(q)).join('\n'),encoding:'utf8',maxBuffer:4*1024*1024});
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
