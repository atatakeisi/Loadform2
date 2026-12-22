import init, { trials } from "./pkg/loadform.js?v=0.5.5-4";
const ready = init({ module_or_path: new URL("./pkg/loadform_bg.wasm?v=0.5.5-4", import.meta.url) });
self.onmessage = async ({ data }) => {
  await ready;
  trials(data, result => self.postMessage(result));
};
