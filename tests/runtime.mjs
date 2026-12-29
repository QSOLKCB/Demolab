import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createCartridge} from '../sdk/demolab.js';

const wasm=readFileSync('target/wasm32-unknown-unknown/release/demolab_core.wasm');
const device=await createCartridge(wasm);
const log=JSON.parse(readFileSync('examples/relay-events.json'));
const bytes=device.pack(JSON.parse(readFileSync('examples/relay-bank.json')));
const hash=b=>createHash('sha256').update(b).digest('hex');
assert.equal(hash(bytes),log.bank_sha256);
assert.throws(()=>device.pull(1));
const meta=device.load(bytes);
assert.deepEqual(device.pack(meta.manifest),bytes);
assert.equal(meta.pcm_bytes,1704768);
const other=await createCartridge(wasm);
other.load(bytes);
other.schedule(log);
const sizes=[1,63,64,127,128,256,317,512,800,1024,4096];
for(const size of sizes){
  device.schedule(log);
  const corrupt=bytes.slice();corrupt[60]^=1;
  assert.throws(()=>device.load(corrupt));
  assert.throws(()=>device.schedule({...log,bank_sha256:'bad'}));
  assert.throws(()=>device.pull(4097));
  const pcm=new Int16Array(log.frames*2);
  for(let i=0;i<log.frames;i+=size){
    const n=Math.min(log.frames-i,size);
    device.pull(n,pcm.subarray(i*2,(i+n)*2));
  }
  assert.equal(device.stats().frame,log.frames);
  assert.equal(device.stats().clipped,0);
  assert.equal(hash(pcm),'4dbdab3942c230d8f0555fdf45cee2c49070b9ebae01fb965ac1254baaa35a67');
}
assert.equal(other.stats().frame,0);
device.reset();
for(const event of log.events)device.queue(event);
assert.deepEqual(device.pull(800),other.pull(800));
const edges=JSON.parse(readFileSync('examples/relay-edges.json'));
for(const size of sizes){
  device.schedule(edges);
  const pcm=new Int16Array(edges.frames*2);
  for(let i=0;i<edges.frames;i+=size){
    const n=Math.min(edges.frames-i,size);
    device.pull(n,pcm.subarray(i*2,(i+n)*2));
  }
  assert.equal(hash(pcm),'e277df8b685887488c3d628230f372ebc4a23e82e8ee76f0a44347494af73b0a');
}
device.reset();
const resolved=device.queueAuto(0,'motor');
assert.deepEqual(resolved,{frame:0,command:{op:'play',slot:0,asset:'motor',gain:100,pan:0}});
assert.equal(device.queueAuto(0,'motor',55,-70).command.slot,1);
const state=device.stats();
assert.throws(()=>device.queueBatch([edges.events[0],{frame:128,command:{op:'stop',slot:16}}]));
assert.deepEqual(device.stats(),state);
device.queueBatch([{frame:1,command:{op:'stop',slot:0}}]);
assert.equal(device.queueAuto(1,'motor').command.slot,0);
device.pull(2);
assert.equal(device.stats().active_mask,3);
assert.equal(device.stats().replacements,0);
device.reset();
const streamed=new Int16Array(log.frames*2);
for(let frame=0;frame<log.frames;frame+=317){
  const end=Math.min(frame+317,log.frames);
  const page=log.events.filter(e=>frame<=e.frame&&e.frame<end);
  if(page.length)device.queueBatch(page);
  device.pull(end-frame,streamed.subarray(frame*2,end*2));
}
assert.equal(hash(streamed),'4dbdab3942c230d8f0555fdf45cee2c49070b9ebae01fb965ac1254baaa35a67');
assert.equal(device.stats().max_active,3);
const motor=meta.manifest.assets.find(a=>a.id==='motor');
const shared=device.load(device.pack({...meta.manifest,assets:[motor,{...motor,id:'one',looped:false}]}));
assert.equal(shared.unique_clips,1);
assert.equal(shared.saved_pcm_bytes,shared.pcm_bytes/2);
assert.equal(shared.assets[1].pcm_source,'motor');
device.unload();
assert.throws(()=>device.stats());
console.log('PASS WASM SDK, independent devices and Relay Run and edge frame pulls','4dbdab3942c230d8f0555fdf45cee2c49070b9ebae01fb965ac1254baaa35a67');

// The agent SDK retains output across calls and exposes per-line diagnostics.
const {createAgent}=await import('../sdk/demolab.js');
const agent=await createAgent(wasm);
const jsonl=readFileSync('examples/bank.jsonl','utf8');
const dry=agent.preflight(jsonl);
assert.equal(dry.result.frames,408096);
const batch=agent.batch(jsonl);
assert.equal(batch.files.size,3);
assert.equal(batch.json.result.bytes,1632516);
assert.equal(agent.request('{').json.ok,false);
assert.equal(agent.request({op:'describe'}).audio.length,0);
assert.throws(()=>agent.request('é'.repeat(32769)),RangeError);
for(const row of batch.json.result.jobs){
  const wav=batch.files.get(row.file);
  assert.equal(hash(wav),row.wav_sha256);
  assert.deepEqual(agent.request(jsonl.split('\n')[row.line-1]).audio,wav);
}
const partial=agent.batch('{\n'+jsonl);
assert.equal(partial.json.result.failed,1);
assert.deepEqual(partial.files,batch.files);
console.log('PASS offline agent SDK preflight, extraction, recovery and retained WAVs');

// Check the same approved WAVs as the native portability jobs. Reuse one
// instance for two complete passes and observe linear memory after warmup.
const api=(await WebAssembly.instantiate(wasm,{})).instance.exports;
const encoder=new TextEncoder(),decoder=new TextDecoder();
function send(query){
  const bytes=encoder.encode(JSON.stringify(query)),p=api.input();
  new Uint8Array(api.memory.buffer,p,bytes.length).set(bytes);
  const n=api.run(bytes.length);
  const reply=JSON.parse(decoder.decode(new Uint8Array(api.memory.buffer,api.response(),n)));
  assert(reply.ok,JSON.stringify(reply.error));
  return reply.result;
}
const pins=readFileSync('tests/presets.sha256','utf8').trim().split(/\r?\n/).map(line=>line.split('  '));
assert.deepEqual(send({op:'describe'}).presets,pins.map(row=>row[1]));
const pages=[];
for(let pass=0;pass<2;pass++){
  for(const [expected,preset] of pins){
    const recipe=send({op:'example',preset});
    assert.equal(api.audio_len(),0);
    const result=send({op:'render',recipe});
    const wav=new Uint8Array(api.memory.buffer,api.audio(),api.audio_len());
    assert.equal(hash(wav),expected,preset);
    assert.equal(wav.length,result.frames*4+44);
  }
  pages.push(api.memory.buffer.byteLength/65536);
}
console.log('WASM preset passes',pins.length,'linear memory pages',pages);
