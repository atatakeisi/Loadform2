import assert from "node:assert/strict";
import fs from "node:fs";
import { chromium } from "playwright-core";
import { execFileSync } from "node:child_process";

const sample = JSON.parse(fs.readFileSync("docs/sample.json"));
function run(data) {
  const truck=data.trucks.find(t=>t.id===data.vehicle);
  return JSON.parse(execFileSync("./target/release/slo",{input:JSON.stringify({...data,truck})}));
}
const ref = run(sample);
const browser = await chromium.launch({channel:"chrome",args:["--enable-unsafe-swiftshader"]});
try {
  const p = await browser.newPage({viewport:{width:1400,height:940}});
  p.setDefaultTimeout(5000);
  p.on("dialog", d => d.accept());
  const errors = [];
  p.on("pageerror", e => errors.push(e.message));
  const click = a => p.locator('[data-do="' + a + '"]').first().click();
  const clickBackup = () => p.click("#backupTools summary");
  const input = key => p.locator('[name="' + key + '"]');
  const canvas = p.locator("#scene canvas");
  await p.goto("http://127.0.0.1:8766/" + "?office=1");
  await p.click('[data-do="openDispatch:0"]');
  // The floating controls overlay the canvas. Keep the pointer off them for both captures.
  const capture = async () => {
    await p.mouse.move(0, 0);
    return canvas.screenshot();
  };
  const baseline = await capture();
  const overweight = structuredClone(sample);
  overweight.trucks.find(t => t.id === overweight.vehicle).max = 1200000;
  await click("page:5");
  await clickBackup();
  const [importer] = await Promise.all([p.waitForEvent("filechooser"),click("restore")]);
  await importer.setFiles({name:"heavy.json",mimeType:"application/json",buffer:Buffer.from(JSON.stringify(overweight))});
  await click("openDispatch:0");
  assert.match(await p.innerText(".metrics .bad"), /重量超過 \+128 kg/);
  await click("run");
  await canvas.waitFor();
  assert.match(await p.innerText(".metrics .notice"), /未積載/);
  assert.match(await p.innerText(".metrics .bad"), /全数で重量超過 \+128 kg/);
  console.log("PASS actual and projected overload, missing items");
  const catalogType = sample.trucks[0].type;
  for (const [type, side] of [["ウイングバン", [[0, 5000, 2200]]], ["平ボディ", []]]) {
    const data = structuredClone(sample);
    const t = data.trucks.find(t => t.id === data.vehicle);
    Object.assign(t, {type, side});
    assert.deepEqual(run(data).plan, ref.plan);
    if (await p.locator(".catalog-nav").count()) await click("page:8");
    await click("page:5");
    await clickBackup();
    const [fc] = await Promise.all([p.waitForEvent("filechooser"),click("restore")]);
    await fc.setFiles({name:"vehicle.json",mimeType:"application/json",buffer:Buffer.from(JSON.stringify(data))});
    await click("openDispatch:0");
    await canvas.waitFor();
    const shot = await capture();
    assert(shot.equals(baseline), "Vehicle rendering changed: review rear-only assumptions");
    await click("page:3");
    await click("edit:0");
    assert.equal(await input("type").inputValue(),catalogType);
    assert.equal(await input("max").inputValue(),"3000");
    assert.equal(await input("useL").inputValue(),"無");
    await click("close");
    console.log("PASS",type,"same rear-only plan and 3D pixels");
  }
  await click("page:2");
  await click("edit:5");
  assert.equal(await input("g").inputValue(),"32");
  await input("g").fill("32.1256");
  await click("commit");
  assert.match(await p.innerText("dialog .error"),/小数第3位/);
  await input("g").fill("32.125");
  await click("commit");
  await click("edit:5");
  assert.equal(await input("g").inputValue(),"32.125");
  await click("close");
  await click("catalogSave");
  await click("approve");
  await p.waitForSelector("output:has-text('保有マスターを保存')");
  await click("catalogImport");
  await click("approve");
  await p.waitForSelector("output:has-text('取り込みました')");
  await click("page:8");
  await click("page:1");
  assert.equal(await input("extra").inputValue(),"50");
  await click("apply");
  await canvas.waitFor();
  await click("page:4");
  assert.match(await p.innerText("main"),/1,328\.25 \/ 3,000 kg/);
  console.log("PASS kg edit, precision, reopening and calculated mass");
  await click("page:1");
  await input("entry").selectOption("左側");
  await click("apply");
  assert.match(await p.innerText("output"),/開口を先に/);
  await input("vehicle").selectOption("V03");
  for (const direction of ["左側", "右側"]) {
    await input("entry").selectOption(direction);
    await click("apply");
    await canvas.waitFor();
    assert.match(await p.innerText(".metrics"), /16 \/ 16/);
    assert(!(await canvas.screenshot()).equals(baseline));
    await click("compact");
    await p.waitForSelector(".float .pass");
    await click("phase:1");
    await click("next");
    await click("play");
    await p.waitForTimeout(1550);
    assert.match(await p.innerText("main"),/取出し済/);
    await click("all");
    await click("view:1");
    assert.match(await p.innerText(".stage"), new RegExp(direction+"開口"));
    await click("view:2");
    assert(await p.locator('#scene rect[stroke="#00866a"]').count());
    await click("view:0");
    await click("page:4");
    assert((await p.innerText("main")).includes(direction+"直線経路"));
    await click("page:1");
    console.log("PASS",direction,"pack, compact, 3D playback, SVG, audit");
  }
  await input("entry").selectOption("後方");
  await click("apply");
  await canvas.waitFor();
  await click("page:3");
  await click("catalogRevise");
  await click("edit:0");
  await input("useL").selectOption("有");
  await input("L1").fill("6000");
  await input("L2").fill("2200");
  await click("addBlock");
  await input("block2").fill("80");
  await input("block3").fill("120");
  await click("commit");
  await click("edit:0");
  assert.equal(await input("block2").inputValue(),"80");
  assert.equal(await input("L1").inputValue(),"6000");
  assert.deepEqual(errors,[]);
  console.log("PASS opening and pillar editor");
  for (const [key, label] of [["left","左側"], ["right","右側"]]) {
    await p.goto("http://127.0.0.1:8766/?wing="+key);
    await canvas.waitFor();
    assert((await p.innerText("main")).includes(label+"搬入出"));
    assert.match(await p.innerText(".metrics"), /16 \/ 16/);
    assert(await p.locator(".float .pass").count());
    console.log("PASS preview", key);
  }
} finally {
  await browser.close();
}
