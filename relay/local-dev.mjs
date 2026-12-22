// Node 22.18+; identical API, only in-memory SQLite and a loopback origin.
import http from "node:http";
import { DatabaseSync } from "node:sqlite";
import { readFile } from "node:fs/promises";
import { Readable } from "node:stream";
import { gateway, randomId, transact } from "./src/service.mjs";

export function localService(publishKey, origin) {
  const sessions = new Map(),
    rates = new Map();
  return {
    origins: [origin],
    publishKey,
    limit(issue) {
      const minute = Math.floor(Date.now() / 60000);
      const rate = rates.get(issue);
      const count = rate?.minute === minute ? rate.count + 1 : 1;
      rates.set(issue, { minute, count });
      return count <= (issue ? 10 : 600);
    },
    run(id, op) {
      if (op.kind === "create" && !sessions.has(id)) {
        const db = new DatabaseSync(":memory:");
        const entry = { db, until: op.session.until };
        sessions.set(id, entry);
        const expire = () => {
          const delay = entry.until - Date.now();
          if (delay > 0) setTimeout(expire, Math.min(delay, 86400000)).unref();
          else {
            db.close();
            sessions.delete(id);
          }
        };
        expire();
      }
      const entry = sessions.get(id);
      if (!entry) return Response.json({ error: "リンクは無効です" }, { status: 410 });
      const { db } = entry;
      db.exec("BEGIN");
      try {
        const res = transact((sql, ...args) => db.prepare(sql).all(...args), op);
        db.exec("COMMIT");
        if (op.kind === "update" && res.status === 200) entry.until = op.until;
        return res;
      } catch (e) {
        db.exec("ROLLBACK");
        throw e;
      }
    },
  };
}

export function makeLocalServer(secret) {
  let service;
  const types = {
    html: "text/html; charset=utf-8",
    js: "text/javascript",
    css: "text/css",
    wasm: "application/wasm",
    svg: "image/svg+xml",
    png: "image/png",
  };
  return http.createServer(async (req, res) => {
    const host = "127.0.0.1:" + req.socket.localPort;
    const origin = "http://" + host;
    service ??= localService(secret, origin);
    try {
      if (req.headers.host !== host) {
        res.writeHead(403).end();
        return;
      }
      const url = new URL(req.url, origin);
      if (url.pathname.startsWith("/api/")) {
        const init = { method: req.method, headers: req.headers };
        if (req.method === "POST")
          Object.assign(init, { body: Readable.toWeb(req), duplex: "half" });
        const response = await gateway(new Request(url, init), service);
        res.writeHead(response.status, Object.fromEntries(response.headers));
        res.end(Buffer.from(await response.arrayBuffer()));
        return;
      }
      const file = url.pathname === "/" ? "index.html" : url.pathname.slice(1);
      if (!/^(pkg\/)?[\w-]+\.(html|css|js|wasm|png|svg)$/.test(file)) {
        res.writeHead(404).end();
        return;
      }
      let data = await readFile(new URL("../docs/" + file, import.meta.url));
      if (file === "index.html")
        data = data
          .toString()
          .replace(
            /name="relay-origin" content="[^"]*"/,
            'name="relay-origin" content="' + origin + '"',
          );
      res.writeHead(200, {
        "Content-Type": types[file.split(".").at(-1)],
        "Cache-Control": "no-store",
      });
      res.end(data);
    } catch {
      res.writeHead(400).end();
    }
  });
}
if (import.meta.main) {
  const secret = randomId();
  const server = makeLocalServer(secret);
  server.once("error", (err) => {
    if (err.code !== "EADDRINUSE") throw err;
    server.listen(0, "127.0.0.1");
  });
  server.once("listening", () =>
    console.log(
      "ローカル試験用 http://127.0.0.1:" + server.address().port + "\n発行キー " + secret,
    ),
  );
  server.listen(8787, "127.0.0.1");
}
