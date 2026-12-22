import { chromium } from "playwright-core";
import assert from "node:assert/strict";
let browser = await chromium.launch({
  channel: "chrome",
  args: ["--enable-unsafe-swiftshader"],
});
try {
  let p = await browser.newPage({
      viewport: { width: 1400, height: 940 },
      acceptDownloads: true,
    }),
    errors = [],
    outside = [];
  p.setDefaultTimeout(4500);
  p.on("pageerror", (e) => {
    errors.push(e);
    console.log(e.message);
  });
  p.on("request", (r) => {
    if (
      !r.url().startsWith("http://127.0.0.1:8766/") &&
      !r.url().startsWith("blob:")
    )
      outside.push(r.url());
  });
  p.on("console", (m) => {
    if (m.type() === "error") console.log(m.text());
  });
  let click = (a) =>
      p
        .locator('[data-do="' + a + '"]')
        .first()
        .click(),
    shot = async (name) => {
      await p.waitForTimeout(320);
      await p.screenshot({ path: "screens/" + name + ".png" });
    };
  let check = (n, v) => {
    assert(v, n);
    console.log("PASS", n);
  };
  await p.goto("http://127.0.0.1:8766/" + "?office=1");
  await p.click('[data-do="openDispatch:0"]');
  await p.waitForSelector("#tags span");
  const label = (action) => p.locator(`[data-do="${action}"]`).allInnerTexts();
  assert.deepEqual(await label("page:1"), ["案件・条件", "案件・条件を編集"]);
  assert.deepEqual(await label("page:4"), ["検証レポート", "検証レポート →"]);
  assert.deepEqual(await label("compare"), []);
  assert.deepEqual(await label("listMode"), ["種類別に切替"]);
  await p.getByRole("button", { name: "案件・条件を編集" }).click();
  assert.match(await p.locator("main h2").nth(1).innerText(), /案件・条件/);
  for (const page of [1, 2, 3, 4, 5, 6]) {
    if (page === 4) await click("page:8");
    await click("page:" + page);
    assert.deepEqual(await label("page:1"), [2,3].includes(page) ? [] : ["案件・条件"]);
  }
  await click("page:0");
  await shot("3d");
  check("3D", await p.locator("canvas").count());
  const pdf = await p.pdf({ format: "A4", printBackground: true });
  check("print render", pdf.length > 10000);
  await click("phase:1");
  await click("next");
  await click("play");
  await p.waitForTimeout(1600);
  check("animation", (await p.innerText("main")).includes("取出し済"));
  await click("all");
  await click("view:1");
  await shot("top");
  check("SVG", await p.locator("#scene svg").count());
  await click("next");
  await shot("steps");
  check("steps", (await p.innerText("main")).includes("取出し前"));
  await click("all");
  await click("page:1");
  await shot("settings");
  await click("addRule:0");
  await p.selectOption("#rules0 [name=first]", "FOH");
  await p.selectOption("#rules0 [name=second]", "FOH");
  await click("applyOnly");
  check("same item refused", (await p.innerText("output")).includes("異なる機材"));
  await p.selectOption("#rules0 [name=second]", "SP");
  await click("addRule:1");
  await p.selectOption("#rules1 [name=first]", "CB");
  await p.selectOption("#rules1 [name=second]", "AMP");
  await click("applyOnly");
  check("order pairs", await p.inputValue("#rules0 [name=first]") === "FOH" &&
    await p.inputValue("#rules1 [name=second]") === "AMP");
  await click("removeRule");
  await click("removeRule");
  await p.fill("[name=q0]", "3");
  await click("apply");
  await p.waitForSelector(".stage");
  check("worker", (await p.innerText(".metrics")).includes("15 点"));
  await click("compare");
  check("compare", (await p.locator("dialog tbody tr").count()) > 1);
  await click("choose:1");
  await click("page:6");
  check("sheet", await p.locator(".sheet tbody tr").count() === 15);
  await click("phase:1");
  check("unload sheet", (await p.innerText(".sheet h2")).includes("荷降ろし"));
  await click("phase:0");
  check("sheet PDF", (await p.pdf({format:"A4"})).length > 10000);
  const [csvFile] = await Promise.all([
    p.waitForEvent("download"),
    click("order"),
  ]);
  check("CSV export", /^steps_積込_.+_v\d+\.csv$/.test(csvFile.suggestedFilename()));
  await click("page:4");
  await shot("report");
  check("report", (await p.innerText("main")).includes("UNKNOWN"));
  await click("page:2");
  await shot("master");
  await click("edit:0");
  await shot("detail");
  await click("grip");
  await click("commit");
  check("edit", !(await p.locator("dialog").isVisible()));
  await click("page:8");
  await click("save");
  await click("page:5");
  await p.waitForSelector('[data-do="open:0"]');
  check("IndexedDB", true);
  await click("open:0");
  await click("openDispatch:0");
  await click("run");
  await p.waitForSelector(".stage");
  await click("listMode");
  assert.deepEqual(await label("listMode"), ["順番別に切替"]);
  await click("unit:0");
  await p.locator('[data-do^="move:"]').first().click();
  await p.fill("dialog [name=x]", "9999");
  await p.click('[data-do^="adjust:"]');
  if (await p.locator("dialog").isVisible())
    await p.click('[data-do^="draft:"]');
  check("manual FAIL", (await p.innerText("main")).includes("条件違反"));
  await click("page:5");
  await p.click("#backupTools summary");
  const [down] = await Promise.all([
    p.waitForEvent("download"),
    click("export"),
  ]);
  p.on("dialog", (d) => d.accept());
  let upload = async (a, file) => {
    let [fc] = await Promise.all([p.waitForEvent("filechooser"), click(a)]);
    await fc.setFiles(file);
  };
  await upload("restore", await down.path());
  await click("openDispatch:0");
  await p.waitForSelector(".stage");
  check("JSON", (await p.innerText("main")).includes("条件違反"));
  await click("page:2");
  await upload("importcsv", {
    name: "x.csv",
    mimeType: "text/csv",
    buffer: Buffer.from(
      "id,name,w,d,h,g,stock\nOK,item,500,500,300,5000,1\nNG,test,-1,400,600,5000,2",
    ),
  });
  await p.waitForSelector("#preview");
  check("CSV", (await p.innerText("#preview")).includes("寸法"));
  await click("accept");
  await click("page:3");
  await upload("importcsv", {
    name: "trucks.csv", mimeType: "text/csv",
    buffer: Buffer.from("id,name,w,d,h,max,left,door,high\nV10,テスト車両,2100,5000,2200,2500.5,50,2000,2100\nV11,不正,100,5000,2000,3000,50,500,2000"),
  });
  await p.selectOption("dialog [name=massUnit]", "kg");
  check("vehicle preview", (await p.innerText("#preview")).includes("2500.5") &&
    (await p.innerText("#preview")).includes("寸法"));
  await click("accept");
  check("vehicle import", (await p.innerText("#sheet")).includes("テスト車両") &&
    !(await p.innerText("#sheet")).includes("V11"));
  await click("edit:0");
  check("vehicle", await p.locator("dialog svg").count());
  await click("close");
  await click("page:2");
  await click("edit:0");
  await p.fill("dialog [name=stock]", "300");
  await click("commit");
  await click("catalogSave");
  await click("approve");
  await p.waitForSelector("output:has-text('保有マスターを保存')");
  await click("catalogImport");
  await click("approve");
  await p.waitForSelector("output:has-text('取り込みました')");
  await click("page:8");
  await click("page:1");
  await p.fill("[name=q0]", "260");
  await p.fill("[name=budget]", "60");
  await p.evaluate(() => {
    document.querySelector("[data-do=apply]").click();
    const observer = new MutationObserver(() => {
      observer.disconnect();
      document.querySelector("[data-do=stop]").click();
    });
    observer.observe(document.querySelector("#progress"), { childList: true });
  });
  await p.waitForSelector(".stage");
  check("cancel", (await p.innerText("main")).includes("未積載"));
  await click("page:4");
  check("partial kept", (await p.innerText("main")).includes("cancelled"));
  await click("page:5");
  await click("sample");
  await click("openDispatch:0");
  await p.waitForSelector(".stage");
  await p.setViewportSize({ width: 390, height: 844 });
  await shot("mobile");
  check(
    "mobile width",
    await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
  );
  await click("view:2");
  check("side", await p.locator("#scene svg").count());
  await click("view:3");
  check("rear", await p.locator("#scene svg").count());
  await click("page:5");
  await click("open:0");
  await click("page:2");
  await click("catalogRevise");
  await click("edit:0");
  check("independent catalog", (await p.inputValue("dialog [name=stock]")) === "300");
  await click("close");
  await click("page:8");
  await click("page:10");
  check("snapshot", (await p.getAttribute("[name=qty0]", "max")) === "12");
  await click("page:1");
  await click("new");
  await click("apply");
  await p.waitForSelector(".error");
  check("empty", (await p.innerText("main")).includes("機材を選択"));
  check("external requests = 0", outside.length === 0);
  check("page errors = 0", errors.length === 0);
  const plain = await browser.newPage();
  await plain.addInitScript(() => {
    const get = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (kind, ...opts) {
      return kind.startsWith("webgl") ? null : get.call(this, kind, ...opts);
    };
  });
  await plain.goto("http://127.0.0.1:8766/" + "?office=1");
  await plain.click('[data-do="openDispatch:0"]');
  await plain.waitForSelector("#scene svg", { timeout: 4500 });
  check("WebGL fallback", await plain.locator(".list").count());
  console.log(browser.version());
} finally {
  await browser.close();
}
