import init, { start } from "./pkg/loadform.js";
try {
  await init();
  start();
} catch (error) {
  document.querySelector("main").textContent = "起動できませんでした。ページを再読み込みしてください。";
  console.error(error);
}
