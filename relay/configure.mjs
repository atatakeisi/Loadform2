import { readFile, writeFile } from "node:fs/promises";

const arg = process.argv[2];
if (
  process.argv.length !== 3 ||
  (arg !== "--disable" &&
    (!/^https:\/\/[a-z0-9.-]+(?::\d+)?$/.test(arg) ||
      !URL.canParse(arg) ||
      new URL(arg).origin !== arg))
) {
  throw Error("中継先の HTTPS オリジン（末尾の / なし）か --disable を指定してください");
}
const origin = arg === "--disable" ? "" : arg;
const rule = /connect-src 'self' ipc:(?: https:\/\/[a-z0-9.:-]+)?;/g;
const meta = /name="relay-origin" content="[^"]*"/g;

// Validate both files before modifying either of them.
const files = await Promise.all(
  ["docs/index.html", "master/tauri.conf.json"].map(async (file) => {
    const url = new URL("../" + file, import.meta.url);
    const text = await readFile(url, "utf8");
    if (
      text.match(rule)?.length !== 1 ||
      (file.endsWith(".html") && text.match(meta)?.length !== 1)
    )
      throw Error("中継先と CSP の設定を確認してください " + file);
    const result = text
      .replace(rule, "connect-src 'self' ipc:" + (origin ? " " + origin : "") + ";")
      .replace(meta, 'name="relay-origin" content="' + origin + '"');
    return { url, text, result };
  }),
);
for (const { url, text, result } of files) {
  if (text !== result) await writeFile(url, result);
}
console.log("中継先", origin || "無効");
