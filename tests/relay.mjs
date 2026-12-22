import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { localService } from "../relay/local-dev.mjs";
import { gateway, randomId, expiry } from "../relay/src/service.mjs";

const origin = "http://127.0.0.1:8787";
const snapshot = JSON.parse(await readFile(new URL("../docs/sample.json", import.meta.url)));
snapshot.case_id = randomId();
snapshot.dispatches[0].plate = "傭車 42-42";
const key = randomId();
const service = localService(key, origin);
const jst = (ms) => new Date(ms + 32400000).toISOString().slice(0, 19) + "+09:00";
const now = Date.now();
const until = jst(now + 30 * 86400000);
const payload = { master_protocol:1, case_snapshot: snapshot, valid_until: until };
for (const invalid of [
  jst(now - 1000),
  jst(now + 367 * 86400000),
  "2027-02-30T01:00:00+09:00",
  until.slice(0, -6),
  "",
  null,
]) {
  assert.throws(() => expiry(invalid, now));
}
assert.equal(expiry(until, now), Date.parse(until));
export async function checkRelay(serve, publishKey, allowedOrigin) {
  async function call(path, token, status, body, from = allowedOrigin, extraHeaders = {}) {
    const req = new Request("https://relay.invalid/api/sessions" + path, {
      method: body ? "POST" : "GET",
      headers: {
        Origin: from,
        "Content-Type": "application/json",
        Authorization: "Bearer " + token,
        ...extraHeaders,
      },
      body: body ? JSON.stringify(body) : undefined,
    });
    const r = await serve(req);
    const data = await r.json();
    assert.equal(r.status, status, JSON.stringify(data.error));
    if (from === allowedOrigin) assert.equal(r.headers.get("access-control-allow-origin"), from);
    else assert.equal(r.headers.has("access-control-allow-origin"), false);
    return data;
  }
  const preflight = await serve(
    new Request("https://relay.invalid/api/sessions", {
      method: "OPTIONS",
      headers: {
        Origin: allowedOrigin,
        "Access-Control-Request-Method": "POST",
        "Access-Control-Request-Headers": "authorization,content-type",
      },
    }),
  );
  assert.equal(preflight.status, 204);
  assert.equal(preflight.headers.get("access-control-allow-origin"), allowedOrigin);
  assert.match(preflight.headers.get("access-control-allow-headers"), /Authorization/);
  assert.match(preflight.headers.get("access-control-allow-headers"), /X-Edition/);
  assert.equal(preflight.headers.get("access-control-max-age"), "86400");
  await call("", publishKey, 403, payload, "https://untrusted.invalid");
  await call("", randomId(), 401, payload);
  await call("", publishKey, 400, { ...payload, valid_until: "wrong" });
  const duplicate = structuredClone(payload);
  duplicate.case_snapshot.dispatches[1].plate = "傭車　42-42";
  await call("", publishKey, 400, duplicate);
  const partial = structuredClone(payload);
  partial.case_snapshot.dispatches[1].choices[0].report.missing = [0];
  await call("", publishKey, 400, partial);
  const badSvg = structuredClone(payload);
  badSvg.case_snapshot.venue_layout = { bg_image: "data:image/svg+xml;base64,PHN2Zz4=" };
  await call("", publishKey, 400, badSvg);
  const {
    token,
    field_code: code,
    monitor_key: monitor, owner,
  } = await call("", publishKey, 200, payload);
  const path = "/" + token;
  await call(path, monitor, 401);
  await call(path + "/monitor", code, 401);
  const first = await call(path, code, 200);
  assert.equal(first.case_snapshot.name, snapshot.name);
  assert.deepEqual(first.events, []);
  assert.equal(first.valid_until, until);
  const [d1, d2] = snapshot.dispatches;
  function gate(d) {
    return {
      event_id: randomId(),
      session_id: token,
      case_id: snapshot.case_id,
      case_version: snapshot.version,
      gate_id: randomId(),
      type: "plate_verified",
      staff_name: "担当A",
      dispatch_id: d.id,
      vehicle_id: d.vehicle,
      plate_full: d.plate,
    };
  }
  const a = gate(d1),
    b = gate(d2);
  const item = (i, base = a) => ({
    ...base,
    event_id: randomId(),
    type: "item_check",
    phase: 0,
    item_index: i,
    item_key: base === a ? "SP-" + (i + 1) : "CB-" + (i + 1),
    checked: true,
  });
  const post = (ev, status = 200) => call(path + "/events", code, status, ev);
  await post(item(0), 400);
  await post({ ...a, event_id: [a.event_id] }, 400);
  await post({ ...a, plate_full: "different" }, 400);
  await post(a);
  await post({ ...item(0, b), gate_id: a.gate_id }, 400);
  await post({ ...item(0), item_key: "CB-1" }, 400);
  await post({ ...item(1), case_version: 9 }, 400);
  await post(
    { ...a, event_id: randomId(), type: "phase_completed", phase: 0, total_items: 16 },
    409,
  );
  await post(b);
  const both = [item(0), item(1), item(0, b)];
  const result = await Promise.all(both.map((ev) => post(ev)));
  assert.equal(new Set(result.map((r) => r.seq)).size, 3);
  assert.equal((await post(both[0])).seq, result[0].seq);
  const latest = await call(path + "/monitor", monitor, 200);
  assert.equal(latest.revision, 5);
  assert.equal(latest.events.filter((e) => e.type === "item_check").length, 3);
  assert(!JSON.stringify(latest).includes(a.gate_id));
  const keys = snapshot.units.flatMap((u) =>
    Array.from({ length: d1.q[u.id] }, (_, i) => u.id + "-" + (i + 1)),
  );
  for (let i = 2; i < 16; i++) await post({ ...item(i), item_key: keys[i] });
  await post({ ...a, event_id: randomId(), type: "phase_completed", phase: 0, total_items: 16 });
  await post({ ...item(1), checked: false });
  const feed = await call(path + "/events", code, 200);
  assert.equal(feed.events.at(-1).checked, false);
  assert.equal(feed.revision, 21);
  await post(
    { ...a, event_id: randomId(), type: "phase_completed", phase: 0, total_items: 16 },
    409,
  );
  // In-place edition update on the same URL / field_code.
  assert.equal(first.edition, 1);
  const wrongCase = structuredClone(payload);
  wrongCase.case_snapshot.case_id = randomId();
  await call(path + "/update", code, 401, payload);
  await call(path + "/update", owner, 400, {...wrongCase, edition:1});
  const revised = structuredClone(payload);
  revised.case_snapshot.version = snapshot.version + 1;
  revised.case_snapshot.dispatches[0].plate = "代車 77-77";
  const updated = await call(path + "/update", owner, 200, {...revised, edition:1});
  assert.equal(updated.token, token);
  assert.equal(updated.edition, 2);
  // Stale edition-1 event is rejected after edition-2 push.
  await post({ ...gate(d1), edition: 1 }, 400);
  // Viewer polling with X-Edition: 1 receives fresh snapshot and cleared events.
  const pulled = await call(path + "/events", code, 200, undefined, allowedOrigin, {
    "X-Revision": "21",
    "X-Edition": "1",
  });
  assert.equal(pulled.edition, 2);
  assert.equal(pulled.revision, 0);
  assert.equal(pulled.case_snapshot.dispatches[0].plate, "代車 77-77");
  assert.deepEqual(pulled.events, []);
  // Polling again with matching X-Edition and X-Revision omits snapshot and events.
  const quiet = await call(path + "/events", code, 200, undefined, allowedOrigin, {
    "X-Revision": "0",
    "X-Edition": "2",
  });
  assert.equal(quiet.edition, 2);
  assert.equal(quiet.case_snapshot, undefined);
  assert.equal(quiet.events, undefined);
  return { token, code, monitor };
}
if (import.meta.main) {
  const { token, code, monitor } = await checkRelay((req) => gateway(req, service), key, origin);
  const future = Date.now;
  try {
    Date.now = () => Date.parse(until);
    for (const [kind, credential] of [
      ["open", code],
      ["events", code],
      ["monitor", monitor],
    ]) {
      assert.throws(
        () => service.run(token, { kind, key: credential }),
        (err) => err.status === 410,
      );
    }
  } finally {
    Date.now = future;
  }
  console.log(
    "PASS relay roles, CORS, JST, concurrent writes, retries, dispatch isolation and completion",
  );
}
