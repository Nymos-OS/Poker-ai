// 브라우저 안에서 솔버(WebAssembly)를 돌리는 워커. 화면이 멈추지 않게 따로 돈다.
let ex = null;
const ready = fetch('solver.wasm')
  .then(r => { if (!r.ok) throw new Error('solver.wasm ' + r.status); return r.arrayBuffer(); })
  .then(b => WebAssembly.instantiate(b, { env: { progress: (i, e) => postMessage({ type: 'progress', i, e }) } }))
  .then(({ instance }) => { ex = instance.exports; });

onmessage = async ev => {
  try { await ready; } catch (e) { postMessage({ type: 'error', error: '솔버 파일을 못 불러왔어 (' + e.message + ')' }); return; }
  const bytes = new TextEncoder().encode(JSON.stringify(ev.data));
  const p = ex.alloc(bytes.length);
  new Uint8Array(ex.memory.buffer, p, bytes.length).set(bytes);
  let code;
  try { code = ex.solve(p, bytes.length); } catch (e) { postMessage({ type: 'error', error: '계산 중 오류 (' + e.message + ')' }); return; }
  ex.dealloc(p, bytes.length);
  const out = JSON.parse(new TextDecoder().decode(new Uint8Array(ex.memory.buffer, ex.result_ptr(), ex.result_len())));
  postMessage(code ? { type: 'error', error: out.error } : { type: 'done', out });
};
