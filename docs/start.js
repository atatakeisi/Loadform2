import init, { start } from "./pkg/loadform.js?v=0.4.2";
try {
  await init({ module_or_path: new URL("./pkg/loadform_bg.wasm?v=0.4.2", import.meta.url) });
  start();
} catch (error) {
  document.querySelector("main").textContent = "起動できませんでした。ページを再読み込みしてください。";
  console.error(error);
}
