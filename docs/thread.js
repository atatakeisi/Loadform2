import init, { trials } from "./pkg/loadform.js";
const ready = init();
self.onmessage = async ({ data }) => {
  await ready;
  trials(data, result => self.postMessage(result));
};
