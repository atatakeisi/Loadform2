// Shared by the Worker and the loopback-only Node server.
const validId = (v) => typeof v === "string" && /^[0-9a-f]{32}$/.test(v);
const DAY = 86_400_000;
export const MAX_BYTES = 4_000_000;
export const randomId = () =>
  Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) =>
    b.toString(16).padStart(2, "0"),
  ).join("");
const jst = (ms) => new Date(ms + 9 * 3600000).toISOString().slice(0, 19) + "+09:00";
const fail = (status, message) => {
  throw Object.assign(new Error(message), { status });
};
function check(ok, message = "入力データが不正です") {
  if (!ok) fail(400, message);
}
const equal = (a, b) => {
  if (!a || !b || a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i++) diff |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return diff === 0;
};
export function expiry(value, now) {
  const ms = typeof value === "string" ? Date.parse(value) : NaN;
  check(
    typeof value === "string" &&
      Number.isFinite(ms) &&
      jst(ms) === value &&
      ms > now &&
      ms <= now + 366 * DAY,
    "期限は現在より後、366日以内の実在する日時を YYYY-MM-DDTHH:mm:ss+09:00 で指定してください",
  );
  return ms;
}
function targets(s) {
  check(s?.schema === 1 && validId(s.case_id) && Number.isSafeInteger(s.version) && s.version > 0);
  check(
    Array.isArray(s.dispatches) &&
      s.dispatches.length >= 1 &&
      s.dispatches.length <= 10 &&
      Array.isArray(s.trucks) &&
      s.trucks.length <= 300 &&
      Array.isArray(s.units) &&
      s.units.length <= 300,
  );
  const stock = new Map(s.units.map((u) => [u?.id, u?.stock]));
  check(
    stock.size === s.units.length &&
      s.units.every(
        (u) =>
          typeof u?.id === "string" &&
          /^[A-Za-z0-9_-]{1,40}$/.test(u.id) &&
          Number.isSafeInteger(u.stock) &&
          u.stock >= 0,
      ),
  );
  check(Number.isInteger(s.active_dispatch) && s.dispatches[s.active_dispatch]);
  const result = {};
  const plates = new Set();
  for (const d of s.dispatches) {
    check(typeof d?.vehicle === "string" && d.vehicle.length <= 40);
    const truck = s.trucks.find((t) => t?.id === d.vehicle);
    const fallback = typeof truck?.plate === "string" && truck.plate.trim();
    const plate = d.plate ?? (fallback || truck?.plates?.[0]);
    check(
      truck && validId(d?.id) &&
        !result[d.id] &&
        typeof plate === "string" &&
        plate.trim() &&
        plate.length <= 40 &&
        !plates.has(plate.replace(/\s/g, "")) &&
        d.q &&
        typeof d.q === "object" &&
        !Array.isArray(d.q) &&
        Object.keys(d.q).every((k) => stock.has(k)),
    );
    plates.add(plate.replace(/\s/g, ""));
    if (s.dispatches[s.active_dispatch] === d) {
      check(s.vehicle === d.vehicle && s.units.every((u) => u.q === (d.q[u.id] ?? 0)));
    }
    const keys = [];
    for (const { id } of s.units) {
      const q = d.q[id] ?? 0;
      check(Number.isInteger(q) && q >= 0 && q <= stock.get(id) && keys.length + q <= 300);
      stock.set(id, stock.get(id) - q);
      for (let i = 1; i <= q; i++) keys.push(id + "-" + i);
    }
    check(Array.isArray(d.choices) && Number.isInteger(d.selected));
    const choice = d.choices[d.selected];
    const all = (seq) =>
      Array.isArray(seq) &&
      seq.length === keys.length &&
      new Set(seq).size === keys.length &&
      seq.every((i) => Number.isInteger(i) && i >= 0 && i < keys.length);
    check(
      keys.length &&
        choice?.report?.hard === true &&
        Array.isArray(choice.report.missing) &&
        choice.report.missing.length === 0 &&
        all(choice.plan?.boxes?.map?.((box) => box?.i)) &&
        all(choice.plan?.order?.[0]) &&
        all(choice.plan?.order?.[1]),
      "全号車の車番と全数配置を確認してください",
    );
    result[d.id] = { vehicle: d.vehicle, plate: plate.trim(), keys };
  }
  if (s.venue_layout !== undefined && s.venue_layout !== null) {
    const vl = s.venue_layout;
    check(vl && typeof vl === "object" && !Array.isArray(vl), "会場見取り図の形式が不正です");
    const bg = vl.bg_image ?? "";
    check(
      typeof bg === "string" &&
        (bg === "" ||
          (bg.length <= 1_200_000 &&
            /^data:image\/(jpeg|png|webp);base64,[A-Za-z0-9+/]+=*$/.test(bg))),
      "会場図面画像の形式またはサイズを確認してください",
    );
  }
  return result;
}
async function readBody(request, max) {
  if (Number(request.headers.get("content-length")) > max) fail(413, "送信サイズ超過");
  check(request.headers.get("content-type")?.split(";")[0] === "application/json" && request.body);
  const reader = request.body.getReader(),
    decoder = new TextDecoder();
  let text = "",
    n = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    n += value.length;
    if (n > max) {
      await reader.cancel();
      fail(413, "送信サイズ超過");
    }
    text += decoder.decode(value, { stream: true });
  }
  try {
    return JSON.parse(text + decoder.decode());
  } catch {
    fail(400, "JSON 形式が不正です");
  }
}
export function json(body, status = 200) {
  return Response.json(body, {
    status,
    headers: { "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff" },
  });
}
export function errorResponse(err) {
  return err.status
    ? json({ error: err.message }, err.status)
    : json({ error: "中継処理に失敗しました" }, 500);
}
// run(id, operation) is a per-session adapter. Only the gateway can create sessions.
export async function gateway(request, { origins, publishKey, limit, run }) {
  const origin = request.headers.get("Origin");
  if (origin && !origins.includes(origin))
    return json({ error: "許可されていない送信元です" }, 403);
  const { pathname } = new URL(request.url);
  const issue = pathname === "/api/sessions" && request.method === "POST";
  const match = pathname.match(/^\/api\/sessions\/([a-f0-9]{32})(\/events|\/monitor|\/update)?$/);
  const isUpdate = match?.[2] === "/update";
  const privileged = issue || isUpdate;
  const preflight = request.method === "OPTIONS";
  let res;
  try {
    if (preflight) res = new Response(null, { status: 204 });
    else {
      if (!issue && !match) fail(404, "リンクを確認してください");
      if (!(await limit(privileged))) fail(429, "時間を置いて再試行してください");
      const key = request.headers.get("Authorization")?.match(/^Bearer ([!-~]{32,256})$/)?.[1];
      if (!key || (privileged && !equal(publishKey, key))) fail(401, "認証に失敗しました");
      const id = issue ? randomId() : match[1];
      if (issue) {
        const body = await readBody(request, MAX_BYTES);
        const until = expiry(body?.valid_until, Date.now());
        const snapshot = body?.case_snapshot;
        const trucks = targets(snapshot);
        const session = {
          id,
          until,
          version: snapshot.version,
          case_id: snapshot.case_id,
          trucks,
          field: randomId(),
          monitor: randomId(),
        };
        res = await run(id, { kind: "create", session, snapshot });
      } else if (isUpdate) {
        if (request.method !== "POST") fail(405, "操作が不正です");
        const body = await readBody(request, MAX_BYTES);
        const until = expiry(body?.valid_until, Date.now());
        const snapshot = body?.case_snapshot;
        const trucks = targets(snapshot);
        res = await run(id, { kind: "update", until, trucks, snapshot });
      } else {
        const kind = match[2] === "/monitor" ? "monitor" : match[2] ? "events" : "open";
        if (request.method !== "GET" && !(kind === "events" && request.method === "POST"))
          fail(405, "操作が不正です");
        const event = request.method === "POST" ? await readBody(request, 4096) : undefined;
        res = await run(id, {
          kind,
          key,
          event,
          revision: request.headers.get("X-Revision"),
          edition: request.headers.get("X-Edition"),
        });
      }
    }
  } catch (err) {
    res = errorResponse(err);
  }
  const headers = new Headers(res.headers);
  headers.set("Vary", "Origin");
  if (origin) headers.set("Access-Control-Allow-Origin", origin);
  headers.set("Access-Control-Allow-Methods", "GET, POST, OPTIONS");
  headers.set("Access-Control-Allow-Headers", "Content-Type, Authorization, X-Revision, X-Edition");
  headers.set("Access-Control-Max-Age", "86400");
  return new Response(res.body, { status: res.status, headers });
}

// sql returns an iterable of rows. Call inside one synchronous SQLite transaction.
export function transact(sql, op, now = Date.now()) {
  const one = (...args) => Array.from(sql(...args))[0];
  if (op.kind === "create") {
    const s = { ...op.session, edition: 1, updated_at: jst(now) };
    sql("CREATE TABLE session (meta TEXT NOT NULL, snapshot TEXT NOT NULL)");
    sql(
      "CREATE TABLE events (seq INTEGER PRIMARY KEY, id TEXT UNIQUE, slot TEXT, gate TEXT, data TEXT NOT NULL)",
    );
    sql("CREATE INDEX gates ON events(gate)");
    sql("CREATE INDEX slots ON events(slot,seq)");
    sql("INSERT INTO session VALUES(?,?)", JSON.stringify(s), JSON.stringify(op.snapshot));
    return json({
      token: s.id,
      field_code: s.field,
      monitor_key: s.monitor,
      valid_until: jst(s.until),
      edition: s.edition,
      updated_at: s.updated_at,
    });
  }
  if (!one("SELECT 1 FROM sqlite_master WHERE type='table' AND name='session'"))
    fail(410, "リンクは無効です");
  const s = JSON.parse(one("SELECT meta FROM session").meta);
  const edition = s.edition ?? 1;
  const updated_at = s.updated_at ?? "";
  if (op.kind === "update") {
    if (now >= s.until) fail(410, "現場リンクの期限が切れました");
    check(op.snapshot?.case_id === s.case_id, "別の案件では同じ現場リンクを更新できません");
    const next = {
      ...s,
      edition: edition + 1,
      version: op.snapshot.version,
      until: op.until,
      trucks: op.trucks,
      updated_at: jst(now),
    };
    sql("UPDATE session SET meta=?, snapshot=?", JSON.stringify(next), JSON.stringify(op.snapshot));
    sql("DELETE FROM events");
    return json({
      token: next.id,
      edition: next.edition,
      updated_at: next.updated_at,
      valid_until: jst(next.until),
    });
  }
  if (!equal(op.kind === "monitor" ? s.monitor : s.field, op.key))
    fail(401, "確認コードが一致しません");
  if (now >= s.until) fail(410, "現場リンクの期限が切れました");
  if (op.event !== undefined) {
    const ev = op.event;
    check(
      ev.edition === undefined || ev.edition === edition,
      "計画が新しい版に更新されました。「最新を確認」を押してください",
    );
    check(
      validId(ev?.event_id) &&
        validId(ev.gate_id) &&
        ev.session_id === s.id &&
        ev.case_id === s.case_id &&
        ev.case_version === s.version &&
        validId(ev.dispatch_id),
    );
    const d = s.trucks[ev.dispatch_id];
    check(
      d &&
        ev.vehicle_id === d.vehicle &&
        typeof ev.staff_name === "string" &&
        ev.staff_name.trim() &&
        [...ev.staff_name].length <= 80,
    );
    const old = one("SELECT seq FROM events WHERE id=?", ev.event_id);
    if (old) return json({ ok: true, seq: old.seq });
    const prefix = ev.dispatch_id + ":";
    let slot;
    if (ev.type === "plate_verified") {
      check(
        ev.plate_full === d.plate && !one("SELECT 1 FROM events WHERE gate=?", ev.gate_id),
        "車番を再確認してください",
      );
      slot = prefix + "plate";
    } else {
      const gate = one(
        "SELECT data FROM events WHERE gate=? AND slot=?",
        ev.gate_id,
        prefix + "plate",
      );
      check(gate && JSON.parse(gate.data).staff_name === ev.staff_name, "車番を再確認してください");
      check(ev.phase === 0 || ev.phase === 1);
      const group = prefix + ev.phase + ":";
      if (ev.type === "item_check") {
        check(
          Number.isInteger(ev.item_index) &&
            typeof ev.item_key === "string" &&
            d.keys[ev.item_index] === ev.item_key &&
            typeof ev.checked === "boolean",
        );
        slot = group + ev.item_index;
      } else {
        check(ev.type === "phase_completed" && ev.total_items === d.keys.length);
        const latest = sql(
          "SELECT data FROM events WHERE seq IN (SELECT MAX(seq) FROM events WHERE slot LIKE ? GROUP BY slot)",
          group + "%",
        );
        const count = Array.from(latest, (r) => JSON.parse(r.data)).filter(
          (e) => e.type === "item_check" && e.checked === true,
        ).length;
        if (count !== d.keys.length) fail(409, "未確認の機材が残っています");
        slot = group + "done";
      }
    }
    // Never disclose a device's verification credential to another viewer.
    const {
      gate_id,
      event_id,
      session_id,
      case_id,
      case_version,
      dispatch_id,
      vehicle_id,
      staff_name,
      type,
    } = ev;
    const visible = {
      event_id,
      session_id,
      case_id,
      case_version,
      dispatch_id,
      vehicle_id,
      staff_name,
      type,
      server_ts: jst(now),
    };
    if (type === "plate_verified")
      Object.assign(visible, { plate_full: d.plate, with_photo: ev.with_photo === true });
    else if (type === "item_check")
      Object.assign(visible, {
        phase: ev.phase,
        item_index: ev.item_index,
        item_key: ev.item_key,
        checked: ev.checked,
      });
    else Object.assign(visible, { phase: ev.phase, total_items: d.keys.length });
    const { seq } = one(
      "INSERT INTO events(id,slot,gate,data) VALUES(?,?,?,?) RETURNING seq",
      ev.event_id,
      slot,
      ev.type === "plate_verified" ? gate_id : null,
      JSON.stringify(visible),
    );
    return json({ ok: true, seq });
  }
  const revision = one("SELECT COALESCE(MAX(seq),0) AS revision FROM events").revision;
  const editionChanged =
    op.edition != null && op.edition !== "" && op.edition !== String(edition);
  const result = {
    revision,
    edition,
    updated_at,
    server_now_jst: jst(now),
    server_date_jst: jst(now).slice(0, 10),
    valid_until: jst(s.until),
    remaining_ms: s.until - now,
  };
  if (op.kind === "open" || editionChanged)
    result.case_snapshot = JSON.parse(one("SELECT snapshot FROM session").snapshot);
  if (op.kind === "open" || editionChanged || op.revision !== String(revision)) {
    const latest = sql(
      "SELECT seq,data FROM events WHERE seq IN (SELECT MAX(seq) FROM events GROUP BY slot) ORDER BY seq",
    );
    result.events = Array.from(latest, (row) => ({ ...JSON.parse(row.data), seq: row.seq }));
  }
  return json(result);
}
