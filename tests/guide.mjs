import { chromium } from "playwright-core";
const browser = await chromium.launch({channel:"chrome",args:["--enable-unsafe-swiftshader"]});
try {
  const page=await browser.newPage({viewport:{width:1400,height:940}});
  await page.goto("http://127.0.0.1:8766/" + "?office=1");
  await page.waitForSelector("#tags span");
  const shot=(name,selector)=>page.locator(selector).screenshot({path:"docs/guide-"+name+".png"});
  await shot("plan",".layout");
  await shot("buttons",".placement-pair");
  await shot("play",".flow-controls");
  await page.click('[data-do="flow"]');
  await page.click('[data-do="flow"]');
  await shot("progress",".flow-info");
  await page.click('[data-do="page:6"]');
  await shot("sheet",".sheet .head");
} finally {await browser.close()}
