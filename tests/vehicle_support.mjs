import assert from "node:assert/strict";
import { once } from "node:events";
import { execFileSync } from "node:child_process";
import { readFile } from "node:fs/promises";
import { chromium } from "playwright-core";
import { makeLocalServer } from "../relay/local-dev.mjs";
import { randomId } from "../relay/src/service.mjs";

const secret = randomId();
const server = makeLocalServer(secret).listen(0, "127.0.0.1");
await once(server, "listening");
const origin = "http://127.0.0.1:" + server.address().port + "/";
let browser;

try {
  browser = await chromium.launch({
    channel: "chrome",
    args: ["--enable-unsafe-swiftshader"],
  });
  const errors = [];
  const attach = (p) => {
    p.setDefaultTimeout(8000);
    p.on("pageerror", (err) => errors.push(err.message));
    return p;
  };
  const act = (p, key) => p.locator(`[data-do="${key}"]`).first().click();

  // --- #1-#4, #8, #12: Van 6-step registration, obstacles (wheel arch + seat), multi-plate, legacy compat ---
  const ctx = await browser.newContext({
    viewport: { width: 1360, height: 920 },
    acceptDownloads: true,
  });
  const p = attach(await ctx.newPage());
  p.on("dialog", (d) => d.accept());
  await p.goto(origin + "?office=1");
  await act(p, "page:3");
  await p.waitForSelector(".limits-strip");
  const limText = await p.innerText(".limits-strip");
  assert.match(limText, /3 \/ 300 種類/);
  assert.match(limText, /1種類あたり最大 100 台/);
  assert.match(limText, /最大 10 台/);
  // Legacy trucks without vehicle_kind MUST remain "未設定" (#12)
  assert.match(await p.innerText("#sheet"), /未設定/);
  assert.doesNotMatch(await p.innerText("#sheet"), /ボックス A.*バン/);

  // Register a HiAce van using 6-step wizard (#1, #2, #3, #4)
  await act(p, "add");
  await p.waitForSelector(".vehicle-wizard");
  await act(p, "applyPreset:0");
  await p.waitForSelector("#presetWarn:has-text('必ず実測して修正')");
  assert.equal(await p.inputValue("[name=vehicle_kind]"), "バン");
  assert.equal(await p.inputValue("[name=rear_door]"), "跳ね上げ");
  assert.equal(await p.inputValue("[name=useL]"), "有");
  assert.equal(await p.inputValue("[name=useR]"), "有");
  assert.equal(await p.locator("#blocks .block-row").count(), 2);
  await p.selectOption("[name=rear_door]", "観音開き");
  await p.fill("[name=step_r]","135");
  await p.fill("[name=ceiling_note]","右壁に張り出し");
  const checkVan = text => {
    assert.match(text,/後部ドア：観音開き/);
    assert.match(text,/右スライドドアあり（前端から 350 mm、幅 950 mm、高さ 1180 mm、段差 135 mm/);
    assert.match(text,/右壁に張り出し/);
    assert.match(text,/2列目座席（座席）/);
    assert.match(text,/左タイヤハウス/);
    assert.doesNotMatch(text,/跳ね上げ|運搬用トラック車番|各トラック欄/);
  };
  // Add 2nd-row seat (unknown height -> safety side)
  await act(p, "addPresetBlock:2");
  assert.equal(await p.locator("#blocks .block-row").count(), 3);
  assert.equal(await p.locator("#blocks .block-row").nth(2).locator("[name=blockKind]").inputValue(), "座席");
  assert.equal(await p.locator("#blocks .block-row").nth(2).locator("[name=blockH]").inputValue(), "");
  // Rename to custom real-measured HiAce and add 2 plates of the SAME van type (#4)
  await p.fill("[name=name]", "ハイエース標準 実測済");
  await p.fill("[name=plates]", "品川 400 あ 11-11\n品川 400 あ 22-22");
  await act(p, "commit");
  await p.waitForSelector("#sheet:has-text('ハイエース標準 実測済')");
  const vanRow = await p.locator("#sheet tbody tr").filter({ hasText: "ハイエース標準 実測済" }).innerText();
  assert.match(vanRow, /バン/);
  assert.match(vanRow, /2 台/);
  assert.match(vanRow, /障害物 3 件/);
  assert.match(vanRow, /左スライド／右スライド/);

  // Save catalog v1
  await act(p, "catalogSave");
  await act(p, "approve");
  await p.waitForSelector("#catalogState:has-text('第1版・格納済み')");

  // --- #5, #6, #7, #10, #11: Same-type multi-van, pending plate, case-only rental, dispatch reorder, staff view ---
  await act(p, "festival");
  for (const [k, v] of Object.entries({
    name: "バン対応架空フェス",
    date: "2027-08-20",
    time: "09:00",
    venue: "南スタジオ",
    address: "架空区1-2-3",
    team: "音響バン班",
    leader: "指揮者バン",
  })) {
    await p.fill(`[name=${k}]`, v);
  }
  await p.click(".pick-list summary");
  // Pick a compact item that fits in a HiAce with wheel arches & rear seat
  const micIdx = await p.evaluate(() => {
    const rows = Array.from(document.querySelectorAll(".pick-list tbody tr"));
    const found = rows.findIndex((r) => /MIC|CAB|STAND|ケーブル|マイク|スタンド/.test(r.innerText));
    return found >= 0 ? found : rows.length - 1;
  });
  await p.check(`[name=unit${micIdx}]`);
  await p.fill(`[name=qty${micIdx}]`, "2");

  // Filter fleet by "バン" and pick BOTH plates of the same van type (#5)
  await p.click(".pick-fleet summary");
  await p.selectOption("[name=fleetKindFilter]", "バン");
  const visibleCars = p.locator(".pick-car:not([hidden]) input[type=checkbox]");
  assert.equal(await visibleCars.count(), 2);
  await visibleCars.nth(0).check();
  await visibleCars.nth(1).check();
  await act(p, "stageSelection");
  await p.waitForSelector(".setup-list li");

  // Go to Step 2 / Settings to add pending-plate van (#6) and case-only rental (#7) and reorder (#5)
  await act(p, "page:1");
  await act(p, "openPendingModal");
  await p.waitForSelector("dialog [name=pendVehicle]");
  const vanVal = await p.locator("dialog [name=pendVehicle] option").evaluateAll((opts) =>
    opts.find((o) => o.textContent.includes("ハイエース標準 実測済"))?.value,
  );
  await p.selectOption("dialog [name=pendVehicle]", vanVal);
  await p.fill("dialog [name=pendRole]", "楽器補助");
  await p.fill("dialog [name=pendAssignee]", "佐藤");
  await act(p, "commitPendingDispatch");
  await p.waitForSelector(".dispatch-btn:has-text('車番未定')");

  // Add case-only rental (WITHOUT adding to catalog!) (#7)
  await act(p, "openRentalModal");
  await p.waitForSelector("dialog [name=rentName]");
  await act(p, "rentalPreset:3"); // 軽バン preset
  await p.fill("dialog [name=rentName]", "レンタカー 軽バンA");
  await p.fill("dialog [name=rentPlate]", "練馬 480 わ 77-77");
  await p.fill("dialog [name=rentRole]", "小物運搬");
  // Leave rentAddCatalog UNCHECKED -> case-only!
  await act(p, "commitRentalDispatch");
  await p.waitForSelector(".dispatch-btn:has-text('77-77')");

  // Reorder rental (index 3 -> index 2) without changing plates (#5)
  await p.locator("[data-do='dispatchUp:3']").first().click();
  const btnOrder = await p.locator(".dispatch-buttons .dispatch-btn").allInnerTexts();
  assert.match(btnOrder[2], /77-77/);
  assert.match(btnOrder[3], /車番未定/);

  // Assign plate later to the pending dispatch (now index 3) (#6)
  await p.locator("[data-do='selectDispatch:3']").first().click();
  await p.fill("[name=dispatchPlate]", "品川 400 あ 33-33");
  await p.selectOption("[name=entry]", "左側");
  await act(p, "applyOnly");
  await p.waitForSelector(".dispatch-btn:has-text('33-33')");

  // Verify catalog was NOT polluted by case-only rental (#7)
  await act(p, "page:3");
  assert.doesNotMatch(await p.innerText("#sheet"), /レンタカー 軽バンA/);

  // Plan van 0 & check verification report 6 items (#11)
  await act(p, "page:8");
  await act(p, "page:1");
  await p.locator("[data-do='selectDispatch:0']").first().click();
  await p.fill("[name=dispatchRole]", "メインPA");
  await p.fill("[name=dispatchZoneNote]", "ステージ下手");
  await p.fill("[name=dispatchAssignee]", "検証担当");
  await p.selectOption("[name=entry]", "左側");
  await act(p, "apply");
  await p.waitForSelector(".stage");
  checkVan(await p.innerText("main"));
  assert.match(await p.innerText("main"), /搬入口：\s*左側スライドドア/);
  assert.match(await p.innerText("main"), /左タイヤハウス.*高320mm.*上載せ可/);
  assert.match(await p.innerText("main"), /2列目座席.*高不明→安全側判定/);
  await act(p, "page:4");
  const reportText = await p.innerText(".verify-matrix");
  checkVan(reportText);
  assert.match(reportText, /① 荷室に入るか/);
  assert.match(reportText, /② 開口を通るか.*左側スライドドア/);
  assert.match(reportText, /③ 障害物に当たらないか.*安全側/);
  assert.match(reportText, /④ 障害物の上に載せられるか.*左タイヤハウス/);
  assert.match(reportText, /⑤ 最大積載量を超えていないか/);
  assert.match(reportText, /⑥ 搬入経路が現実的か.*未評価/);

  // Full JSON backup round-trip preserves ALL van fields (#12)
  await act(p, "page:5");
  await p.click("#backupTools summary");
  const [expDl] = await Promise.all([p.waitForEvent("download"), act(p, "export")]);
  const exported = JSON.parse(await readFile(await expDl.path(), "utf8"));
  const exportedVan = exported.trucks.find((t) => t.name === "ハイエース標準 実測済");
  assert.equal(exportedVan.vehicle_kind, "バン");
  assert.equal(exportedVan.rear_door, "観音開き");
  assert.equal(exportedVan.step_r,135);
  assert.equal(exportedVan.floor_h, 620);
  assert.equal(exportedVan.obstacle_meta.length, 3);
  assert.equal(exported.dispatches[0].role, "メインPA");

  // Publish to staff and verify staff screen (#10): remove empty dispatches 2 & 3 first or assign 1 item to test clean 2-van publish
  // Actually set 1 item on dispatch 0 and 1 item on dispatch 1, remove empty dispatches 2 & 3 so publish succeeds!
  await act(p, "page:1");
  await p.locator("[data-do='selectDispatch:3']").first().click();
  await act(p, "removeDispatch");
  await act(p,"approve");
  await p.locator("[data-do='selectDispatch:2']").first().click();
  await act(p, "removeDispatch");
  assert.match(await p.innerText(".confirm-message"),/3号車.*77-77.*軽バンA.*小物運搬/s);
  await p.locator("dialog .tools [data-do=close]").click();
  await act(p,"page:10");
  await p.click(".pick-fleet summary");
  await fleetCount(3,p);
  await act(p,"truckSetup:2");
  await act(p,"removeDispatch");
  await act(p,"approve");
  await p.waitForSelector("output:has-text('残り2台')");
  await act(p,"page:10");
  await p.click(".pick-fleet summary");
  await fleetCount(2,p);
  await act(p,"page:1");
  await p.locator("[data-do='selectDispatch:0']").first().click();
  await p.fill(`[name=q${micIdx}]`, "1");
  await p.fill(`[name=dq_1_${micIdx}]`, "1");
  await act(p, "applyOnly");
  await act(p, "page:9");
  await act(p, "checkMap");
  await p.waitForSelector(".flow-load");
  await act(p, "venueAutoPlan:0");
  await p.waitForSelector(".stage");
  await act(p, "page:11");
  await act(p, "venueAutoPlan:1");
  await p.waitForSelector(".stage");
  await act(p, "page:5");
  await act(p, "relayReview");
  await act(p, "relayConfirm");
  await p.locator(".wizard-step [data-do=save]").click();
  await p.waitForSelector(".title .pill:text-is('保存2回目')");
  await p.click("#issueSetup summary");
  await p.fill("[name=publishKey]", secret);
  await p.fill(
    "[name=relayValidUntil]",
    new Date(Date.now() + 86400000 + 32400000).toISOString().slice(0, 19) + "+09:00",
  );
  await act(p, "relayPublish");
  await p.waitForSelector(".relay-issued");
  await act(p, "close");
  const staffLink = await p.locator(".relay-issued a").getAttribute("href");
  const staffCode = await p.locator("[name=fieldCode]").inputValue();

  const staff = attach(await browser.newPage({ viewport: { width: 390, height: 844 } }));
  await staff.goto(staffLink);
  await staff.fill("[name=sessionCode]", staffCode);
  await act(staff, "sessionOpen");
  await staff.waitForSelector(".cover-board");
  const coverText = await staff.innerText(".cover-board");
  checkVan(coverText);
  assert.match(coverText, /1号車.*メインPA/s);
  assert.match(coverText, /11-11/);
  assert.match(coverText, /ハイエース標準 実測済.*バン/s);
  assert.match(coverText, /左側スライドドアから搬入出/);
  assert.match(coverText, /障害物：3件/);
  await act(staff, "page:7");
  // Dispatch 1 (active) uses rear double door; switch to dispatch 0 to verify left sliding door!
  const fieldText2 = await staff.innerText(".field-header");
  checkVan(fieldText2);
  assert.match(fieldText2, /後方（観音開き）から搬入出/);
  assert.match(fieldText2, /左タイヤハウス/);
  assert.match(fieldText2, /2列目座席/);
  await staff.locator("[data-do='selectDispatch:0']").first().click();
  const fieldText1 = await staff.innerText(".field-header");
  assert.match(fieldText1, /左側スライドドアから搬入出/);
  assert.match(fieldText1, /メインPA/);
  assert(
    await staff.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1),
    "staff mobile overflow",
  );
  async function assignmentSnapshot() {
    if(!await p.locator("#backupTools").evaluate(el=>el.open)) await p.click("#backupTools summary");
    const [dl]=await Promise.all([p.waitForEvent("download"),act(p,"export")]);
    const data=JSON.parse(await readFile(await dl.path(),"utf8"));
    return data.dispatches.map(({id,vehicle,plate,role,zone_note,assignee,q})=>({id,vehicle,plate,role,zone_note,assignee,q}));
  }
  const beforeImport=await assignmentSnapshot();
  // A new model imported into an issued case stays a draft until reissued.
  await act(p,"page:3");
  await act(p,"catalogRevise");
  await act(p,"add");
  await act(p,"applyPreset:0");
  await p.fill("[name=name]","追加の検証バン");
  await p.fill("[name=plates]","架空 55-88");
  await act(p,"commit");
  await act(p,"catalogSave");
  await act(p,"approve");
  await p.waitForSelector("#catalogState:has-text('第2版')");
  await act(p,"page:8");
  await act(p,"page:10");
  await act(p,"catalogImport");
  await p.waitForSelector("dialog .confirm-message");
  assert.match(await p.innerText(".confirm-message"),/第1版 → 第2版.*車両：追加 1/s);
  await p.locator("dialog .tools [data-do=close]").click();
  assert.match(await p.innerText(".pick-source"),/第1版/);
  await act(p,"catalogImport");
  await act(p,"approve");
  await p.waitForSelector("output:has-text('第2版に取り込みました')");
  assert.match(await p.innerText("output"),/機材.*車両.*登録車番.*未発行/s);
  assert.match(await p.innerText(".pick-source"),/第2版/);
  await p.click(".pick-fleet summary");
  await fleetCount(2,p);
  assert.match(await p.innerText(".pick-cars"),/追加の検証バン/);
  assert.match(await p.innerText(".dispatch-order-box"),/11-11.*メインPA/s);
  await act(p,"page:5");
  await p.waitForSelector(".edition-draft-note");
  await act(staff,"relayPollNow");
  await staff.waitForSelector("#freshResult:has-text('第1版')");
  assert.deepEqual(await assignmentSnapshot(),beforeImport);
  await act(p,"relayReview");
  await act(p,"relayConfirm");
  await p.locator(".wizard-step [data-do=save]").click();
  await p.waitForSelector(".title .pill:text-is('保存3回目')");
  await act(p,"relayUpdate");
  await p.waitForSelector("dialog:has-text('第2版')");
  await act(staff,"relayPollNow");
  await staff.waitForSelector("dialog[open] .edition-banner:has-text('第2版')");
  await staff.close();

  // --- #11: Explicit failure reasons for door too small, obstacle hit, overload via slo ---
  const baseSample = JSON.parse(await readFile("docs/sample.json", "utf8"));
  // Reproduce the two original dispatches plus eight registered vans.
  const demo = attach(await browser.newPage());
  demo.on("dialog",d=>d.dismiss());
  await demo.goto(origin+"?office=1");
  await act(demo,"page:5");
  await demo.click("#backupTools summary");
  const [file] = await Promise.all([demo.waitForEvent("filechooser"),act(demo,"restore")]);
  const plates=Array.from({length:9},(_,i)=>"架空 40-0"+(i+1));
  const sample={...baseSample,trucks:[...baseSample.trucks,{...exportedVan,plates,plate:plates[0],fleet_count:9}]};
  await file.setFiles({name:"demo-vans.json",mimeType:"application/json",buffer:Buffer.from(JSON.stringify(sample))});
  await demo.waitForSelector(".cover-board");
  await act(demo,"page:10");
  await demo.click(".pick-fleet summary");
  await fleetCount(2,demo);
  await demo.locator(".pick-car input:checked").first().click();
  await demo.click("dialog [data-do=close]");
  await fleetCount(2,demo); // dismiss the loaded-vehicle removal confirmation
  const vans=demo.locator(".pick-car").filter({hasText:"架空 40-"});
  for(let i=0;i<8;i++)await vans.nth(i).locator("input").check();
  await fleetCount(10,demo);
  assert(await vans.nth(8).locator("input").isDisabled());
  await vans.nth(3).locator("input").uncheck();
  await fleetCount(9,demo);
  await act(demo,"openPendingModal");
  await act(demo,"commitPendingDispatch");
  await fleetCount(10,demo);
  const rows=await demo.innerText(".dispatch-order-box");
  for(const i of [0,1,2,4,5,6,7])assert(rows.includes(plates[i]));
  await demo.close();
  const smallDoorTruck = { ...baseSample.trucks[0], high: 500 }; // SP is 1040mm high -> DOOR fail
  const doorOut = JSON.parse(
    execFileSync("./target/release/slo", [], {
      input: JSON.stringify({
        truck: smallDoorTruck,
        units: [baseSample.units[0]],
        extra: 0,
        gap: 30,
        spacing: 0,
        entry: "後方",
        edges: [[], []],
        seed: 1,
        trial: 0,
        plan: { boxes: [{ i: 0, x: 0, y: 0, z: 0, r: 0 }], order: [[0], [0]] },
      }),
      encoding: "utf8",
    }),
  );
  assert(doorOut.issues.some((x) => x[0] === "DOOR"), "expected DOOR issue");
  const obsTruck = { ...baseSample.trucks[0], blocks: [[0, 0, 1000, 1000]] };
  const obsOut = JSON.parse(
    execFileSync("./target/release/slo", [], {
      input: JSON.stringify({
        truck: obsTruck,
        units: [{ ...baseSample.units[0], q: 1 }],
        extra: 0,
        gap: 30,
        spacing: 0,
        entry: "後方",
        edges: [[], []],
        seed: 1,
        trial: 0,
        plan: { boxes: [{ i: 0, x: 0, y: 0, z: 0, r: 0 }], order: [[0], [0]] },
      }),
      encoding: "utf8",
    }),
  );
  assert(obsOut.issues.some((x) => x[0] === "COLUMN"), "expected COLUMN issue");
  const massOut = JSON.parse(
    execFileSync("./target/release/slo", [], {
      input: JSON.stringify({
        truck: { ...baseSample.trucks[0], max: 50000 },
        units: [{ ...baseSample.units[0], q: 1 }],
        extra: 0,
        gap: 30,
        spacing: 0,
        entry: "後方",
        edges: [[], []],
        seed: 1,
        trial: 0,
        plan: { boxes: [{ i: 0, x: 0, y: 0, z: 0, r: 0 }], order: [[0], [0]] },
      }),
      encoding: "utf8",
    }),
  );
  assert(massOut.issues.some((x) => x[0] === "MASS"), "expected MASS issue");

  // --- #9: Large Scale Verification (30 vehicle types, 100 registered plates, 10-vehicle case & 11th blocked!) ---
  const scaleCtx = await browser.newContext({ viewport: { width: 1360, height: 900 } });
  const sp = attach(await scaleCtx.newPage());
  sp.on("dialog", (d) => d.accept());
  const kinds = ["バン", "ワゴン", "軽バン", "ボックス車", "ウイング車", "平ボディ"];
  const bigTrucks = Array.from({ length: 30 }, (_, ti) => {
    const cnt = ti < 10 ? 4 : 3; // 10*4 + 20*3 = 100 registered plates!
    const plates = Array.from(
      { length: cnt },
      (_, pi) => `品川 400 あ ${String(ti + 1).padStart(2, "0")}-${String(pi + 1).padStart(2, "0")}`,
    );
    return {
      ...baseSample.trucks[0],
      id: `T${String(ti + 1).padStart(2, "0")}`,
      name: `大量テスト車両${ti + 1}`,
      vehicle_kind: kinds[ti % kinds.length],
      rear_door: ti % 2 === 0 ? "跳ね上げ" : "観音開き",
      fleet_count: cnt,
      plate: plates[0],
      plates,
    };
  });
  const bigCatalog = {
    schema: "loadform-catalog-v1",
    edition: 1,
    updated_at: "2026-12-22T16:00:00+09:00",
    device_name: "大量試験PC",
    trucks: bigTrucks,
    units: baseSample.units.map((u) => ({ ...u, q: 0, stock: Math.max(u.stock, 30) })),
  };
  await sp.goto(origin + "?office=1");
  await act(sp, "page:3");
  await act(sp, "catalogTransferIn");
  const [scChooser] = await Promise.all([
    sp.waitForEvent("filechooser"),
    act(sp, "catalogPickFile"),
  ]);
  await scChooser.setFiles({
    name: "big-catalog-30-100.json",
    mimeType: "application/json",
    buffer: Buffer.from(JSON.stringify(bigCatalog)),
  });
  await sp.waitForSelector("dialog .transfer-compare");
  await act(sp, "catalogAcceptIncoming");
  await sp.waitForSelector(".limits-strip:has-text('30 / 300 種類')");
  assert.match(await sp.innerText(".limits-strip"), /登録車番 100 台/);
  // Search 1 specific plate out of 100 instantaneously
  await sp.fill("#filter", "29-03");
  assert.equal(await sp.locator("#sheet tbody tr").count(), 1);
  assert.match(await sp.innerText("#sheet"), /大量テスト車両29/);

  // Create case and select 10 vehicles -> 11th MUST be disabled at input time with reason!
  await act(sp, "festival");
  for (const [k, v] of Object.entries({
    name: "10台大量テスト案件",
    date: "2027-09-01",
    time: "08:00",
    venue: "大ホール",
    address: "架空市9-9",
    team: "大規模班",
    leader: "指揮者10",
  })) {
    await sp.fill(`[name=${k}]`, v);
  }
  await sp.click(".pick-list summary");
  await sp.check("[name=unit0]");
  await sp.fill("[name=qty0]", "10");
  await sp.click(".pick-fleet summary");
  assert.equal(await sp.locator(".pick-car").count(), 100);
  // Filter among 100 cars works cleanly
  await sp.fill("[name=fleetFilter]", "30-03");
  assert.equal(await sp.locator(".pick-car:not([hidden])").count(), 1);
  await sp.fill("[name=fleetFilter]", "");
  // Select 10 vehicles -> verify 11th is disabled and limit message shown
  for (let k = 0; k < 10; k++) {
    await sp.check(`[name=car${k}]`);
  }
  assert.match(await sp.innerText("#pickTruckCount"), /10 \/ 10 台/);
  assert.match(await sp.innerText("#fleetLimitNote"), /上限（10台）に達しました/);
  assert(await sp.isDisabled("[name=car10]"), "11th vehicle must be disabled at input time");
  async function fleetCount(n, page=sp) {
    assert.equal(await page.locator(".dispatch-order-row").count(),n);
    assert.equal(await page.locator(".pick-car input:checked").count(),n);
    assert.equal(await page.locator(".pick-car .pass").count(),n);
    assert.equal(await page.innerText("#pickTruckCount"),n+" / 10 台");
  }
  await fleetCount(10);
  await sp.uncheck("[name=car9]");
  await fleetCount(9);
  const before=await sp.locator(".dispatch-order-row").allInnerTexts();
  await act(sp,"openPendingModal");
  await act(sp,"commitPendingDispatch");
  await fleetCount(10);
  for(const [i,row] of before.entries()) {
    assert.equal((await sp.locator(".dispatch-order-row").nth(i).innerText()).split("↑")[0],row.split("↑")[0]);
  }
  assert.match(await sp.locator(".dispatch-order-row").last().innerText(),/車番未定/);
  await act(sp,"dispatchUp:9");
  await fleetCount(10);
  await sp.locator(".pick-car").filter({hasText:"車番未定"}).locator("input").click();
  await fleetCount(9);
  await act(sp,"openRentalModal");
  await act(sp,"rentalPreset:3");
  await sp.fill("[name=rentName]","一時車両テスト");
  await sp.fill("[name=rentPlate]","架空 99-99");
  await act(sp,"commitRentalDispatch");
  await fleetCount(10);
  assert.match(await sp.locator(".dispatch-order-row").last().innerText(),/99-99/);
  assert.equal(await sp.inputValue("[name=qty0]"),"10");
  await act(sp, "stageSelection");
  await sp.waitForSelector(".setup-list li");
  await act(sp, "page:8");
  // Cover has 10 truck cards with 10 distinct colors!
  assert.equal(await sp.locator(".tier-truck").count(), 10);
  const truckColors = await sp.locator(".tier-truck").evaluateAll((els) =>
    els.map((e) => e.style.getPropertyValue("--truck")),
  );
  assert.equal(new Set(truckColors).size, 10, `expected 10 unique colors, got ${truckColors}`);
  // Quick-jump selector appears for 6+ vehicles
  await act(sp, "page:1");
  assert.equal(await sp.locator("[name=jumpDispatch]").count(), 1);
  await act(sp,"save");
  await sp.waitForSelector(".pill:text-is('保存2回目')");
  await sp.reload();
  await act(sp,"page:5");
  await act(sp,"open:0");
  await act(sp,"page:8");
  assert.equal(await sp.locator(".tier-truck").count(),10);
  assert.match(await sp.innerText(".cover-board"),/99-99/);
  await act(sp,"page:11");
  assert.equal(await sp.locator(".flow-load").count(),10);
  await act(sp,"page:10");
  await sp.click(".pick-fleet summary");
  await fleetCount(10);
  await act(sp,"truckSetup:4");
  await act(sp,"removeDispatch");
  await act(sp,"approve");
  await act(sp,"page:10");
  await sp.click(".pick-fleet summary");
  await fleetCount(9);
  await sp.check("[name=car10]");
  await fleetCount(10);
  await act(sp,"page:8");
  await act(sp,"page:3");
  await act(sp,"catalogRevise");
  await act(sp,"add");
  await act(sp,"applyPreset:0");
  await sp.fill("[name=name]","保存確認バン");
  await sp.fill("[name=plates]","架空 88-88");
  await act(sp,"commit");
  await act(sp,"catalogSave");
  await act(sp,"approve");
  await sp.waitForSelector("#catalogState:has-text('第2版')");
  await act(sp,"catalogImport");
  await act(sp,"approve");
  await sp.waitForSelector("output:has-text('第2版に取り込みました')");
  await act(sp,"page:8");
  await act(sp,"save");
  await sp.waitForSelector(".pill:text-is('保存3回目')");
  await sp.reload();
  await act(sp,"page:5");
  await act(sp,"open:1");
  await act(sp,"page:10");
  await sp.click(".pick-fleet summary");
  await fleetCount(10);
  assert.match(await sp.innerText(".pick-source"),/第2版/);
  assert.match(await sp.innerText(".pick-cars"),/保存確認バン/);
  assert.doesNotMatch(await sp.innerText(".dispatch-order-box"),/02-01/);
  assert.match(await sp.innerText(".dispatch-order-box"),/99-99/);
  await scaleCtx.close();

  // --- #8: manual.html vehicle guide & limits verification ---
  const man = attach(await browser.newPage({ viewport: { width: 1360, height: 900 } }));
  await man.goto(origin + "manual.html#vehicle-guide");
  const manText = await man.innerText("#vehicle-guide");
  assert.match(manText, /バン・軽バン・レンタカー/);
  assert.match(manText, /車両の型.*実車の車番.*案件で使う号車/s);
  assert.match(manText, /必ず実測/);
  assert.match(manText, /最大 300 種類/);
  assert.match(manText, /最大 100 台/);
  assert.match(manText, /最大 10 台/);
  assert.match(manText, /車番未定/);
  assert.match(manText, /レンタカー/);
  await man.setViewportSize({ width: 390, height: 844 });
  assert(
    await man.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1),
    "manual.html vehicle guide mobile overflow",
  );
  await man.close();
  await ctx.close();

  assert.deepEqual(errors, []);
  console.log("PASS vehicle support (#1-#12: HiAce van 6-step, obstacles, multi-plate, reorder, pending, rental, 30-types/100-plates/10-vehicles scale, staff display, compatibility)");
} finally {
  await browser?.close();
  server.close();
}
