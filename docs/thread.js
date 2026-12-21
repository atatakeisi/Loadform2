import init, { trials } from "./pkg/loadform.js?v=0.3.1";
const ready = init({ module_or_path: new URL("./pkg/loadform_bg.wasm?v=0.3.1", import.meta.url) });
self.onmessage = async ({ data }) => {
  await ready;
  trials(data, result => self.postMessage(result));
};
