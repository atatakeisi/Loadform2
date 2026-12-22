import assert from "node:assert/strict";
import { chromium } from "playwright-core";

const browser = await chromium.launch({ channel: "chrome", args: ["--enable-unsafe-swiftshader"] });
try {
  const p = await browser.newPage({ viewport: { width: 1440, height: 1000 }, hasTouch: true });
  p.setDefaultTimeout(5000);
  const errors = [];
  p.on("pageerror", e => errors.push(e.message));
  p.on("dialog", dialog => dialog.accept());
  const button = key => p.locator('[data-do="' + key + '"]').first();
  const click = key => button(key).click();
  const input = name => p.locator("[name=" + name + "]");
  const stock = () => p.innerText("#stockSum0");
  const rows = () => p.locator(".orders tr[data-index]").count();
  const origin = "http://127.0.0.1:8766/";
  await p.goto(origin + "guide.html");
  await p.evaluate(async () => {
    const s = await (await fetch("sample.json")).json();
    await new Promise((resolve, reject) => {
      const request = indexedDB.open("loadform", 1);
      request.onupgradeneeded = () => {
        request.result.createObjectStore("versions", { autoIncrement: true }).add({ s, time: "移行前" });
      };
      request.onsuccess = () => {
        request.result.close();
        resolve();
      };
      request.onerror = () => reject(request.error);
    });
  });
  await p.goto(origin + "?office=1");
  await click("page:5");
  await p.waitForSelector("#hist:has-text('移行前')");
  await click("page:2");
  await click("edit:0");
  await input("stock").fill("5");
  await click("commit");
  await click("catalogSave");
  await click("approve");
  await p.waitForSelector("output:has-text('保有マスターを保存')");
  await p.reload();
  await click("page:1");
  assert.match(await stock(), /4 \/ 12/);
  await click("page:3");
  await click("catalogImport");
  await click("approve");
  await p.waitForSelector("output:has-text('取り込みました')");
  await click("page:8");
  await click("page:1");
  assert.match(await stock(), /4 \/ 5/);
  await input("dispatchPlate").fill("練馬 100 い 20-02");
  await click("applyOnly");
  await p.waitForSelector("output:has-text('重複')");
  await input("plateChoice").selectOption("品川 100 あ 10-02");
  await click("applyOnly");
  assert.match(await p.innerText(".truck-tag"), /10-02/);
  await click("page:0");
  await click("palette");
  await button("place:0").tap();
  assert.equal(await rows(), 17);
  assert(await button("place:0").isDisabled());
  assert.match(await p.innerText("[data-card='0']"), /在庫なし/);
  await click("unload:4");
  assert.equal(await rows(), 16);
  await click("undo");
  assert.equal(await rows(), 17);
  await click("undo");
  assert.equal(await rows(), 16);

  await click("page:1");
  await click("selectDispatch:1");
  await input("vehicle").selectOption("V01");
  assert.equal(await input("dispatchPlate").inputValue(), "品川 100 あ 10-01");
  await click("applyOnly");
  await click("addDispatch");
  await input("vehicle").selectOption("V01");
  assert.match(await p.innerText("#plateFields"), /保管 2 台を超える/);
  assert.equal(await input("dispatchPlate").inputValue(), "");
  await input("dispatchPlate").fill("傭車 30-04");
  await click("applyOnly");
  assert.match(await p.innerText(".truck-tag"), /30-04/);
  await click("new");
  await p.waitForFunction(() => document.querySelector("[name=name]")?.value === "新規案件");
  assert.match(await stock(), /0 \/ 5/);
  await click("page:0");
  assert.equal(await rows(), 0);
  await input("paletteQuery").fill("FOH");
  assert.equal(await p.locator(".stock-card").count(), 1);
  await input("paletteQuery").fill("");
  async function drop(view) {
    await click("view:" + view);
    const scene = await p.locator(view === 0 ? "#scene canvas" : "#scene svg").boundingBox();
    const card = await p.locator("[data-card='0'] b").boundingBox();
    await p.mouse.move(card.x + 5, card.y + 5);
    await p.mouse.down();
    await p.mouse.move(scene.x + scene.width / 2, scene.y + scene.height / 2, { steps: 6 });
    assert(await p.locator("#cardGhost").isVisible());
    assert(await p.locator("#scene[data-drop]").isVisible());
    await p.mouse.up();
    assert(await p.locator("#cardGhost").isHidden());
  }
  for (const view of [0, 1, 2, 3]) {
    await drop(view);
    assert.equal(await rows(), 1);
    assert.match(await p.innerText(".action-log"), /SP-1/);
    if (view === 1) {
      const rect = p.locator("[data-pick='0'] rect");
      assert(Math.abs(Number(await rect.getAttribute("x")) - 815) < 15);
      assert(Math.abs(Number(await rect.getAttribute("y")) - 2680) < 15);
    }
    await click("undo");
    assert.equal(await rows(), 0);
  }
  await drop(0);
  await drop(0);
  assert.match(await p.innerText(".stage"), /条件違反/);
  assert.equal(await button("flow").count(), 0);
  await click("page:5");
  assert.equal(await button("relayReview").count(), 0);
  await click("page:0");
  await click("unload:1");
  await p.locator(".position-editor summary").click();
  await click("move:0");
  await p.locator('dialog [data-do="unload:0"]').click();
  assert.equal(await rows(), 0);
  assert.deepEqual(errors, []);
  console.log("PASS catalog isolation, daily plates, touch, stock, four drop views, audit and undo");
} finally {
  await browser.close();
}
