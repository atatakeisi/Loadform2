import assert from "node:assert/strict";
import { once } from "node:events";
import { chromium } from "playwright-core";
import { makeLocalServer } from "../relay/local-dev.mjs";
import { randomId } from "../relay/src/service.mjs";

const secret = randomId();
const server = makeLocalServer(secret).listen(0, "127.0.0.1");
await once(server, "listening");
const origin = "http://127.0.0.1:" + server.address().port + "/";
let browser;
try {
  browser = await chromium.launch({ channel: "chrome", args: ["--enable-unsafe-swiftshader"] });
  const errors = [];
  const page = async () => {
    const p = await browser.newPage({ viewport: { width: 1440, height: 1000 } });
    p.setDefaultTimeout(5500);
    p.on("pageerror", (err) => errors.push(err.message));
    return p;
  };
  const click = (p, key) =>
    p
      .locator('[data-do="' + key + '"]')
      .first()
      .click();
  const field = (p, name) => p.locator("[name=" + name + "]");
  const lock = async (p) => {
    await click(p, "openDispatch:0");
    await click(p, "view:1");
    const box = p.locator('[data-pick="0"]');
    await box.click();
    const before = await box.innerHTML();
    assert.equal(await p.locator(
      ".palette, [data-card], [data-do^='place:'], [data-do^='unload:'], [name=q0], [data-do^=catalog]",
    ).count(), 0);
    const count = await p.locator("[data-pick]").count();
    await p.evaluate(() => {
      const card = document.createElement("button");
      card.dataset.card = "0";
      card.setAttribute("aria-disabled", "false");
      document.body.append(card);
      for (const action of ["palette", "place:0", "unload:0", "catalogSave", "catalogImport", "page:1", "applyOnly", "returnTrip", "relayUpdate", "venueAddZone:0", "venueAddItem:0", "venueDeleteItem", "venueUploadBg", "festival", "page:10", "stageSelection", "checkMap", "truckSetup:0"]) {
        card.dataset.do = action;
        card.click();
      }
      for (const type of ["pointerdown", "pointermove", "pointerup"]) {
        card.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerType: "mouse", clientX: 400, clientY: 450 }));
      }
      card.remove();
    });
    assert.equal(await p.locator("[data-pick]").count(), count);
    assert.equal(await p.locator(".palette, #cardGhost, #scene[data-drop], [name=q0]").count(), 0);
    await p.keyboard.press("r");
    assert.equal(await box.innerHTML(), before);
    await box.click();
    assert.equal(
      await p.locator("dialog[open], .action-log, [data-do=save], [data-do^='move:']").count(),
      0,
    );
  };

  const disabled = await page();
  const localUrl = new URL(origin).origin;
  let requests = 0;
  await disabled.route(localUrl + "/api/**", (route) => {
    requests++;
    return route.abort();
  });
  await disabled.route(
    (url) => url.pathname === "/",
    async (route) => {
      const response = await route.fetch();
      const body = (await response.text()).replace(
        'name="relay-origin" content="' + localUrl + '"',
        'name="relay-origin" content=""',
      );
      await route.fulfill({ response, body });
    },
  );
  await disabled.goto(origin + "?office=1");
  await click(disabled, "page:5");
  await disabled.waitForSelector("text=中継先は未設定です");
  assert.equal(await disabled.locator("[data-do=relayPublish]").count(), 0);
  await disabled.goto(origin + "?session=" + randomId());
  await disabled.waitForSelector("[role=alert]");
  assert.equal(await disabled.locator(".cover-board,[name=sessionCode]").count(), 0);
  assert.equal(requests, 0);
  await disabled.close();

  const master = await page();
  await master.goto(origin + "?office=1");
  await click(master, "page:1");
  await field(master, "q0").fill("5");
  master.once("dialog", (d) => d.dismiss());
  await click(master, "selectDispatch:1");
  assert.equal(await field(master, "q0").inputValue(), "5");
  await field(master, "q0").fill("4");
  await field(master, "dq_1_0").fill("9");
  await click(master, "applyOnly");
  await master.waitForSelector("output:has-text('全号車合計 13 が倉庫在庫 12')");
  assert.equal(await field(master, "dq_1_0").inputValue(), "9");
  await field(master, "dq_1_0").fill("1");
  await click(master, "applyOnly");
  await click(master, "page:8");
  assert.match(await master.innerText('[data-do="openDispatch:0"]'), /必須条件を通過/);
  assert.match(await master.innerText('[data-do="openDispatch:1"]'), /未計算/);
  await click(master, "page:5");
  master.once("dialog", (d) => d.accept());
  await click(master, "sample");
  await click(master, "page:1");
  await field(master, "dispatchPlate").fill("代車 90-01");
  await click(master, "applyOnly");
  await click(master, "page:5");
  await click(master, "relayReview");
  assert.match(await master.innerText("dialog"), /90-01/);
  const review = master.locator(".publish-review");
  assert.equal(await review.locator(".qg-step").count(), 5);
  assert(await review.locator(".qg-step > div").evaluateAll(nodes =>
    nodes.every(node => parseFloat(getComputedStyle(node).fontSize) >= 22 &&
      node.getBoundingClientRect().left > node.previousElementSibling.getBoundingClientRect().right)));
  for (const width of [960, 390, 1440]) {
    await master.setViewportSize({ width, height: 940 });
    assert(await master.locator("dialog").evaluate(node => node.scrollWidth <= node.clientWidth + 1));
  }
  await master.locator("dialog").screenshot({ path: "screens/publish-review.png" });
  await click(master, "relayConfirm");
  await master.locator(".wizard-step [data-do=save]").click();
  await master.waitForSelector(".title .pill:text-is('保存2回目')");
  const chooseKey = async (contents) => {
    const [picker] = await Promise.all([master.waitForEvent("filechooser"), click(master, "relayLoadKey")]);
    await picker.setFiles({ name: "PUBLISH_KEY.txt", mimeType: "text/plain", buffer: Buffer.from(contents) });
  };
  await master.click("#issueSetup summary");
  await chooseKey("invalid");
  await master.waitForSelector("#keyStatus:has-text('形式')");
  assert.equal(await field(master, "publishKey").inputValue(), "");
  await chooseKey(secret + "\n");
  await master.waitForSelector("#keyStatus:has-text('読み込みました')");
  assert.equal(await field(master, "publishKey").getAttribute("type"), "password");
  assert(!(await master.innerText("body")).includes(secret));
  await field(master, "relayValidUntil").fill(
    new Date(Date.now() + 86400000 + 32400000).toISOString().slice(0, 19) + "+09:00",
  );
  await click(master, "relayPublish");
  await master.waitForSelector(".relay-issued");
  const urlButton = master.locator("dialog [data-do=relayCopyUrl]");
  await master.evaluate(() => {
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: {
      writeText: async () => { throw new Error("denied"); },
    } });
  });
  await urlButton.click();
  await master.waitForSelector(".copy-status:has-text('自動コピーができません')");
  assert.doesNotMatch(await urlButton.innerText(), /コピー済/);
  assert(await master.locator("dialog [data-copy=url]").evaluate(el =>
    el.selectionStart === 0 && el.selectionEnd === el.value.length));
  await master.evaluate(() => {
    navigator.clipboard.writeText = async value => { window.copiedValue = value; };
  });
  await urlButton.click();
  await master.waitForSelector(".copy-status:has-text('コピーしました')");
  assert.match(await urlButton.innerText(), /コピー済/);
  await click(master, "close");
  const viewLink = await master.locator(".relay-issued a").getAttribute("href");
  const code = await field(master, "fieldCode").inputValue();
  assert(viewLink.startsWith(origin));
  assert.equal(await master.evaluate(() => window.copiedValue), viewLink);
  assert.match(viewLink.slice(origin.length), /^\?session=[a-f0-9]{32}$/);
  await click(master,"staffChecks");
  const link = await master.locator(".relay-issued a").getAttribute("href");
  assert.equal(link,viewLink+"&checks=1");
  await click(master,"staffQr");
  await master.waitForSelector("dialog .staff-qr");
  assert.equal(await master.locator("dialog input,dialog textarea").count(),0);
  assert.match(await master.innerText("dialog .issued-caption"),/第1版/);
  await click(master,"close");
  const line = await master.locator(".relay-issued textarea").inputValue();
  assert.match(line, /代車 90-01/);
  assert(line.endsWith(link));
  for (const text of ["サマーライブ 2027","ベイホール（架空）","2027-07-24","第1版"]) {
    assert(line.includes(text));
    assert((await master.innerText(".relay-issued .issued-caption")).includes(text));
  }
  assert(!line.includes(code) && !line.includes(secret));

  const p = await page();
  await p.goto(origin + "?mode=viewer");
  await lock(p);
  await p.goto(origin + "?mode=edit&mode=viewer");
  await lock(p);
  await p.goto(link + "&relay=https://invalid.example");
  await p.waitForSelector("[role=alert]");
  assert.equal(await p.locator(".cover-board,[name=sessionCode]").count(), 0);
  await p.goto(viewLink);
  await field(p,"sessionCode").fill(code);
  await click(p,"sessionOpen");
  await click(p,"page:7");
  await p.waitForSelector(".field-header");
  assert.doesNotMatch(await p.innerText("header nav"),/現場チェック/);
  assert.equal(await p.locator(".field-gate,.field-check-row,[data-do=fieldComplete]").count(),0);
  await p.goto(link);
  const unlock = async (key) => {
    await field(p, "sessionCode").fill(key);
    await click(p, "sessionOpen");
  };
  await unlock("");
  await p.waitForSelector("[aria-invalid=true]");
  await p.click("#revealCode");
  assert.equal(await field(p,"sessionCode").getAttribute("type"),"text");
  await unlock(randomId());
  await p.waitForSelector("text=現場データを開けません");
  assert.equal(await p.locator(".cover-board").count(), 0);
  await unlock(code);
  await lock(p);
  await click(p, "page:9");
  await p.waitForSelector("#venueSvg .vitem");
  assert.equal(await p.locator("#venueSvg [data-vitem],#venueSvg [data-vzone],#venueSvg [data-vresize]").count(),0);
  assert.equal(await p.locator(".venue-palette, [data-do^='venueAddZone:'], [data-do='venueDeleteItem']").count(), 0);
  await click(p, "venueSelectItem:0");
  await p.waitForSelector("[data-do='venueJump3d:0']");
  await click(p, "venueJump3d:0");
  await p.waitForSelector("#scene");
  await click(p, "page:7");
  const verify = async (staff) => {
    if(await p.locator("[data-do=fieldDateConfirm]").isVisible()){
      await click(p,"fieldDateConfirm");
      await p.waitForSelector(".date-ok");
    }
    await field(p, "fieldStaff").fill(staff);
    await click(p, "fieldVerifyVisual");
    await p.waitForSelector("#syncStatus:has-text('確認済み')");
  };
  assert.match(await p.innerText(".field-plate-box"), /90-01/);
  await verify("担当A");
  assert.match(await p.innerText(".next-check"),/次は1番/);
  await p.click(".next-check");
  await p.waitForSelector(".next-check:has-text('次は2番')");
  await p.click(".field-check-row.checked");
  await p.waitForSelector(".next-check:has-text('次は1番')");
  await click(p, "fieldToggle:0");
  await p.waitForSelector("#syncStatus:has-text('確認済み')");
  await click(p, "selectDispatch:1");
  assert.equal(await p.locator(".field-check-row.checked").count(), 0);
  await verify("担当B");
  let backgroundRequests=0;
  const countRequests=req=>{if(req.url().includes("/api/sessions/")) backgroundRequests++;};
  p.on("request",countRequests);
  await p.evaluate(()=>{const now=Date.now; Date.now=()=>now()+181000});
  await p.waitForSelector(".freshness");
  assert(await p.isDisabled("[data-do='fieldToggle:0']"));
  assert(await p.isDisabled("[data-do=fieldComplete]"));
  await p.waitForTimeout(5100);
  p.off("request",countRequests);
  assert.equal(backgroundRequests,0);
  await p.click("#freshness button");
  await p.waitForSelector("#freshResult:has-text('最新です')");
  await p.route("**/events",route=>route.abort(),{times:1});
  await click(p, "fieldToggle:0");
  await p.waitForSelector("#syncStatus:has-text('通信できません')");
  await p.context().setOffline(true);
  await p.waitForSelector(".freshness");
  assert(await p.isDisabled("[data-do='fieldToggle:0']"));
  await p.context().setOffline(false);
  await p.reload();
  await unlock(code);
  await click(p, "page:7");
  await click(p, "selectDispatch:1");
  await p.waitForSelector("#syncStatus:has-text('確認済み')");
  assert.equal(await p.locator(".field-check-row.checked").count(), 1);
  assert.equal(await p.locator(".field-gate .pass").count(), 0);
  await click(p, "selectDispatch:0");
  assert.match(await p.innerText(".field-check-row.checked"), /SP-1/);
  assert.equal(await p.locator(".field-gate .pass").count(), 0);
  await click(master, "relayPollNow");
  await master.waitForSelector(".relay-status-grid:has-text('2 件')");
  // In-place edition 2 push on the same URL / confirmation code.
  await click(master, "page:1");
  await field(master, "dispatchPlate").fill("代車 90-02");
  await click(master, "applyOnly");
  await click(master, "page:5");
  await master.waitForSelector(".edition-draft-note");
  await click(master, "relayReview");
  await click(master, "relayConfirm");
  await master.locator(".wizard-step [data-do=save]").click();
  await master.waitForSelector(".title .pill:text-is('保存3回目')");
  await click(master, "relayUpdate");
  await master.waitForSelector("dialog:has-text('第2版')");
  await click(master, "close");
  await master.waitForSelector(".relay-status-grid:has-text('第2版')");
  // Viewer pulls edition 2 on demand without changing URL or confirmation code.
  await click(p, "relayPollNow");
  await p.waitForSelector("dialog[open] .edition-banner:has-text('第2版')");
  assert.match(await p.innerText(".edition-banner"),/90-01.*90-02/);
  assert.match(await p.innerText(".edition-banner"),/担当者名.*車番確認/);
  assert.match(await p.innerText(".field-plate-box"), /90-02/);
  assert.equal(await p.locator(".field-check-row.checked").count(), 0);
  await click(p, "dismissNotice");
  assert.equal(await p.locator(".edition-banner").count(), 0);
  await click(master, "page:1");
  await click(master, "duplicate");
  await master.waitForSelector(".cover-board:has-text('複製')");
  await click(master, "page:5");
  assert.equal(await master.locator(".relay-issued").count(), 0);
  await verify("担当C");
  for (let i = 0; i < 16; i++) await click(p, "fieldToggle:" + i);
  await click(p, "fieldComplete");
  await p.waitForSelector(".field-done");
  await click(p, "fieldToggle:1");
  await p.waitForSelector("#syncStatus:has-text('確認済み')");
  await p.reload();
  await unlock(code);
  await click(p, "page:7");
  assert.equal(await p.locator(".field-done").count(), 0);
  assert.equal(await p.locator(".field-check-row.checked").count(), 15);
  await verify("担当C");
  await click(p, "fieldComplete");
  await p.waitForSelector(".field-alert li");
  await click(p, "phase:1");
  assert.equal(await p.locator(".field-alert li").count(), 0);
  await p.route("**/events", (r) => r.fulfill({ status: 410, json: { error: "expired" } }));
  await click(p, "relayPollNow");
  await p.waitForSelector("text=期限が切れました");
  assert.equal(await p.locator(".field-list").count(), 0);

  const mac = await page();
  await mac.addInitScript((testKey) => {
    let failed = false;
    window.__TAURI__ = {
      core: {
        invoke: async (cmd, args) => {
          if (cmd === "save_catalog_local") {
            if (!window.attempts) {
              window.attempts = 1;
              throw Error("試験用の書き込みエラー");
            }
            window.attempts++;
            await new Promise(resolve => { window.finishCatalog = resolve; });
            window.testCatalog = JSON.parse(args.content);
            return;
          }
          if (cmd === "load_catalog_local") return JSON.stringify(window.testCatalog);
          if (cmd === "load_publish_key_local") return testKey;
          if (cmd === "master_dir") return "TEST";
          if (cmd === "list_cases_local") return [];
          if (cmd === "save_case_local" && !failed) {
            failed = true;
            throw Error("mock failure");
          }
          return "ok";
        },
      },
    };
  }, secret);
  await mac.goto(origin + "?office=1");
  await click(mac, "save");
  await mac.waitForSelector("output:has-text('Mac 保存失敗')");
  await click(mac, "retryLocal:0");
  await mac.waitForSelector("output:has-text('ブラウザと Mac に保存')");
  await click(mac, "page:5");
  assert(await field(mac, "publishKey").isDisabled());
  await click(mac, "relayReview");
  await click(mac, "relayConfirm");
  await mac.waitForFunction(() => !!document.querySelector("[name=publishKey]")?.value);
  assert.equal(await field(mac, "publishKey").inputValue(), secret);
  await field(mac, "relayValidUntil").fill(
    new Date(Date.now() + 86400000 + 32400000).toISOString().slice(0, 19) + "+09:00",
  );
  await click(mac, "relayPublish");
  await mac.waitForSelector("dialog [data-copy=url]");
  assert((await mac.locator("dialog [data-copy=url]").inputValue()).startsWith("https://atatakeisi.github.io/Loadform2/?session="));
  await click(mac, "close");
  await click(mac, "page:2");
  await mac.evaluate(() => { window.confirm = () => { throw Error("native confirm unavailable"); }; });
  await click(mac, "catalogSave");
  assert.match(await mac.innerText("dialog"), /第1版.*[\s\S]*登録車番[\s\S]*このMac/);
  await mac.getByRole("button",{name:"キャンセル"}).click();
  assert.equal(await mac.evaluate(() => window.attempts),undefined);
  await click(mac, "catalogSave");
  await click(mac, "approve");
  await mac.waitForSelector("#catalogError:has-text('試験用の書き込みエラー')");
  await click(mac, "catalogSave");
  await click(mac, "approve");
  await mac.waitForFunction(() => !!window.finishCatalog);
  assert(await mac.locator("[data-do=catalogSave]").isDisabled());
  assert.match(await mac.innerText("[data-do=catalogSave]"), /保存中/);
  await mac.evaluate(() => window.finishCatalog());
  await mac.waitForSelector(".inventory-intro:has-text('第1版・格納済み')");
  assert.equal(await mac.evaluate(() => window.attempts),2);
  await mac.waitForSelector("output:has-text('保有マスターを保存')");
  const base = await mac.evaluate(() => window.testCatalog);
  assert.equal(base.schema, "loadform-catalog-v1");
  assert(base.units.every(u => u.q === 0));
  assert(!("dispatches" in base));
  await mac.evaluate(() => { window.testCatalog.units[0].stock = 37; });
  await click(mac, "page:8");
  await click(mac, "page:1");
  await click(mac, "returnTrip");
  await mac.waitForSelector("h1:has-text('撤収便')");
  await click(mac, "page:1");
  await click(mac, "new");
  await click(mac, "approve");
  await mac.waitForSelector("#stockSum0:has-text('0 / 37')");
  // Resume the second edition in the issuing browser.
  const office = master;
  office.setDefaultTimeout(8000);
  await office.goto(origin);
  await office.getByText(/再開する｜/).click();
  async function offer(sender) {
    await sender.locator("#handover summary").click();
    await sender.getByText(/を発行・再発行/).click();
    await sender.waitForSelector("#issued strong");
    return (await sender.innerText("#issued strong")).split("\n").at(-1);
  }
  async function preview(receiver, value, fieldRole=true) {
    await receiver.goto(origin);
    await receiver.getByText(fieldRole?/現場指揮者として引き継ぐ/:/事務所として受け取る/).click();
    assert.equal(await receiver.locator("#handover .primary:visible").count(),1);
    await receiver.fill("#handover input",value);
    await receiver.getByText("案件を確認する").click();
    await receiver.waitForSelector("#handover strong");
    assert.equal(await receiver.locator("#handover .primary:visible").count(),0);
    assert(await receiver.locator("#workspace").isHidden());
  }
  const tablet = await page();
  const offerCode=await offer(office);
  await tablet.goto(origin);
  await tablet.getByText(/事務所として受け取る/).click();
  await tablet.fill("#handover input",offerCode);
  await tablet.getByText("案件を確認する").click();
  await tablet.waitForSelector("#handoverError:has-text('方向が違います')");
  assert.equal(await tablet.locator(".review-transfer button").count(),0);
  await preview(tablet,offerCode);
  assert.match(await tablet.innerText("#handover strong"),/90-02/);
  const accept = tablet.getByText("この端末を現場マスターにする");
  await tablet.context().setOffline(true);
  await accept.click();
  await tablet.waitForSelector("#handoverError:has-text('通信')");
  await tablet.context().setOffline(false);
  await accept.click();
  await tablet.waitForSelector("#fieldBar");
  await office.waitForSelector("#handover:has-text('編集できません')");
  assert(await office.locator("#workspace").isHidden());
  assert.doesNotMatch(await tablet.innerText("body"),/PUBLISH_KEY|完全 JSON|元表削除/);
  await tablet.context().setOffline(true);
  await tablet.locator("#changes input").first().fill("架空 00-03");
  await tablet.waitForSelector("#changes:has-text('未発行')");
  await tablet.context().setOffline(false);
  await tablet.reload();
  await tablet.getByText(/再開する｜/).click();
  await tablet.waitForSelector("#changes:has-text('未発行')");
  await tablet.check("#changes input[type=checkbox]");
  await tablet.click("#changes button");
  await tablet.waitForSelector("#fieldBar:has-text('第3版')");
  await tablet.waitForSelector(".operation-done:has-text('改訂版を発行しました')");
  assert(await tablet.isVisible("#workspace"));
  const staff = await page();
  await staff.goto(link);
  await field(staff,"sessionCode").fill(code);
  await click(staff,"sessionOpen");
  await staff.waitForSelector("#roleBar:has-text('第3版')");
  assert.equal(await staff.locator("main .primary:visible").count(),1);
  assert.equal(await staff.locator(".tier-truck[aria-pressed=true]").count(),1);
  assert.match(await staff.innerText("main"),/00-03/);
  assert(await staff.locator("#handover").isHidden());
  const returnCode=await offer(tablet);
  assert.match(await tablet.innerText("#issued"),/事務所の担当者へ/);
  await preview(office,returnCode,false);
  // The relay commits the transfer, but its response is lost.
  await office.route("**/master", async route => {
    const response = await route.fetch();
    assert.equal(response.status(),200);
    await route.abort();
  }, { times:1 });
  await office.getByText("この端末をマスターに戻す").click();
  await office.waitForSelector("#handoverError:has-text('受諾の結果')");
  await office.reload();
  await office.getByText(/再開する｜/).click();
  await office.waitForSelector("#roleBar:has-text('第3版')");
  await tablet.waitForSelector(".operation-done:has-text('事務所へ戻りました')");
  await click(office,"page:1");
  assert.equal(await field(office,"dispatchPlate").inputValue(),"架空 00-03");
  await tablet.waitForSelector("#handover:has-text('編集できません')",{timeout:9000});
  assert.deepEqual(errors, []);
  console.log(
    "PASS dispatch, viewer lock, session gate, two trucks, offline reload, expiration, duplicate and local retry",
  );
} finally {
  await browser?.close();
  server.close();
}
