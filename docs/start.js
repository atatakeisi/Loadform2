import init, { start, restore_master, unpublished } from "./pkg/loadform.js?v=0.5.5-5";
import { setup } from "./handover.js?v=0.5.5-5";
try {
  await init({ module_or_path: new URL("./pkg/loadform_bg.wasm?v=0.5.5-5", import.meta.url) });
  setup(start, restore_master, unpublished);
} catch {
  document.querySelector("#workspace").hidden = false;
  document.querySelector("main").textContent = "起動できませんでした。ページを再読み込みしてください。";
}
