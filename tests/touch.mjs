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
  for (const [width,height] of [[390,844],[440,956],[768,1024],[1024,768],[820,1180],[1180,820],[1024,1366],[1366,1024],[1440,900]]) {
    const touch = width !== 1440;
    const page = await browser.newPage({viewport:{width,height}, hasTouch:touch, isMobile:touch});
    page.setDefaultTimeout(4000);
    await checkSelection(page,touch);
    console.log("PASS switches and plate",width,height);
    await page.close();
  }
} finally {
  await browser.close();
}

async function checkSelection(page, touch) {
  const act = action => page.locator(`[data-do="${action}"]`).first().click();
  const fits = async () => assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  async function toggle(input, on, padding=false) {
    await input.evaluate(el => el.scrollIntoView({block:"center", behavior:"instant"}));
    const box = await input.boundingBox();
    assert(box.height >= 44 && box.width >= 44);
    if (padding) {
      const row = input.locator("xpath=ancestor::*[self::tr or contains(@class,'pick-car')][1]");
      const bounds = await row.boundingBox();
      const point = [bounds.x+3,bounds.y+bounds.height/2];
      if (touch) await page.touchscreen.tap(...point);
      else await page.mouse.click(...point);
    } else if (touch) {
      await page.touchscreen.tap(box.x + box.width/2, box.y + (on ? 3 : box.height-3));
    } else await page.mouse.click(box.x + box.width/2, box.y + (on ? 3 : box.height-3));
    assert.equal(await input.isChecked(), on);
  }
  await page.goto("http://127.0.0.1:8766/?office=1");
  await act("page:3");
  await act("catalogSave");
  await act("approve");
  await page.waitForSelector("#catalogState:has-text('第1版')");
  await act("festival");
  await page.click(".pick-list summary");
  const gear = page.locator("[name=unit0]");
  await toggle(gear,true);
  await page.click("[name=qty0]");
  assert(await gear.isChecked());
  await fits();
  await toggle(gear,false);
  await toggle(gear,true,true);
  await toggle(gear,false,true);
  await page.click(".pick-fleet summary");
  for (const padding of [false,true]) for (const n of [1,0]) {
    await toggle(page.locator("[name=car0]"), Boolean(n),padding);
    assert.equal(await page.innerText("#pickTruckCount"), n+" / 10 台");
    assert.equal(await page.locator(".dispatch-order-row").count(), n);
    await fits();
  }
  await page.goto("http://127.0.0.1:8766/?mode=viewer");
  await page.waitForSelector(".staff-start");
  assert(await page.isDisabled(".staff-fresh-bar button"));
  assert(await page.locator(".staff-start .primary").evaluate(el=>el.getBoundingClientRect().bottom<=innerHeight));
  assert(await page.locator("header nav").evaluate(el=>el.scrollWidth<=el.clientWidth));
  await fits();
  const dateParts=page.locator(".tier-date .tier-xl span");
  assert.equal(await dateParts.count(),2);
  assert(await dateParts.evaluateAll(parts=>parts.every(part=>{
    const range=document.createRange();
    range.selectNodeContents(part);
    return range.getClientRects().length===1;
  })));
  const van=page.locator(".plate-super").filter({hasText:"30-03"});
  for (const part of [".plate-prefix",".plate-main"]) {
    assert(await van.locator(part).evaluate(el=>{
      const range=document.createRange();
      range.selectNodeContents(el);
      return range.getClientRects().length===1;
    }));
  }
  await page.click(".staff-start .primary");
  await fits();
  if (page.viewportSize().width < 690) {
    const rows=page.locator(".staff-order li");
    const visible=await rows.evaluateAll(list=>list.filter(el=>el.getBoundingClientRect().bottom<=innerHeight).length);
    console.log("visible rows",visible,await rows.count());
    assert(visible>=6);
    assert.match(await rows.first().innerText(),/×1台.*号車.*設置場所/s);
    await page.selectOption("[name=jumpDispatch]","2");
    assert.match(await page.innerText("#roleBar"),/30-03/);
    assert.equal(await rows.count(),1);
    await page.selectOption("[name=jumpDispatch]","0");
    await act("phase:1");
    assert.match(await page.innerText(".staff-order .on"),/撤収・積み込みの逆順/);
  }
  await act("page:6");
  await fits();
  if(page.viewportSize().width<690) {
    const steps=page.locator(".staff-order li");
    assert.equal(await steps.count(),16);
    for(const row of await steps.allInnerTexts()) assert.match(row,/×1台.*設置場所.*kg.*注意なし/s);
    await act("page:9");
    const pin=page.locator("#venueSvg .vitem").first();
    await pin.scrollIntoViewIfNeeded();
    const original=await pin.getAttribute("transform");
    const box=await pin.boundingBox();
    const x=box.x+box.width/2, y=box.y+box.height/2;
    const finger=await page.context().newCDPSession(page);
    const send=(type,delta=0)=>finger.send("Input.dispatchTouchEvent",{
      type,touchPoints:type==="touchEnd"?[]:[{x:x+delta,y}]
    });
    for(const gesture of ["tap","hold","drag"]) {
      await send("touchStart");
      if(gesture==="hold") await page.waitForTimeout(700);
      if(gesture==="drag") await send("touchMove",55);
      await send("touchEnd");
      assert.equal(await pin.getAttribute("transform"),original);
    }
    await finger.detach();
    await act("fieldHelp");
    await page.waitForSelector("dialog .qg-fresh");
    await act("close");
  }
  await act("page:7");
  await act("selectDispatch:2");
  await page.waitForSelector(".plate-main:text-is('30-03')");
  for (const selector of [".plate-main", "strong"]) {
    const item = page.locator(".field-plate-box "+selector).first();
    assert(await item.evaluate(el => {
      const range = document.createRange();
      range.selectNodeContents(el);
      const card = el.closest(".field-plate-box").getBoundingClientRect();
      const rect = range.getBoundingClientRect();
      return range.getClientRects().length === 1 && rect.left >= card.left && rect.right <= card.right;
    }), await item.innerText());
  }
  await fits();
}
