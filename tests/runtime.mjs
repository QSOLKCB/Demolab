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
for(const size of [63,128,800,4096]){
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
device.unload();
assert.throws(()=>device.stats());
console.log('PASS WASM SDK, independent devices and 63/128/800/4096 frame pulls','4dbdab3942c230d8f0555fdf45cee2c49070b9ebae01fb965ac1254baaa35a67');
