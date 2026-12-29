// SPDX-License-Identifier: Apache-2.0
// No bundler, Node runtime or network required. One device per WASM instance.
export async function createCartridge(wasm){
  const built=await WebAssembly.instantiate(wasm,{});
  const api=(built.instance||built).exports;
  if(api.dml_version()!==1)throw Error('Unsupported Demolab ABI');
  const encoder=new TextEncoder(),decoder=new TextDecoder('utf-8',{fatal:true});
  function submit(bytes,call){
    if(!(bytes instanceof Uint8Array)||bytes.length>65536)throw RangeError('Expected up to 65536 bytes');
    const ptr=api.dml_input();
    new Uint8Array(api.memory.buffer,ptr,bytes.length).set(bytes);
    const n=call(bytes.length),address=api.dml_response();
    const reply=JSON.parse(decoder.decode(new Uint8Array(api.memory.buffer,address,n)));
    if(!reply.ok){
      const {code,path,message}=reply.error;
      throw Object.assign(Error(path+' — '+message),{code,path});
    }
    return reply.result;
  }
  const send=q=>submit(encoder.encode(JSON.stringify(q)),api.dml_send);
  function pull(frames,output){
    if(!Number.isInteger(frames)||frames<1||frames>4096)throw RangeError('Expected 1–4096 frames');
    if(output!==undefined&&(!(output instanceof Int16Array)||output.length!==2*frames))
      throw RangeError('Expected two signed samples per frame');
    const address=api.dml_pull(frames);
    if(!address)throw Error('Load a bank first');
    const pcm=new Int16Array(api.memory.buffer,address,2*frames);
    if(!output)return pcm.slice();
    output.set(pcm);
    return output;
  }
  return {
    rate:48000,
    pack(manifest){
      const {bank_hex}=send({op:'pack',manifest});
      return Uint8Array.from(bank_hex.match(/../g),b=>parseInt(b,16));
    },
    load:bytes=>submit(bytes,api.dml_load),
    queue:event=>send({op:'queue',event}),
    queueBatch:events=>send({op:'queue_batch',events}),
    queueAuto:(frame,asset,gain=100,pan=0)=>send({op:'queue_auto',frame,asset,gain,pan}),
    schedule:log=>send({op:'schedule',log}),
    reset:()=>send({op:'reset'}),
    stats:()=>send({op:'stats'}),
    unload:()=>api.dml_unload(),
    pull
  };
}

// Offline recipe compiler. Each request owns its copied output, including
// after another request grows WASM memory. JSON errors stay in the envelope.
export async function createAgent(wasm){
  const built=await WebAssembly.instantiate(wasm,{});
  const api=(built.instance||built).exports;
  const encoder=new TextEncoder(),decoder=new TextDecoder('utf-8',{fatal:true});
  function request(query){
    const bytes=encoder.encode(typeof query==='string'?query:JSON.stringify(query));
    if(bytes.length>65536)throw RangeError('Request exceeds 65536 UTF-8 bytes');
    const ptr=api.input();
    new Uint8Array(api.memory.buffer,ptr,bytes.length).set(bytes);
    const size=api.run(bytes.length);
    const json=JSON.parse(decoder.decode(new Uint8Array(api.memory.buffer,api.response(),size)));
    const audio=new Uint8Array(api.memory.buffer,api.audio(),api.audio_len()).slice();
    return {json,audio};
  }
  return {
    request,
    preflight:jsonl=>request({op:'preflight',jsonl}).json,
    batch(jsonl){
      const {json,audio}=request({op:'batch',jsonl});
      const files=new Map();
      if(json.ok)for(const row of json.result.jobs){
        if(row.ok)files.set(row.file,audio.subarray(row.offset,row.offset+row.bytes));
      }
      return {json,files};
    }
  };
}
