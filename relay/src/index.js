// Loadform 2 軽量中継サーバー (Cloudflare Workers + KV 無料枠対応)
// 役割:
//   1. マスターから案件 JSON と有効期限を受け取り、推測不能なトークン URL を発行
//   2. 現場子機 (iPad/スマホ) へサーバー時刻 (JST) で期限判定したうえで読み取り専用 JSON を配信
//   3. 現場の車番確認・機材チェックイベントを追記保存し、マスターへ返す

const CORS = {
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Methods": "GET, POST, OPTIONS",
  "Access-Control-Allow-Headers": "Content-Type",
};

function jsonRes(body, status = 200) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json; charset=utf-8", ...CORS },
  });
}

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

function randomToken() {
  const bytes = new Uint8Array(16);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

export default {
  async fetch(request, env) {
    if (request.method === "OPTIONS") {
      return new Response(null, { status: 204, headers: CORS });
    }
    const url = new URL(request.url);
    const path = url.pathname.replace(/\/+$/, "");
    const kv = env.LOADFORM_SESSIONS;
    if (!kv) {
      return jsonRes({ error: "KV namespace LOADFORM_SESSIONS is not bound" }, 500);
    }

    // 1. マスターからセッション発行
    if (request.method === "POST" && path === "/api/sessions") {
      let body;
      try {
        body = await request.json();
      } catch {
        return jsonRes({ error: "JSON の形式が不正です" }, 400);
      }
      if (!body || typeof body.case_snapshot !== "object") {
        return jsonRes({ error: "case_snapshot が必要です" }, 400);
      }
      const now = nowJst();
      const validUntilMs = Date.parse(body.valid_until || "");
      const expiresMs = Number.isFinite(validUntilMs)
        ? validUntilMs
        : now.ms + 29 * 60 * 60 * 1000;
      const ttlSeconds = Math.max(
        300,
        Math.min(14 * 24 * 3600, Math.ceil((expiresMs - now.ms) / 1000) + 7 * 24 * 3600)
      );
      const token = randomToken();
      const record = {
        token,
        created_at: now.iso,
        valid_until: new Date(expiresMs).toISOString(),
        valid_until_ms: expiresMs,
        case_snapshot: body.case_snapshot,
      };
      await kv.put(`session:${token}`, JSON.stringify(record), {
        expirationTtl: ttlSeconds,
      });
      await kv.put(`events:${token}`, JSON.stringify([]), {
        expirationTtl: ttlSeconds,
      });
      return jsonRes({
        token,
        valid_until: record.valid_until,
        server_date_jst: now.date,
      });
    }

    // 2. 子機からセッション取得（サーバー時刻 JST で期限判定）
    const sessionMatch = path.match(/^\/api\/sessions\/([a-f0-9]{16,64})$/);
    if (request.method === "GET" && sessionMatch) {
      const token = sessionMatch[1];
      const raw = await kv.get(`session:${token}`);
      if (!raw) {
        return jsonRes({ error: "セッションが見つからないか期限切れです" }, 410);
      }
      const record = JSON.parse(raw);
      const now = nowJst();
      if (now.ms > record.valid_until_ms) {
        return jsonRes(
          {
            error: "この現場リンクは有効期限を過ぎたため無効になりました",
            expired: true,
            valid_until: record.valid_until,
            server_date_jst: now.date,
          },
          410
        );
      }
      const evRaw = await kv.get(`events:${token}`);
      const events = evRaw ? JSON.parse(evRaw) : [];
      return jsonRes({
        token,
        valid_until: record.valid_until,
        server_date_jst: now.date,
        server_now_jst: now.iso,
        case_snapshot: record.case_snapshot,
        events,
      });
    }

    // 3. 子機からチェックイベント送信 / マスターからイベント一覧取得
    const eventsMatch = path.match(/^\/api\/sessions\/([a-f0-9]{16,64})\/events$/);
    if (eventsMatch) {
      const token = eventsMatch[1];
      const raw = await kv.get(`session:${token}`);
      if (!raw) {
        return jsonRes({ error: "セッションが見つかりません" }, 410);
      }
      const record = JSON.parse(raw);
      const now = nowJst();
      if (request.method === "GET") {
        const evRaw = await kv.get(`events:${token}`);
        return jsonRes({
          server_now_jst: now.iso,
          valid_until: record.valid_until,
          expired: now.ms > record.valid_until_ms,
          events: evRaw ? JSON.parse(evRaw) : [],
        });
      }
      if (request.method === "POST") {
        if (now.ms > record.valid_until_ms) {
          return jsonRes({ error: "有効期限切れのため送信できません" }, 410);
        }
        let ev;
        try {
          ev = await request.json();
        } catch {
          return jsonRes({ error: "イベント JSON 不正" }, 400);
        }
        const evRaw = await kv.get(`events:${token}`);
        const events = evRaw ? JSON.parse(evRaw) : [];
        const stored = {
          ...ev,
          server_ts: now.iso,
        };
        events.push(stored);
        if (events.length > 2000) {
          events.splice(0, events.length - 2000);
        }
        const ttlSeconds = Math.max(
          300,
          Math.min(14 * 24 * 3600, Math.ceil((record.valid_until_ms - now.ms) / 1000) + 7 * 24 * 3600)
        );
        await kv.put(`events:${token}`, JSON.stringify(events), {
          expirationTtl: ttlSeconds,
        });
        return jsonRes({ ok: true, count: events.length, server_ts: now.iso });
      }
    }

    return jsonRes({ error: "Not Found" }, 404);
  },
};
