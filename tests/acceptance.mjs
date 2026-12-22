import assert from "node:assert/strict";
import { once } from "node:events";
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
    p.setDefaultTimeout(7500);
    p.on("pageerror", (err) => errors.push(err.message));
    return p;
  };
  const act = (p, key) => p.locator(`[data-do="${key}"]`).first().click();

  // --- Fix 4 + #1, #2, #11: Entry 4 role-colored cards, distinct office 2-directions, mobile check ---
  const entry = attach(await browser.newPage({ viewport: { width: 1360, height: 900 } }));
  await entry.goto(origin);
  await entry.waitForSelector(".role-cards");
  const cards = entry.locator(".role-cards > button");
  assert.equal(await cards.count(), 4);
  const entryText = await entry.innerText("#handover");
  assert.match(entryText, /スタッフとして参加する/);
  assert.match(entryText, /現場指揮者として引き継ぐ/);
  assert.match(entryText, /事務所として受け取る/);
  assert.match(entryText, /事務所で計画を作る/);
  assert.match(entryText, /現場から事務所へ戻す/);
  assert.match(entryText, /新しく計画・編集する/);
  assert.doesNotMatch(entryText, /QR|PUBLISH_KEY|IndexedDB|完全 JSON|JSON/);
  // Unconfirmed catalog on fresh browser matches master screen wording (Fix 3)
  assert.match(await entry.innerText(".entry-catalog-origin"), /元表はまだ確定保存されていません/);
  // Equal-sized cards check & all 4 cards have distinct role/direction border colors (Fix 4)
  const cardMeta = await cards.evaluateAll((els) =>
    els.map((e) => ({
      w: e.getBoundingClientRect().width,
      h: e.getBoundingClientRect().height,
      kind: e.dataset.kind,
      border: getComputedStyle(e).borderTopColor,
      bg: getComputedStyle(e).backgroundColor,
    })),
  );
  const widths = cardMeta.map((c) => c.w);
  assert(Math.max(...widths) - Math.min(...widths) <= 8, `entry card widths diverged: ${widths}`);
  const officeRet = cardMeta.find((c) => c.kind === "office-return");
  const officePlan = cardMeta.find((c) => c.kind === "office");
  assert(officeRet && officePlan, "expected office-return and office kinds");
  assert.notEqual(officeRet.border, officePlan.border, "office 2 directions must differ in color");
  assert.notEqual(officeRet.bg, officePlan.bg, "office 2 directions must differ in tone");
  // Mobile entry check (390px: no overflow, buttons >= 44px)
  await entry.setViewportSize({ width: 390, height: 844 });
  assert(
    await entry.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1),
    "entry horizontal overflow at 390px",
  );
  const mobileHeights = await cards.evaluateAll((els) => els.map((e) => e.getBoundingClientRect().height));
  assert(mobileHeights.every((h) => h >= 44), `mobile entry card too short: ${mobileHeights}`);
  await entry.setViewportSize({ width: 1360, height: 900 });

  // Click field handover -> purple role color, single blue primary
  await entry.getByText(/現場指揮者.*引き継ぐ/).click();
  await entry.waitForSelector("#handover h2");
  assert.equal(await entry.evaluate(() => document.body.dataset.role), "field");
  assert.equal(
    await entry.locator("#handover h2").evaluate((el) => getComputedStyle(el).backgroundColor),
    "rgb(89, 52, 131)",
  );
  assert.equal(await entry.locator("#handover .primary:visible").count(), 1);
  assert.match(await entry.locator("#handover .primary:visible").innerText(), /案件を確認する/);
  await entry.click("#handover .primary");
  await entry.waitForSelector("#handover input[aria-invalid=true]");
  // Back -> click office return -> slate-blue role color
  await entry.getByRole("button", { name: "入口へ戻る" }).click();
  await entry.waitForSelector(".role-cards");
  await entry.getByRole("button", { name: /事務所として受け取る/ }).click();
  await entry.waitForSelector("#handover h2");
  assert.equal(await entry.evaluate(() => document.body.dataset.role), "office-return");
  assert.equal(
    await entry.locator("#handover h2").evaluate((el) => getComputedStyle(el).backgroundColor),
    "rgb(39, 74, 125)",
  );
  await entry.close();

  // --- Fix 2, 3, 4, 5 + #12: PC & iPad Catalog Master, Role Colors, Pre-File Explain, Conflict STOP, Sample Isolation ---
  const pcCtx = await browser.newContext({
    viewport: { width: 1360, height: 900 },
    acceptDownloads: true,
  });
  const pc = attach(await pcCtx.newPage());
  await pc.goto(origin);
  await pc.getByRole("button", { name: /事務所で計画を作る/ }).click();
  await pc.waitForSelector(".flow-nav");
  // Fix 4: Office plan internal roleBar is deep navy (#13233e), NOT teal
  assert.equal(
    await pc.locator("#roleBar").evaluate((el) => getComputedStyle(el).backgroundColor),
    "rgb(19, 35, 62)",
  );
  assert.match(await pc.innerText("#roleBar"), /事務所マスター（計画作成）/);

  await act(pc, "page:2");
  await pc.waitForSelector(".catalog-origin-bar");
  // Fix 4: Catalog internal roleBar is deep forest green (#14532d), NOT teal
  assert.equal(
    await pc.locator("#roleBar").evaluate((el) => getComputedStyle(el).backgroundColor),
    "rgb(20, 83, 45)",
  );
  assert.match(await pc.innerText("#roleBar"), /元表管理/);
  // Fix 3: Unconfirmed catalog matches entry wording
  const pcCatUnconfirmed = await pc.innerText(".inventory-intro");
  assert.match(pcCatUnconfirmed, /元表はまだ確定保存されていません/);
  assert.match(pcCatUnconfirmed, /発行キーファイル/);
  assert.doesNotMatch(pcCatUnconfirmed, /PUBLISH_KEY|IndexedDB|完全 JSON|JSON/);

  // Rename PC device
  await act(pc, "catalogRenameDevice");
  await pc.fill("[name=deviceNameInput]", "事務所PC");
  await act(pc, "catalogSaveDeviceName");
  await pc.waitForSelector(".catalog-origin-bar:has-text('事務所PC')");

  // Edit stock on PC and save edition 1
  const unit0Id = await pc.locator("[data-stock='0']").evaluate((el) =>
    el.closest("tr").querySelector("td").innerText.split("\n")[0].trim(),
  );
  const unit1Id = await pc.locator("[data-stock='1']").evaluate((el) =>
    el.closest("tr").querySelector("td").innerText.split("\n")[0].trim(),
  );
  await pc.locator("[data-stock='0']").fill("25");
  await act(pc, "catalogSave");
  await pc.waitForSelector("dialog:has-text('事務所PC')");
  await act(pc, "approve");
  await pc.waitForSelector("#catalogState:has-text('第1版・格納済み')");
  assert.match(await pc.innerText(".catalog-origin-bar"), /この端末が元表の大元です/);
  assert.match(await pc.innerText(".catalog-counts"), /更新端末.*事務所PC/);
  const pcStockTotal = await pc.innerText("#stockTotal");

  // Fix 3: Simulate pre-0.5.3 / cleared localStorage meta hint -> entry MUST still read IndexedDB directly!
  await pc.evaluate(() => localStorage.removeItem("lf2:catalog_meta"));
  await pc.goto(origin);
  await pc.waitForSelector(".entry-catalog-origin:has-text('この端末が元表の大元です')");
  const originInfo = await pc.innerText(".entry-catalog-origin");
  assert.match(originInfo, /この端末が元表の大元です（端末名：事務所PC｜第1版）/);
  assert.match(originInfo, new RegExp(`総保有数 ${pcStockTotal} 点`));
  assert.match(originInfo, /引き継ぎコードでは元表は移りません/);

  // Save a real fictional case in PC browser first, then verify Fix 2 (sample save isolation!)
  await pc.getByRole("button", { name: /事務所で計画を作る/ }).click();
  await pc.waitForSelector(".flow-nav");
  await act(pc, "page:10");
  await pc.waitForSelector("[name=name]");
  for (const [k, v] of Object.entries({
    name: "通常架空案件A",
    date: "2027-09-10",
    time: "10:00",
    venue: "北ホール",
    address: "架空市2-2",
    team: "通常チーム",
    leader: "指揮者A",
  })) {
    await pc.fill(`[name=${k}]`, v);
  }
  await pc.click(".pick-list summary");
  await pc.check("[name=unit0]");
  await pc.fill("[name=qty0]", "3");
  await pc.click(".pick-fleet summary");
  await pc.check("[name=car0]");
  await act(pc, "stageSelection");
  await pc.waitForSelector(".setup-list li");
  await act(pc, "checkMap");
  await pc.waitForSelector(".flow-load");
  await act(pc, "venueAutoPlan:0");
  await pc.waitForSelector(".stage");
  await act(pc, "save");
  await pc.waitForSelector(".title .pill:text-is('保存2回目')");

  // Fix 2: Open isolated sample mode (?sample=1), edit & save both case and catalog -> regular data untouched!
  const sampleTab = attach(await pcCtx.newPage());
  await sampleTab.goto(origin + "?sample=1");
  await sampleTab.waitForSelector("#roleBar:has-text('見本')");
  await act(sampleTab, "save");
  await sampleTab.waitForSelector(".title .pill:text-is('保存2回目')");
  // Sample indicator MUST remain visible after saving!
  assert.match(await sampleTab.innerText("#roleBar"), /見本/);
  assert.match(await sampleTab.innerText(".case-bar"), /見本・架空のデモ/);
  await act(sampleTab, "page:5");
  await sampleTab.waitForSelector(".sample-banner");
  assert.match(await sampleTab.innerText("#hist"), /見本/);
  // Default OFF: switch OFF, no master "現場チェック" tab, no Cover "現場チェックを見る" button
  const sampleChecks = sampleTab.locator("#staffDraft [data-do=staffChecks]");
  assert.equal(await sampleChecks.getAttribute("aria-checked"), "false");
  assert.equal(await sampleTab.locator(".workflow-links [data-do='page:7']").count(), 0);
  for (const [width,height] of [[768,1024],[1024,768],[1440,900]]) {
    await sampleTab.setViewportSize({width,height});
    const draftOff = await sampleTab.innerText("#staffDraft");
    assert.match(draftOff, /QRで渡す.*指示書専用.*発行後.*LINEやメール.*チェック記録を使わない/s);
    assert.match(draftOff, /現在の設定：チェック記録は無効です。見るだけが標準です/);
    assert.match(draftOff, /反映時期：次の発行から/);
    assert.match(draftOff, /消えません/);
    assert(await sampleTab.locator("#staffDraft").evaluate(el=>el.scrollWidth<=el.clientWidth && el.getBoundingClientRect().right<=innerWidth));
    assert.equal(await sampleTab.locator(".staff-qr").count(),0);
  }
  await act(sampleTab, "page:8");
  assert.equal(await sampleTab.locator("main [data-do='page:7']").count(), 0);
  assert.equal(await sampleTab.locator(".workflow-links [data-do='page:7']").count(), 0);
  // Enable check recording in sample -> tab & cover button appear immediately + responsive check
  await act(sampleTab, "page:5");
  await sampleChecks.click();
  assert.equal(await sampleChecks.getAttribute("aria-checked"), "true");
  assert.equal(await sampleTab.locator(".workflow-links [data-do='page:7']").count(), 1);
  assert.equal((await sampleTab.locator(".workflow-links [data-do='page:7']").innerText()).trim(), "現場チェック");
  for (const [width, height] of [[768, 1024], [1024, 768], [1440, 900]]) {
    await sampleTab.setViewportSize({ width, height });
    const draftOn = await sampleTab.innerText("#staffDraft");
    assert.match(draftOn, /現在の設定：チェック記録は有効です/);
    assert.match(draftOn, /反映時期：配布版への反映は次の発行からです/);
    assert(await sampleTab.locator("#staffDraft").evaluate(el => el.scrollWidth <= el.clientWidth && el.getBoundingClientRect().right <= innerWidth));
  }
  await act(sampleTab, "page:8");
  assert.equal(await sampleTab.locator(".cover-actions-bar [data-do='page:7']").count(), 1);
  assert.match(await sampleTab.locator(".cover-actions-bar [data-do='page:7']").innerText(), /現場チェックを見る/);
  assert.equal(await sampleTab.locator(".workflow-links [data-do='page:7']").count(), 1);
  // Disable back to OFF -> immediately hidden on master tab & cover
  await act(sampleTab, "page:5");
  await sampleChecks.click();
  assert.equal(await sampleChecks.getAttribute("aria-checked"), "false");
  assert.equal(await sampleTab.locator(".workflow-links [data-do='page:7']").count(), 0);
  assert.match(await sampleTab.innerText("#staffDraft"), /現在の設定：チェック記録は無効です。見るだけが標準です/);
  await act(sampleTab, "page:8");
  assert.equal(await sampleTab.locator("main [data-do='page:7']").count(), 0);
  // Reload sample -> remains OFF and consistent on both Cover and Step 5
  await sampleTab.reload();
  await sampleTab.waitForSelector("#roleBar:has-text('見本')");
  assert.equal(await sampleTab.locator("main [data-do='page:7']").count(), 0);
  assert.equal(await sampleTab.locator(".workflow-links [data-do='page:7']").count(), 0);
  await act(sampleTab, "page:5");
  assert.equal(await sampleTab.locator("#staffDraft [data-do=staffChecks]").getAttribute("aria-checked"), "false");
  assert.equal(await sampleTab.locator(".workflow-links [data-do='page:7']").count(), 0);
  await act(sampleTab,"page:3");
  assert.match(await sampleTab.innerText("#sheet"),/機材サポートバン/);
  for(const kind of ["ボックス車","ウイング車","バン"]) {
    assert(await sampleTab.locator("#sheet .pill").filter({hasText:new RegExp("^"+kind+"$")}).count()>0,kind);
  }
  // Sample catalog edit/save must NOT alter real PC catalog!
  await act(sampleTab, "page:2");
  await sampleTab.locator("[data-stock='0']").fill("999");
  await act(sampleTab, "catalogSave");
  await act(sampleTab, "approve");
  await sampleTab.waitForSelector("#catalogState:has-text('第1版・格納済み')");
  await act(sampleTab,"page:8");
  assert.doesNotMatch(await sampleTab.innerText("main"),/トラックの車番/);
  await act(sampleTab,"page:1");
  await act(sampleTab,"removeDispatch");
  await act(sampleTab,"approve");
  await sampleTab.waitForSelector("output:has-text('残り1台')");
  await act(sampleTab,"page:8");
  assert.equal(await sampleTab.locator(".tier-truck").count(),1);
  await sampleTab.close();

  // Back in regular PC tab: verify normal history, current case, and real catalog are 100% unchanged!
  await pc.goto(origin + "?office=1");
  await pc.waitForSelector(".flow-nav");
  await act(pc, "page:5");
  const histText = await pc.innerText("#hist");
  assert.match(histText, /通常架空案件A/);
  assert.doesNotMatch(histText, /サマーライブ 2027/);
  await act(pc, "page:2");
  await pc.waitForSelector("#catalogState:has-text('第1版・格納済み')");
  assert.equal(await pc.innerText("#stockTotal"), pcStockTotal);

  // Export PC catalog v1
  await pc.waitForSelector("[data-do=catalogTransferOut]:enabled");
  const [dl1] = await Promise.all([pc.waitForEvent("download"), act(pc, "catalogTransferOut")]);
  const pcV1Buf = await readFile(await dl1.path());
  assert.doesNotMatch(await pc.innerText("dialog"), /JSON/);
  await act(pc, "close");

  // Create isolated iPad context
  const ipadCtx = await browser.newContext({
    viewport: { width: 820, height: 1180 },
    hasTouch: true,
    isMobile: false,
    userAgent:
      "Mozilla/5.0 (iPad; CPU OS 17_4 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.4 Mobile/15E148 Safari/604.1",
    acceptDownloads: true,
  });
  const ipad = attach(await ipadCtx.newPage());
  await ipad.goto(origin);
  await ipad.getByRole("button", { name: /事務所で計画を作る/ }).click();
  await act(ipad, "page:2");
  await ipad.waitForSelector(".catalog-origin-bar:has-text('このiPad（ブラウザ）')");

  // Fix 5: Clicking "別の端末の元表を受け取る" opens EXPLANATION modal BEFORE file picker!
  await act(ipad, "catalogTransferIn");
  await ipad.waitForSelector("dialog .transfer-card");
  const preText = await ipad.innerText("dialog");
  assert.match(preText, /この端末の現在の元表/);
  assert.match(preText, /このiPad（ブラウザ）/);
  assert.match(preText, /比較画面が開きます/);
  assert.match(preText, /自動では混ぜずに停止/);
  assert.doesNotMatch(preText, /JSON/);
  assert.equal(await ipad.locator("dialog [data-do=catalogPickFile].primary").count(), 1);
  // Select PC v1 file via filechooser triggered by "元表ファイルを選ぶ →"
  const [chooser1] = await Promise.all([
    ipad.waitForEvent("filechooser"),
    act(ipad, "catalogPickFile"),
  ]);
  await chooser1.setFiles({
    name: "loadform-moto-v1.json",
    mimeType: "application/json",
    buffer: pcV1Buf,
  });
  await ipad.waitForSelector("dialog .transfer-compare");
  const cmp1 = await ipad.innerText("dialog");
  assert.match(cmp1, /この端末の現在の元表/);
  assert.match(cmp1, /受け取る元表/);
  assert.match(cmp1, /事務所PC/);
  assert.doesNotMatch(cmp1, /JSON/);
  await act(ipad, "catalogAcceptIncoming");
  await ipad.waitForSelector("#catalogState:has-text('第1版・格納済み')");
  assert.match(await ipad.innerText("#sheet"), /25 点/);

  // Conflict STOP test: diverge on PC and iPad independently
  await act(pc, "catalogRevise");
  await pc.locator("[data-stock='0']").fill("30");
  await act(pc, "catalogSave");
  await act(pc, "approve");
  await pc.waitForSelector("#catalogState:has-text('第2版・格納済み')");
  const [dl2] = await Promise.all([pc.waitForEvent("download"), act(pc, "catalogTransferOut")]);
  const pcV2Buf = await readFile(await dl2.path());
  await act(pc, "close");

  await act(ipad, "catalogRevise");
  await ipad.locator("[data-stock='0']").fill("18");
  await ipad.locator("[data-stock='1']").fill("7");
  await act(ipad, "catalogSave");
  await act(ipad, "approve");
  await ipad.waitForSelector("#catalogState:has-text('第2版・格納済み')");

  // Receive PC v2 via explanation modal -> file chooser -> Conflict STOP
  await act(ipad, "catalogTransferIn");
  await ipad.waitForSelector("dialog .transfer-card:has-text('第2版')");
  const [chooser2] = await Promise.all([
    ipad.waitForEvent("filechooser"),
    act(ipad, "catalogPickFile"),
  ]);
  await chooser2.setFiles({
    name: "loadform-moto-v2.json",
    mimeType: "application/json",
    buffer: pcV2Buf,
  });
  await ipad.waitForSelector("dialog .diff-pick");
  const conflictText = await ipad.innerText("dialog");
  assert.match(conflictText, /両方で変更されています/);
  assert.match(conflictText, /自動では混ぜません/);
  await ipad.locator("dialog input[type=radio][name=mergePick_0][value=incoming]").check();
  await ipad.locator("dialog input[type=radio][name=mergePick_1][value=local]").check();
  await act(ipad, "catalogMergeApply");
  await ipad.waitForSelector("#catalogState:has-text('第3版・格納済み')");
  const rowText = async (unitId) =>
    ipad.locator("#sheet tbody tr").filter({ hasText: unitId }).first().innerText();
  assert.match(await rowText(unit0Id), /30 点/);
  assert.match(await rowText(unit1Id), /7 点/);

  // --- Fix 6: Staff Freshness Display on Cover, Field Check, Help Modal, + Live 3-min Expiry & Edition 2 Diff ---
  // 1. Staff sample viewer (?mode=viewer)
  const viewerSample = attach(await browser.newPage({ viewport: { width: 1280, height: 900 } }));
  await viewerSample.goto(origin + "?mode=viewer");
  await viewerSample.waitForSelector(".staff-fresh-bar");
  assert.equal(
    await viewerSample.locator("#roleBar").evaluate((el) => getComputedStyle(el).backgroundColor),
    "rgb(8, 101, 104)",
  );
  assert.match(await viewerSample.innerText(".staff-fresh-bar"), /確認時刻.*3分/s);
  const viewerNav = await viewerSample.innerText("header nav");
  assert.doesNotMatch(viewerNav, /現場チェック/);
  assert.match(viewerNav, /車両情報/);
  assert.doesNotMatch(viewerNav, /連絡|編集/);
  const demoVan=viewerSample.locator(".tier-truck").last();
  assert.match(await demoVan.innerText(),/3号車.*小物運搬.*30-03.*機材サポートバン.*バン.*ステージ袖.*観音開き.*1 点.*最大.*右スライドドアあり.*床面高.*タイヤハウス.*座席/s);
  await demoVan.click();
  await viewerSample.waitForSelector(".stage");
  await act(viewerSample, "page:7");
  await viewerSample.waitForSelector(".staff-fresh-bar");
  assert.equal(await viewerSample.locator("[data-do^='fieldToggle'], [data-do=fieldComplete], [data-do=fieldVerifyVisual]").count(), 0);
  await act(viewerSample, "fieldHelp");
  await viewerSample.waitForSelector("dialog .qg-fresh");
  assert.match(await viewerSample.innerText("dialog .qg-fresh"), /3分.*最新を確認する.*やり直し/s);
  await act(viewerSample, "close");
  await viewerSample.close();

  // 2. Live published fictional session -> Cover freshness + 3-min expiry (no polling) + Ed.2 plate diff
  const pubMaster = attach(await browser.newPage({ viewport: { width: 1360, height: 900 } }));
  await pubMaster.goto(origin + "?office=1");
  await act(pubMaster, "page:1");
  await pubMaster.fill("[name=dispatchPlate]", "架空 10-01");
  await act(pubMaster, "applyOnly");
  await act(pubMaster, "page:5");
  const checks=pubMaster.locator("#staffDraft [data-do=staffChecks]");
  assert.equal(await checks.getAttribute("aria-checked"),"false");
  await checks.click();
  assert.equal(await checks.getAttribute("aria-checked"),"true");
  await act(pubMaster, "relayReview");
  await act(pubMaster, "relayConfirm");
  await pubMaster.locator(".wizard-step [data-do=save]").click();
  await pubMaster.waitForSelector(".title .pill:text-is('保存2回目')");
  await pubMaster.click("#issueSetup summary");
  await pubMaster.fill("[name=publishKey]", secret);
  await pubMaster.fill(
    "[name=relayValidUntil]",
    new Date(Date.now() + 86400000 + 32400000).toISOString().slice(0, 19) + "+09:00",
  );
  await act(pubMaster, "relayPublish");
  await pubMaster.waitForSelector(".relay-issued");
  await act(pubMaster, "close");
  const staffLink = await pubMaster.locator(".relay-issued a").getAttribute("href");
  assert(staffLink.endsWith("&checks=1"));
  const staffCode = await pubMaster.locator("[name=fieldCode]").inputValue();

  const staff = attach(await browser.newPage({ viewport: { width: 820, height: 1180 } }));
  await staff.goto(staffLink);
  await staff.fill("[name=sessionCode]", staffCode);
  await act(staff, "sessionOpen");
  // Cover MUST show last confirmed time strip
  await staff.waitForSelector(".staff-fresh-bar:has-text('第1版｜最終確認')");
  await act(staff, "page:7");
  await staff.waitForSelector("#syncStatus:has-text('確認済み')");
  if (await staff.locator("[data-do=fieldDateConfirm]").isVisible()) {
    await act(staff, "fieldDateConfirm");
  }
  await staff.fill("[name=fieldStaff]", "スタッフA");
  await act(staff, "fieldVerifyVisual");
  await staff.waitForSelector("#syncStatus:has-text('確認済み')");
  await act(staff, "fieldToggle:0");
  await staff.waitForSelector(".field-check-row.checked");

  // Master polls recorded check history, disables check recording -> tab & cover button vanish, history preserved!
  await act(pubMaster, "relayPollNow");
  await pubMaster.waitForSelector(".relay-log li");
  const eventsBeforeOff = await pubMaster.locator(".relay-log li").count();
  assert(eventsBeforeOff >= 1, "expected recorded check history before disabling");
  assert.equal(await pubMaster.locator(".workflow-links [data-do='page:7']").count(), 1);
  await pubMaster.locator(".staff-options [data-do=staffChecks]").click();
  assert.equal(await pubMaster.locator(".staff-options [data-do=staffChecks]").getAttribute("aria-checked"), "false");
  assert.equal(await pubMaster.locator(".workflow-links [data-do='page:7']").count(), 0);
  assert.equal(await pubMaster.locator(".relay-log li").count(), eventsBeforeOff, "disabling checks must preserve existing check history");
  const issuedOffText = await pubMaster.locator(".staff-options").innerText();
  assert.match(issuedOffText, /現在の設定：チェック記録は無効です。見るだけが標準です/);
  assert.match(issuedOffText, /反映時期：次に渡すURL・QRは「見るだけ」です。配布済みのリンクは変わりません。/);
  assert.match(issuedOffText, /記録済みの履歴は無効化しても消えません/);
  await act(pubMaster, "page:8");
  assert.equal(await pubMaster.locator("main [data-do='page:7']").count(), 0);
  await act(pubMaster, "page:5");
  await pubMaster.locator(".staff-options [data-do=staffChecks]").click();
  assert.equal(await pubMaster.locator(".staff-options [data-do=staffChecks]").getAttribute("aria-checked"), "true");
  assert.equal(await pubMaster.locator(".workflow-links [data-do='page:7']").count(), 1);

  // Simulate 3 minutes elapsed -> orange banner appears, write disabled, ZERO polling requests
  let polled = 0;
  const watchReq = (r) => {
    if (r.url().includes("/api/sessions/")) polled++;
  };
  staff.on("request", watchReq);
  await staff.evaluate(() => {
    const orig = Date.now;
    Date.now = () => orig() + 181000;
  });
  await staff.waitForSelector(".freshness:has-text('3分過ぎました')");
  assert(await staff.isDisabled("[data-do='fieldToggle:0']"));
  assert(await staff.isDisabled("[data-do=fieldComplete]"));
  await staff.waitForTimeout(2500);
  staff.off("request", watchReq);
  assert.equal(polled, 0, "staff screen must not poll in background");

  // Master publishes Edition 2 with plate change 10-01 -> 10-99
  await act(pubMaster, "page:1");
  await pubMaster.fill("[name=dispatchPlate]", "架空 10-99");
  await act(pubMaster, "applyOnly");
  await act(pubMaster, "page:5");
  await act(pubMaster, "relayReview");
  await act(pubMaster, "relayConfirm");
  await pubMaster.locator(".wizard-step [data-do=save]").click();
  await pubMaster.waitForSelector(".title .pill:text-is('保存3回目')");
  await act(pubMaster, "relayUpdate");
  await pubMaster.waitForSelector("dialog:has-text('第2版')");
  await act(pubMaster, "close");

  // Staff clicks "最新を確認する" -> front diff modal with plate change & reset instructions
  await staff.click(".freshness button");
  await staff.waitForSelector("dialog[open] .edition-banner");
  const diffMsg = await staff.innerText("dialog .edition-banner");
  assert.match(diffMsg, /第2版/);
  assert.match(diffMsg, /10-01.*10-99/s);
  assert.match(diffMsg, /担当者名.*車番確認/s);
  assert.equal(await staff.locator(".field-check-row.checked").count(), 0);
  await act(staff, "dismissNotice");
  await pubMaster.close();
  await staff.close();
  await pcCtx.close();
  await ipadCtx.close();

  // --- Fix 1 + #13: manual.html onboarding first-screen + Mac v0.5.3 direct ZIP download ---
  const manual = attach(await browser.newPage({ viewport: { width: 1360, height: 860 } }));
  await manual.goto(origin + "manual.html");
  await manual.waitForSelector("h1");
  assert.equal((await manual.innerText("h1")).trim(), "Macがなくても、指揮者はWebで始められます");
  assert.equal(await manual.locator(".cta-primary").count(), 1);
  assert.match(await manual.innerText(".cta-primary"), /まず見本で試す/);
  assert.equal(
    await manual.locator(".cta-primary").getAttribute("href"),
    "https://atatakeisi.github.io/Loadform2/?sample=1",
  );
  assert.match(await manual.innerText(".hero-actions"), /自分の機材で始める/);
  // Fix 1: Mac v0.5.3 direct ZIP button visible without scrolling in first viewport
  const macBtn = manual.locator(".hero-actions .cta-optional");
  assert.equal(await macBtn.count(), 1);
  assert.match(await macBtn.innerText(), /Macアプリをダウンロード.*v0\.5\.3/);
  assert.equal(
    await macBtn.getAttribute("href"),
    "https://github.com/atatakeisi/Loadform2/releases/download/v0.5.3/Loadform-2-Master-0.5.3-macOS-arm64.zip",
  );
  const macBox = await macBtn.boundingBox();
  assert(macBox && macBox.y + macBox.height <= 420, `Mac CTA below fold: ${JSON.stringify(macBox)}`);
  const heroNotes = await manual.innerText(".hero-subnotes");
  assert.match(heroNotes, /見本の保存は自分の案件・元表に影響しません/);
  assert.match(heroNotes, /v0\.5\.3.*Apple Silicon.*試作・実運搬不可/);
  assert.match(heroNotes, /右クリック/);
  assert.equal(await manual.locator(".roles .role-card").count(), 3);
  assert.equal(await manual.locator("#mac-app[open], #architecture[open]").count(), 0);
  const brokenImages = await manual.locator("img").evaluateAll((imgs) =>
    imgs.filter((i) => !i.complete || i.naturalWidth === 0).map((i) => i.src),
  );
  assert.deepEqual(brokenImages, []);
  for (const width of [1360, 820, 390]) {
    await manual.setViewportSize({ width, height: 844 });
    assert(
      await manual.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1),
      `manual.html horizontal overflow at width ${width}`,
    );
  }
  const mobileCtaHeights = await manual
    .locator(".hero-actions a")
    .evaluateAll((els) => els.map((e) => e.getBoundingClientRect().height));
  assert(mobileCtaHeights.every((h) => h >= 44), `manual mobile CTA too short: ${mobileCtaHeights}`);
  // Minimal fix checks on manual.html (#staff-guide & #qr-guide)
  await manual.locator("#staff-guide details summary").click();
  const staffGuideText = await manual.locator("#staff-guide").innerText();
  assert.match(staffGuideText, /既定は「見るだけ」が標準/);
  assert.match(staffGuideText, /完了送信は必須ではありません/);
  assert.match(staffGuideText, /1 点ずつチェック（チェック記録を有効にした案件だけ）/);
  const qrGuideText = await manual.locator("#qr-guide").innerText();
  assert.match(qrGuideText, /チェック記録を使わない（見るだけ）.*チェック記録を使う/s);
  assert.match(qrGuideText, /スタッフ用QRを表示/);
  assert.match(qrGuideText, /LINE 用テキストをコピー/);
  await manual.close();

  // Minimal fix check on guide.html -> QR summary + working link to manual.html#qr-guide
  const guide = attach(await browser.newPage({ viewport: { width: 1280, height: 900 } }));
  await guide.goto(origin + "guide.html");
  assert.equal(await guide.locator("nav a[href='manual.html#qr-guide']").count(), 1);
  const guideBody = await guide.innerText("body");
  assert.match(guideBody, /スタッフ用QRを表示/);
  assert.match(guideBody, /LINE 用テキストをコピー/);
  assert.match(guideBody, /指揮権は渡らず/);
  assert.match(guideBody, /別経路/);
  assert.match(guideBody, /案件名・日付・会場・版を確認/);
  await guide.locator("dl a[href='manual.html#qr-guide']").click();
  await guide.waitForSelector("#qr-guide");
  assert.match(guide.url(), /manual\.html#qr-guide$/);
  await guide.close();

  assert.deepEqual(errors, []);
  console.log("PASS acceptance criteria #1-#13 + Fixes 1-6 (Mac v0.5.3 link, sample isolation, entry IDB catalog, role colors, pre-receive explain, staff freshness)");
} finally {
  await browser?.close();
  server.close();
}
