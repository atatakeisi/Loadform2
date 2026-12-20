// アカウント登録なしで Mac 内だけでマスター⇔子機連携を試すためのローカル中継サーバー
// 起動: node relay/local-dev.mjs  (URL: http://127.0.0.1:8787)
import http from "node:http";
import crypto from "node:crypto";

const PORT = 8787;
const sessions = new Map();
const eventsMap = new Map();

const CORS = {
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Methods": "GET, POST, OPTIONS",
  "Access-Control-Allow-Headers": "Content-Type",
};

function nowJst() {
  const now = new Date();
  const jst = new Date(now.getTime() + 9 * 60 * 60 * 1000);
  const y = jst.getUTCFullYear();
  const m = String(jst.getUTCMonth() + 1).padStart(2, "0");
  const d = String(jst.getUTCDate()).padStart(2, "0");
  const hh = String(jst.getUTCHours()).padStart(2, "0");
  const mm = String(jst.getUTCMinutes()).padStart(2, "0");
  const ss = String(jst.getUTCSeconds()).padStart(2, "0");
  return {
    ms: now.getTime(),
    date: `${y}-${m}-${d}`,
    iso: `${y}-${m}-${d}T${hh}:${mm}:${ss}+09:00`,
  };
}

function sendJson(res, status, obj) {
  res.writeHead(status, { "Content-Type": "application/json; charset=utf-8", ...CORS });
  res.end(JSON.stringify(obj));
}

function readBody(req) {
  return new Promise((resolve, reject) => {
    let data = "";
    req.on("data", (c) => (data += c));
    req.on("end", () => resolve(data));
    req.on("error", reject);
  });
}

const server = http.createServer(async (req, res) => {
  if (req.method === "OPTIONS") {
    res.writeHead(204, CORS);
    res.end();
    return;
  }
  const url = new URL(req.url, `http://127.0.0.1:${PORT}`);
  const path = url.pathname.replace(/\/+$/, "");

  if (req.method === "POST" && path === "/api/sessions") {
    try {
      const body = JSON.parse(await readBody(req));
      const now = nowJst();
      const validUntilMs = Date.parse(body.valid_until || "");
      const expiresMs = Number.isFinite(validUntilMs)
        ? validUntilMs
        : now.ms + 29 * 60 * 60 * 1000;
      const token = crypto.randomBytes(16).toString("hex");
      const record = {
        token,
        created_at: now.iso,
        valid_until: new Date(expiresMs).toISOString(),
        valid_until_ms: expiresMs,
        case_snapshot: body.case_snapshot,
      };
      sessions.set(token, record);
      eventsMap.set(token, []);
      sendJson(res, 200, { token, valid_until: record.valid_until, server_date_jst: now.date });
    } catch {
      sendJson(res, 400, { error: "JSON 不正" });
    }
    return;
  }

  const sm = path.match(/^\/api\/sessions\/([a-f0-9]{16,64})$/);
  if (req.method === "GET" && sm) {
    const token = sm[1];
    const record = sessions.get(token);
    if (!record) return sendJson(res, 410, { error: "セッションが見つかりません" });
    const now = nowJst();
    if (now.ms > record.valid_until_ms) {
      return sendJson(res, 410, {
        error: "この現場リンクは有効期限を過ぎたため無効になりました",
        expired: true,
        valid_until: record.valid_until,
        server_date_jst: now.date,
      });
    }
    return sendJson(res, 200, {
      token,
      valid_until: record.valid_until,
      server_date_jst: now.date,
      server_now_jst: now.iso,
      case_snapshot: record.case_snapshot,
      events: eventsMap.get(token) || [],
    });
  }

  const em = path.match(/^\/api\/sessions\/([a-f0-9]{16,64})\/events$/);
  if (em) {
    const token = em[1];
    const record = sessions.get(token);
    if (!record) return sendJson(res, 410, { error: "セッションが見つかりません" });
    const now = nowJst();
    if (req.method === "GET") {
      return sendJson(res, 200, {
        server_now_jst: now.iso,
        valid_until: record.valid_until,
        expired: now.ms > record.valid_until_ms,
        events: eventsMap.get(token) || [],
      });
    }
    if (req.method === "POST") {
      if (now.ms > record.valid_until_ms) {
        return sendJson(res, 410, { error: "有効期限切れのため送信できません" });
      }
      try {
        const ev = JSON.parse(await readBody(req));
        const list = eventsMap.get(token) || [];
        list.push({ ...ev, server_ts: now.iso });
        eventsMap.set(token, list);
        return sendJson(res, 200, { ok: true, count: list.length, server_ts: now.iso });
      } catch {
        return sendJson(res, 400, { error: "イベント JSON 不正" });
      }
    }
  }

  sendJson(res, 404, { error: "Not Found" });
});

server.listen(PORT, "127.0.0.1", () => {
  console.log(`Loadform 2 local relay listening on http://127.0.0.1:${PORT}`);
});
