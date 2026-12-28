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
device.unload();
assert.throws(()=>device.stats());
console.log('PASS WASM SDK, independent devices and Relay Run and edge frame pulls','4dbdab3942c230d8f0555fdf45cee2c49070b9ebae01fb965ac1254baaa35a67');
