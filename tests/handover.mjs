import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { localService } from "../relay/local-dev.mjs";
import { gateway, randomId } from "../relay/src/service.mjs";

const origin = "http://127.0.0.1:8787", key = randomId();
const service = localService(key,origin);
const snapshot = JSON.parse(await readFile(new URL("../docs/sample.json",import.meta.url)));
snapshot.case_id = randomId();
const payload = { master_protocol:1,case_snapshot:snapshot,edition:1,
  valid_until:new Date(Date.now()+2*86400000+32400000).toISOString().slice(0,19)+"+09:00"};
async function call(path, secret, body, expected = 200) {
  const response = await gateway(new Request(origin+"/api/sessions"+path,{
    method:"POST", headers:{Authorization:"Bearer "+secret,Origin:origin,"Content-Type":"application/json"},
    body:JSON.stringify(body)
  }),service);
  const data = await response.json();
  if (expected) assert.equal(response.status,expected,data.error);
  return {status:response.status,data};
}
const {data:m} = await call("",key,payload);
await call("",key,payload,409);
const path = "/"+m.token;
const master = (secret,action,status=200)=>call(path+"/master",secret,{action,edition:1,minutes:1,receiver:randomId()},status);
const offer = async()=> (await master(m.owner,"offer")).data.secret;
await master(m.field_code,"offer",403);
await master(m.monitor_key,"offer",403);
const cancelled = await offer();
await master(m.owner,"cancel");
await master(cancelled,"accept",401);
const expired = await offer();
const clock = Date.now;
try {
  Date.now = ()=>clock()+61000;
  await master(expired,"preview",401);
} finally { Date.now = clock; }
const old = await offer(), secret = await offer();
await master(old,"preview",401);
const preview = (await master(secret,"preview")).data;
assert.equal(preview.name,snapshot.name);
assert(!preview.owner && !preview.case_snapshot);
await call(path+"/update",m.owner,payload,409);
const both = await Promise.all([master(secret,"accept",0),master(secret,"accept",0)]);
assert.deepEqual(both.map(x=>x.status).sort(),[200,401]);
const field = both.find(x=>x.status===200).data;
await master(secret,"accept",401);
await master(m.owner,"resume",403);
for (const token of [m.owner,m.field_code,key]) await call(path+"/update",token,payload,401);
const next = structuredClone(payload);
next.case_snapshot.units[0].stock++;
await call(path+"/update",field.owner,next,403);
next.case_snapshot.units[0].stock--;
next.case_snapshot.dispatches[0].plate = "架空 00-04";
await call(path+"/update",field.owner,next);
await call(path+"/update",field.owner,next,409);
const fresh = localService(key,origin);
service.limit = fresh.limit;
for (let i=0;i<10;i++) await master(randomId(),"preview",401);
await master(randomId(),"preview",429);
console.log("PASS one-use, cancellation, timeout, replacement, concurrent acceptance, permissions, stale edition and throttling");
