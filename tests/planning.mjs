import { chromium } from "playwright-core";
import assert from "node:assert/strict";
const browser = await chromium.launch({channel:"chrome", args:["--enable-unsafe-swiftshader"]});
try {
  const p = await browser.newPage({viewport:{width:1280,height:900}});
  const errors = [];
  p.on("pageerror", e => errors.push(e.message));
  p.setDefaultTimeout(5500);
  await p.goto("http://127.0.0.1:8766/" + "?office=1");
  await p.click('[data-do="openDispatch:0"]');
  const click = key => p.locator('[data-do="'+key+'"]').first().click();
  await click("axes");
  assert.match(await p.innerText("dialog"),/左奥/);
  await click("close");
  await click("page:1");
  assert.equal(await p.locator(".planning svg").count(),3);
  assert.equal(await p.inputValue("[name=spacing]"),"0");
  await p.fill('[name=gap]',"30");
  assert.match(await p.innerText("#passWidth"),/1040/);
  await p.fill('[name=budget]',"4");
  assert.match(await p.innerText("#trialHint"),/使われません/);
  await p.fill('[name=budget]',"10");
  await p.fill('[name=spacing]',"900");
  assert.match(await p.innerText("#floorHint"),/面積不足/);
  await p.fill('[name=ratio]',"1");
  await p.click("#setSpacing");
  const mm = Number(await p.inputValue("[name=spacing]"));
  assert(mm > 0 && mm < 20);
  console.log(await p.innerText("#floorHint"));
  for (const width of [820,390,1280]) {
    await p.setViewportSize({width,height:900});
    assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  }
  await click("apply");
  await p.waitForSelector(".stage");
  await click("page:6");
  assert.match(await p.innerText(".sheet-gaps"),new RegExp("隙間 "+mm+" mm"));
  assert.equal(await p.locator(".axis-key").count(),1);
  assert((await p.pdf({format:"A4"})).length>10000);
  await click("page:1");
  assert.equal(await p.inputValue("[name=spacing]"),String(mm));
  assert.deepEqual(errors,[]);
  console.log("PASS axes, spacing, seed, calculation, PDF and responsive layout");
} finally { await browser.close(); }
