import { chromium } from "playwright-core";
import assert from "node:assert/strict";
let browser = await chromium.launch({
  channel: "chrome",
  args: ["--enable-unsafe-swiftshader"],
});
try {
  const p = await browser.newPage({ viewport: { width: 1400, height: 940 } }),
    errors = [];
  p.on("pageerror", (e) => {
    console.log(e);
    errors.push(e);
  });
  await p.goto("http://127.0.0.1:8766" + "?office=1");
  await p.click('[data-do="openDispatch:0"]');
  await p.waitForSelector("canvas", { timeout: 4000 });
  const rows = () => p.locator(".orders tbody").innerText();
  await p.locator(".position-editor summary").evaluate(el => el.click());
  const start = await rows();
  await p.locator(".edit-row").filter({hasText:/^FOH-1$/}).first().click({timeout:2500});
  await p.selectOption("dialog [name=r]", "1");
  await p.click('[data-do^="adjust:"]');
  const warning = await p.innerText("#editWarning");
  for (const word of ["FOH-1", "SP-3", "重な", "760 mm", "積込", "荷降", "反映していません"])
    assert(warning.includes(word), warning);
  assert.equal(await rows(), start);
  await p.click('[data-do^="draft:"]');
  assert(await p.locator(".float .bad").count());
  await p.click('[data-do="undo"]');
  assert.equal(await rows(), start);
  await p.locator(".edit-row").filter({hasText:/^FOH-1$/}).first().click();
  await p.selectOption("dialog [name=r]", "1");
  await p.click('[data-do^="adjust:"]');
  await p.selectOption("dialog [name=r]", "0");
  assert(await p.locator('[data-do^="draft:"]').isHidden());
  await p.click('[data-do^="adjust:"]');
  assert(await p.locator("dialog").isHidden());
  await p.click('[data-do="undo"]');
  assert.equal(await rows(), start);
  console.log("PASS FOH rotation warning and correction");
  p.setDefaultTimeout(4500);
  const foh = p.locator(".edit-row").filter({hasText:/^FOH-1$/}).first();
  await foh.click();
  await p.selectOption("dialog [name=r]", "1");
  await p.fill("dialog [name=y]", "800");
  await p.click('[data-do="rotatePack:9"]');
  await p.waitForSelector('[data-do="unpin:9"]');
  const cells = foh.locator("xpath=ancestor::tr").locator("td");
  assert.equal(await cells.nth(4).innerText(), "0");
  assert.equal(await cells.nth(5).innerText(), "90");
  assert(await p.locator(".float .pass").count());
  await p.click('[data-do="undo"]');
  assert.equal(await rows(), start);
  console.log("PASS priority rotation and undo");
  for (const [i, y] of [[9, 300], [2, 1400]]) {
    await p.click('.orders [data-do="move:' + i + '"]');
    await p.fill("dialog [name=y]", String(y));
    await p.click('[data-do="pin:' + i + '"]');
  }
  await p.click('[data-do="repack"]');
  await p.waitForSelector(".float .pass");
  assert.equal(await p.locator('[data-do^="unpin:"]').count(), 2);
  assert.equal(await cells.nth(4).innerText(), "0");
  const sp = p.locator('.orders [data-do="move:2"]').locator("xpath=ancestor::tr");
  assert.equal(await sp.locator("td").nth(4).innerText(), "660");
  await p.click('[data-do="unpin:2"]');
  assert.equal(await p.locator('[data-do^="unpin:"]').count(), 1);
  for (let n = 0; n < 4; n++) await p.click('[data-do="undo"]');
  assert.equal(await rows(), start);
  console.log("PASS multiple priority items, compact, unpin and undo");
  const click = (a) =>
    p
      .locator('[data-do="' + a + '"]')
      .first()
      .click({ timeout: 2000 });
  const positions = () => p.locator(".orders tbody tr").evaluateAll(rows =>
    Object.fromEntries(rows.map(row => [row.cells[1].innerText,
      [3,4,5].map(i => Number(row.cells[i].innerText))])));
  const initial = await positions();
  await click("move:4");
  await p.fill("dialog [name=y]", "4650");
  await click("adjust:4");
  await click("compact");
  assert.deepEqual(await positions(), initial);
  await click("undo");
  assert.equal((await positions())["SUB-1"][1], 4650);
  await click("undo");
  await click("run");
  await p.waitForSelector(".stage");
  assert(await p.locator(".float .pass").count());
  await click("undo");
  assert.equal(await rows(), start);
  console.log("PASS compact, auto and undo");
  const canvas = await p.locator(".stage canvas").boundingBox();
  const subX = canvas.x + canvas.width * 0.57;
  const subY = canvas.y + canvas.height * 0.47;
  async function drag(dx, dy) {
    await p.mouse.move(subX, subY);
    await p.mouse.down();
    await p.mouse.move(subX + dx, subY + dy, { steps: 6 });
    console.log(await p.locator("#dragInfo").textContent());
    assert(await p.locator("#dragInfo").isVisible());
    assert.notEqual(await rows(), start);
  }
  await drag(82, 31);
  await p.keyboard.press("r");
  assert((await p.innerText("#dragInfo")).includes("90°"));
  await p.keyboard.press("Escape");
  await p.mouse.up();
  assert.equal(await rows(), start);
  console.log("PASS cancel");
  await drag(82, 31);
  await p.keyboard.press("r");
  await p.mouse.up();
  assert.equal((await positions())["SUB-1"][2], 90);
  await click("compact");
  assert.equal((await positions())["SUB-1"][2], 90);
  assert(await p.locator(".float .pass").count());
  await click("undo");
  await click("undo");
  assert.equal(await rows(), start);
  console.log("PASS rotate while dragging and compact");
  await drag(82, 31);
  const preview = await rows();
  await p.mouse.up();
  assert.equal(await rows(), preview);
  assert(await p.locator(".float .pass").count());
  assert(await p.locator(".orders .selected").count());
  assert(await p.locator('[data-do^="unpin:"]').count());
  console.log("PASS drop and table");
  await click("undo");
  assert.equal(await rows(), start);
  console.log("PASS undo");
  await drag(-60, -23);
  await p.mouse.up();
  assert(await p.locator(".float .bad").count());
  console.log("PASS collision");
  await click("undo");
  await p.mouse.click(subX, subY);
  await click("turn:4");
  assert.equal((await positions())["SUB-1"][2], 90);
  await p.keyboard.press("r");
  assert.equal((await positions())["SUB-1"][2], 180);
  await click("undo");
  await click("undo");
  await p.mouse.click(subX, subY);
  assert(await p.locator("dialog").isVisible());
  await click("close");
  console.log("PASS click");
  await p.mouse.move(780, 548);
  await p.mouse.down();
  await p.mouse.move(850, 520, { steps: 4 });
  await p.mouse.up();
  assert.equal(await rows(), start);
  assert.equal(errors.length, 0);
  console.log("PASS background");
  await p.locator(".orders .edit-row").first().click();
  await p.fill("dialog [name=y]", "4500");
  await p.click('[data-do^="adjust:"]');
  if (await p.locator("dialog").isVisible())
    await p.click('[data-do^="draft:"]');
  assert.equal(
    await p.locator(".orders .selected td").nth(4).innerText(),
    "4500",
  );
  assert((await p.innerText("aside")).includes("4500"));
  assert.equal(errors.length, 0);
  console.log("PASS table edit");
} finally {
  await browser.close();
}
