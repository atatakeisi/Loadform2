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
    p.setDefaultTimeout(7000);
    p.on("pageerror", (err) => errors.push(err.message));
    return p;
  };
  const act = (p, key) => p.locator(`[data-do="${key}"]`).first().click();

  // --- #1, #2, #11: Entry 4 role-colored cards, no QR wording, role color continuity ---
  const entry = attach(await browser.newPage({ viewport: { width: 1360, height: 900 } }));
  await entry.goto(origin);
  await entry.waitForSelector(".role-cards");
  const cards = entry.locator(".role-cards > button");
  assert.equal(await cards.count(), 4);
  const entryText = await entry.innerText("#handover");
  assert.match(entryText, /スタッフとして参加する/);
  assert.match(entryText, /現場指揮者（現場マスター）|現場指揮者として引き継ぐ/);
  assert.match(entryText, /事務所として受け取る/);
  assert.match(entryText, /事務所で計画を作る/);
  assert.doesNotMatch(entryText, /QR|PUBLISH_KEY|IndexedDB|完全 JSON/);
  // Equal-sized cards check (width variance within 8px)
  const widths = await cards.evaluateAll((els) => els.map((e) => e.getBoundingClientRect().width));
  assert(Math.max(...widths) - Math.min(...widths) <= 8, `entry card widths diverged: ${widths}`);
  // Click field handover -> purple role color, single blue primary, code show/hide
  await entry.getByText(/現場指揮者.*引き継ぐ/).click();
  await entry.waitForSelector("#handover h2");
  assert.equal(await entry.evaluate(() => document.body.dataset.role), "field");
  assert.match(await entry.innerText("#handover h2"), /現場指揮者/);
  assert.equal(await entry.locator("#handover .primary:visible").count(), 1);
  assert.match(await entry.locator("#handover .primary:visible").innerText(), /案件を確認する/);
  await entry.click("#handover .primary");
  await entry.waitForSelector("#handover input[aria-invalid=true]");
  await entry.close();

  // --- #12: PC and iPad can BOTH be catalog master; transfer diff & conflict STOP ---
  const pcCtx = await browser.newContext({
    viewport: { width: 1360, height: 900 },
    acceptDownloads: true,
  });
  const pc = attach(await pcCtx.newPage());
  await pc.goto(origin);
  await pc.getByRole("button", { name: /事務所で計画を作る/ }).click();
  await pc.waitForSelector(".flow-nav");
  await act(pc, "page:2");
  await pc.waitForSelector(".catalog-origin-bar");
  const pcCatText = await pc.innerText(".inventory-intro");
  assert.match(pcCatText, /この端末が元表の大元です/);
  assert.match(pcCatText, /別のPC・iPadには自動で移りません/);
  assert.match(pcCatText, /引き継ぎコードでは元表は移りません/);
  assert.match(pcCatText, /発行キーファイル/);
  assert.doesNotMatch(pcCatText, /PUBLISH_KEY|IndexedDB|完全 JSON/);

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
  await pc.waitForSelector("dialog:has-text('発行キーファイル')");
  await act(pc, "approve");
  await pc.waitForSelector("#catalogState:has-text('第1版・格納済み')");
  assert.match(await pc.innerText(".catalog-counts"), /更新端末.*事務所PC/);

  // Verify entry screen shows catalog origin info
  await pc.goto(origin);
  await pc.waitForSelector(".entry-catalog-origin");
  const originInfo = await pc.innerText(".entry-catalog-origin");
  assert.match(originInfo, /この端末が元表の大元です（事務所PC）/);
  assert.match(originInfo, /第1版/);
  assert.match(originInfo, /引き継ぎコードでは元表は移りません/);

  // Export PC catalog v1
  await pc.getByRole("button", { name: /事務所で計画を作る/ }).click();
  await act(pc, "page:2");
  await pc.waitForSelector("[data-do=catalogTransferOut]:enabled");
  const [dl1] = await Promise.all([
    pc.waitForEvent("download"),
    act(pc, "catalogTransferOut"),
  ]);
  const pcV1Buf = await readFile(await dl1.path());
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
  assert.match(await ipad.innerText(".inventory-intro"), /発行キーファイル/);

  // Transfer PC catalog v1 -> iPad (initial adopt with comparison modal)
  await ipad.setInputFiles("#catalogFileInput", {
    name: "loadform-moto-v1.json",
    mimeType: "application/json",
    buffer: pcV1Buf,
  });
  await ipad.waitForSelector("dialog .transfer-compare");
  const cmp1 = await ipad.innerText("dialog");
  assert.match(cmp1, /この端末の現在の元表/);
  assert.match(cmp1, /受け取る元表/);
  assert.match(cmp1, /事務所PC/);
  await act(ipad, "catalogAcceptIncoming");
  await ipad.waitForSelector("#catalogState:has-text('第1版・格納済み')");
  assert.match(await ipad.innerText("#sheet"), /25 点/);

  // iPad full planning flow right up to publish prep (Step 2 shows early key prep notice)
  await act(ipad, "festival");
  await ipad.waitForSelector(".prep-key-note");
  assert.match(await ipad.innerText(".prep-key-note"), /発行キーファイル/);
  for (const [k, v] of Object.entries({
    name: "iPad架空テスト",
    date: "2027-08-15",
    time: "09:00",
    venue: "西ホール",
    address: "テスト市1-1",
    team: "B班",
    leader: "指揮者B",
  })) {
    await ipad.fill(`[name=${k}]`, v);
  }
  await ipad.click(".pick-list summary");
  await ipad.check("[name=unit0]");
  await ipad.fill("[name=qty0]", "4");
  await ipad.click(".pick-fleet summary");
  await ipad.check("[name=car0]");
  await act(ipad, "stageSelection");
  await ipad.waitForSelector(".setup-list li");
  await act(ipad, "checkMap");
  await ipad.waitForSelector(".flow-load");
  await act(ipad, "venueAutoPlan:0");
  await ipad.waitForSelector(".stage");
  await act(ipad, "page:5");
  await ipad.waitForSelector("[data-do=relayReview]");

  // --- Conflict STOP test: diverge on PC and iPad independently ---
  // PC edits stock[0] = 30 -> v2 and exports
  await act(pc, "catalogRevise");
  await pc.locator("[data-stock='0']").fill("30");
  await act(pc, "catalogSave");
  await act(pc, "approve");
  await pc.waitForSelector("#catalogState:has-text('第2版・格納済み')");
  const [dl2] = await Promise.all([
    pc.waitForEvent("download"),
    act(pc, "catalogTransferOut"),
  ]);
  const pcV2Buf = await readFile(await dl2.path());
  await act(pc, "close");

  // iPad edits stock[0] = 18 and stock[1] = 7 -> v2
  await act(ipad, "page:2");
  await act(ipad, "catalogRevise");
  await ipad.locator("[data-stock='0']").fill("18");
  await ipad.locator("[data-stock='1']").fill("7");
  await act(ipad, "catalogSave");
  await act(ipad, "approve");
  await ipad.waitForSelector("#catalogState:has-text('第2版・格納済み')");

  // iPad receives PC v2 -> must STOP with conflict warning & per-item choice (no auto-merge!)
  await ipad.setInputFiles("#catalogFileInput", {
    name: "loadform-moto-v2.json",
    mimeType: "application/json",
    buffer: pcV2Buf,
  });
  await ipad.waitForSelector("dialog .diff-pick");
  const conflictText = await ipad.innerText("dialog");
  assert.match(conflictText, /両方で変更されています/);
  assert.match(conflictText, /自動では混ぜません/);
  const radios = ipad.locator("dialog input[type=radio][name^=mergePick_]");
  assert((await radios.count()) >= 4, "expected per-item conflict radio choices");
  // Pick incoming (30) for first diff item, keep local (7) for second diff item
  await ipad.locator("dialog input[type=radio][name=mergePick_0][value=incoming]").check();
  await ipad.locator("dialog input[type=radio][name=mergePick_1][value=local]").check();
  await act(ipad, "catalogMergeApply");
  await ipad.waitForSelector("#catalogState:has-text('第3版・格納済み')");
  const rowText = async (unitId) =>
    ipad
      .locator("#sheet tbody tr")
      .filter({ hasText: unitId })
      .first()
      .innerText();
  assert.match(await rowText(unit0Id), /30 点/);
  assert.match(await rowText(unit1Id), /7 点/);
  // Confirm non-overwriting edition history [1, 2, 3] in IndexedDB
  const editions = await ipad.evaluate(async () => {
    const req = indexedDB.open("loadform");
    await new Promise((res, rej) => {
      req.onsuccess = res;
      req.onerror = rej;
    });
    const all = req.result.transaction("catalog").objectStore("catalog").getAll();
    await new Promise((res, rej) => {
      all.onsuccess = res;
      all.onerror = rej;
    });
    req.result.close();
    return all.result.map((c) => c.edition).sort((a, b) => a - b);
  });
  assert.deepEqual(editions, [1, 2, 3]);
  await pcCtx.close();
  await ipadCtx.close();

  // --- #13: manual.html onboarding first-screen verification ---
  const manual = attach(await browser.newPage({ viewport: { width: 1360, height: 860 } }));
  await manual.goto(origin + "manual.html");
  await manual.waitForSelector("h1");
  const h1 = await manual.innerText("h1");
  assert.equal(h1.trim(), "Macがなくても、指揮者はWebで始められます");
  assert.equal(await manual.locator(".cta-primary").count(), 1);
  assert.match(await manual.innerText(".cta-primary"), /まず見本で試す/);
  assert.match(await manual.innerText(".hero-actions"), /自分の機材で始める/);
  // Hero headline, primary CTA, and 3 role cards fit cleanly near top
  const heroBox = await manual.locator(".cta-primary").boundingBox();
  assert(heroBox && heroBox.y + heroBox.height <= 420, `primary CTA too low: ${JSON.stringify(heroBox)}`);
  assert.equal(await manual.locator(".roles .role-card").count(), 3);
  const roleColors = await manual.locator(".roles .role-pill").evaluateAll((els) =>
    els.map((e) => getComputedStyle(e).backgroundColor),
  );
  assert.equal(new Set(roleColors).size, 3, `role card colors not distinct: ${roleColors}`);
  const manualBody = await manual.innerText("body");
  assert.match(manualBody, /計画を作る指揮者/);
  assert.match(manualBody, /現場で受け取る指揮者/);
  assert.match(manualBody, /スタッフ/);
  assert.match(manualBody, /現場の一日/);
  assert.match(manualBody, /元表の大元は 1 台に決める/);
  assert.match(manualBody, /発行キー/);
  assert.match(manualBody, /試作・実運搬不可/);
  // Technical architecture & Mac app sections are collapsed by default
  assert.equal(await manual.locator("#mac-app[open], #architecture[open]").count(), 0);
  // All images load cleanly
  const brokenImages = await manual.locator("img").evaluateAll((imgs) =>
    imgs.filter((i) => !i.complete || i.naturalWidth === 0).map((i) => i.src),
  );
  assert.deepEqual(brokenImages, []);
  // Responsive no horizontal overflow on desktop, tablet, mobile
  for (const width of [1360, 820, 390]) {
    await manual.setViewportSize({ width, height: 844 });
    assert(
      await manual.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1),
      `manual.html horizontal overflow at width ${width}`,
    );
  }
  await manual.close();

  assert.deepEqual(errors, []);
  console.log("PASS acceptance criteria #1-#13 (entry, PC/iPad catalog master transfer & conflict STOP, manual.html onboarding)");
} finally {
  await browser?.close();
  server.close();
}
