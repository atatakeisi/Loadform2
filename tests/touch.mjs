import { chromium } from "playwright-core";
import assert from "node:assert/strict";

const browser = await chromium.launch({
  channel: "chrome",
  args: ["--enable-unsafe-swiftshader"],
});
try {
  for (const [width, height] of [[820,1180], [1180,820], [768,1024], [1024,768]]) {
    const page = await browser.newPage({
      viewport: {width, height}, hasTouch: true, isMobile: true,
    });
    const errors = [];
    page.on("pageerror", e => errors.push(e.message));
    page.setDefaultTimeout(3500);
    await page.goto("http://127.0.0.1:8766/" + "?office=1");
    await page.click('[data-do="openDispatch:0"]');
    const canvas = page.locator(".stage canvas");
    await canvas.scrollIntoViewIfNeeded();
    const rect = await canvas.boundingBox();
    let x = Math.round(rect.x + rect.width * .58);
    let y = Math.round(rect.y + rect.height * .53);
    const turn = page.locator(".turn-button");
    const rows = () => page.locator(".orders tbody").innerText();
    await page.locator(".position-editor summary").evaluate(el => el.click());
    const start = await rows();
    const priority = page.locator(".priority-action");
    assert(await priority.isDisabled());
    const client = await page.context().newCDPSession(page);
    const touch = (type, dx = 0, dy = 0) => client.send("Input.dispatchTouchEvent", {
      type, touchPoints: type === "touchEnd" ? [] : [{ x:x+dx, y:y+dy }],
    });
    await touch("touchStart");
    await touch("touchMove", 6, 1);
    await touch("touchEnd");
    await turn.waitFor();
    assert.equal(await rows(), start);
    assert((await turn.boundingBox()).height >= 44);
    const selected = page.locator(".orders .selected td").nth(5);
    const before = Number(await selected.innerText());
    await turn.tap();
    assert(await priority.isEnabled());
    assert.equal(Number(await selected.innerText()), (before + 90) % 360);
    await page.locator('[data-do="undo"]').tap();
    assert.equal(await rows(), start);
    assert(await priority.isDisabled());
    // Tapping Undo scrolls the title bar into view on landscape tablets.
    await canvas.scrollIntoViewIfNeeded();
    const afterUndo = await canvas.boundingBox();
    x = Math.round(afterUndo.x + afterUndo.width * .58);
    y = Math.round(afterUndo.y + afterUndo.height * .53);
    await touch("touchStart");
    await touch("touchMove", 50, 25);
    await touch("touchEnd");
    await page.locator('[data-do="undo"]').waitFor();
    assert.notEqual(await rows(), start);
    assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    assert.deepEqual(errors, []);
    console.log("PASS", width, height, await turn.innerText());
    await page.close();
  }
} finally {
  await browser.close();
}
