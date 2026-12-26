// Raw ABI adapter shared by the UI and Bun parity tests. Views never outlive a call.
export async function soundEngine(wasm) {
  const { instance } = await WebAssembly.instantiate(wasm, {});
  const api = instance.exports;
  const encoder = new TextEncoder(), decoder = new TextDecoder('utf-8', { fatal: true });
  return request => {
    const bytes = encoder.encode(JSON.stringify(request));
    if (bytes.length > 65536) throw Error('The request exceeds 65,536 UTF-8 bytes.');
    const address = api.input();
    new Uint8Array(api.memory.buffer, address, bytes.length).set(bytes);
    const length = api.run(bytes.length);
    const json = JSON.parse(decoder.decode(new Uint8Array(api.memory.buffer, api.response(), length)));
    const wav = new Uint8Array(api.memory.buffer, api.audio(), api.audio_len()).slice();
    return { json, wav };
  };
}
