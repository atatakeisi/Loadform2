// The session locator and a separate 128-bit secret travel together, never in a URL.
const prefix = "lf2:master:";
const $ = id => document.getElementById(id);
const panel = $("handover"), workspace = $("workspace"), bar = $("roleBar");
const plate = (s,d) => {
  const truck = s.trucks.find(t => t.id === d.vehicle);
  return d.plate ?? (truck?.plate || truck?.plates?.[0] || "");
};
const summary = s => [s.name, s.date, s.venue, "指揮者 " + (s.leader || "未登録")].join("｜");
const label = field => field ? "現場マスター引き継ぎコード" : "事務所へ戻すコード";
function element(parent, tag, text = "") {
  const node = document.createElement(tag);
  node.textContent = text;
  parent.append(node);
  return node;
}
function warn(message) {
  let notice = $("handoverError");
  if (!notice) {
    notice = element(panel,"p");
    notice.id = "handoverError";
    notice.setAttribute("role","alert");
  }
  notice.textContent = message;
}
function button(parent, text, work) {
  const b = element(parent,"button",text);
  b.onclick = async () => {
    b.disabled = true;
    warn("");
    try { await work(); }
    catch (e) { warn(e.userMessage || "通信または端末への保存に失敗しました。再接続後に状態を確認してください。"); }
    finally { b.disabled = false; }
  };
  return b;
}
async function api(id,key,action,edition,minutes,receiver) {
  const result = await window.masterRequest("/"+id+"/master", key, {action,edition,minutes,receiver});
  if (result.status !== 200) throw {status:result.status,userMessage:result.data.error};
  return result.data;
}
function remember(m) {
  try {
    localStorage.setItem(prefix+m.token, JSON.stringify(m));
    localStorage.setItem("lf2:published:"+m.case_snapshot.case_id, m.token);
  } catch {
    warn("端末の空き容量が不足しています。画面を閉じる前に引き継ぎを完了してください。");
    try {
      localStorage.setItem(prefix+m.token, JSON.stringify({token:m.token, owner:m.owner, role:m.role}));
    } catch { /* Keep the active session usable when browser storage is full. */ }
  }
}

export function setup(start, restore, unpublished) {
  const params = new URLSearchParams(location.search);
  let started = false, current, pending, syncing = false, offerVersion = 0;
  function boot() {
    if (!started) { started = true; start(); }
    workspace.hidden = bar.hidden = false;
  }
  if (params.has("session") || params.getAll("mode").includes("viewer") || params.getAll("view").includes("1")) {
    boot();
    return;
  }
  window.currentOffice = id => {
    if (current?.role !== "office" || id !== current.token) throw Error();
    return current;
  };
  window.officeSession = m => activate(m,false);
  function lock(message) {
    const saved = JSON.parse(localStorage.getItem(prefix+current.token) || "null");
    if (saved?.owner === current.owner) localStorage.removeItem(prefix+current.token);
    current = null;
    workspace.inert = true;
    document.querySelector("dialog").close();
    workspace.hidden = bar.hidden = true;
    $("fieldBar")?.remove();
    panel.replaceChildren();
    panel.hidden = false;
    element(panel,"strong",message);
    button(panel,"役割を選び直す",()=>location.assign(location.pathname));
  }
  function freeze(until) {
    offerVersion++;
    pending = until;
    if ((current.pending || null) !== (until || null)) {
      current.pending = until;
      remember(current);
    }
    workspace.inert = Boolean(until);
    $("changes")?.toggleAttribute("disabled",Boolean(until));
    $("pending").textContent = until ? "受諾待ちです。編集を一時停止しています。期限 " + until : "";
    $("cancelOffer").hidden = !until;
    if (!until) $("issued").replaceChildren();
  }
  async function sync() {
    const m = current;
    if (!m || syncing) return;
    syncing = true;
    const version = offerVersion;
    try {
      const data = await api(m.token,m.owner,"status");
      if (current !== m) return;
      if (data.edition !== m.edition) {
        lock("新しい版があります。最新版を読み直してください。");
        remember(m);
        return;
      }
      if (version === offerVersion) freeze(data.pending);
      $("connection").textContent = "";
      if (m.role === "field") {
        const r = await window.masterRequest("/"+m.token+"/monitor",m.monitor_key);
        if (current !== m) return;
        if (r.status !== 200) {
          $("connection").textContent = "進捗を取得できませんでした。前回の表示を確認し、再試行してください。";
          return;
        }
        const events = r.data.events;
        $("progress").textContent = "子機の進捗　"+new Date().toLocaleTimeString("ja-JP")+" 確認済み\n"+m.case_snapshot.dispatches.map(d => {
          const rows = events.filter(e=>e.dispatch_id === d.id);
          return d.label+"　車番確認 "+rows.filter(e=>e.type==="plate_verified").length+
            "件　チェック済み "+rows.filter(e=>e.type==="item_check" && e.checked).length+"件";
        }).join("\n")+"\n未送信のチェックは未受信の可能性があります。";
      }
    } catch (e) {
      if (current !== m) return;
      if ([403,410].includes(e.status)) lock(e.userMessage);
      else $("connection").textContent = "通信を確認できません。変更はまだスタッフへ送られていません。";
    } finally { syncing = false; }
  }
  setInterval(sync,5000);
  window.addEventListener("online", sync);
  window.addEventListener("focus", sync);
  new MutationObserver(()=>{
    if (current?.role === "field") return;
    if (current && bar.dataset.session !== current.token) {
      panel.hidden = true;
      current = null;
    }
    const issued = localStorage.getItem("lf2:published:"+bar.dataset.case);
    if (issued && !bar.dataset.session && !workspace.hidden) {
      workspace.hidden = true;
      panel.hidden = false;
      panel.replaceChildren();
      element(panel,"strong","この案件は発行済みです。保存履歴からは編集できません。現在のマスターで「再開する」を選んでください。");
      button(panel,"役割を選び直す",()=>location.assign(location.pathname));
    }
  }).observe(bar,{attributeFilter:["data-session","data-case"]});
  function activate(m, load = true) {
    current = m;
    const field = m.role === "field", s = m.case_snapshot;
    panel.hidden = false;
    panel.replaceChildren();
    remember(m);
    boot();
    if (load) restore(JSON.stringify(m));
    document.body.classList.toggle("field-master",field);
    $("fieldBar")?.remove();
    if (field) {
      const title = document.createElement("div");
      title.id = "fieldBar";
      title.textContent = "現場マスター｜"+s.name+"｜第"+m.edition+"版";
      panel.before(title);
      fieldEditor(m);
    }
    element(panel,"div").id = "connection";
    const area = element(panel,"details");
    element(area,"summary",field ? "事務所へ戻す" : "現場へ引き継ぐ");
    const duration = element(area,"label","有効時間（分）");
    const minutes = element(duration,"input");
    Object.assign(minutes,{type:"number",min:1,max:120,value:30});
    button(area,label(!field)+"を発行・再発行",async()=>{
      if (field ? m.draft : unpublished()) {
        warn("未発行の変更があります。先に改訂版を発行するか、最新版を読み直してください。");
        return;
      }
      if (!minutes.value || !minutes.checkValidity()) return warn("1～120分で指定してください。");
      const data = await api(m.token,m.owner,"offer",m.edition,Number(minutes.value));
      if (current !== m) return;
      freeze(data.until);
      const out = $("issued");
      out.replaceChildren();
      const code = (m.token+data.secret).match(/.{4}/g).join("-");
      element(out,"strong",label(!field)+"\n"+code);
      element(out,"p","指揮者だけに送ってください。子機用確認コードとは別に送ります。再発行すると前のコードは無効です。");
      const copied = element(out,"div");
      copied.setAttribute("role","status");
      button(out,label(!field)+"をコピー",async()=>{
        try {
          await navigator.clipboard.writeText(code);
          copied.textContent = label(!field)+"をコピーしました。";
        } catch {
          copied.textContent = "コピーできませんでした。上のコードを選択してコピーしてください。";
        }
      });
    });
    element(area,"div").id = "issued";
    element(panel,"strong").id = "pending";
    button(panel,"未使用の引き継ぎ・戻しを取り消す",async()=>{
      await api(m.token,m.owner,"cancel",m.edition);
      if (current === m) {
        freeze(null);
        $("pending").textContent = "取り消しました。発行したコードは使用できません。";
      }
    }).id = "cancelOffer";
    freeze(m.pending);
    sync();
  }
  function fieldEditor(m) {
    const s = m.case_snapshot;
    element(panel,"strong",summary(s));
    element(panel,"p","子機の進捗").id = "progress";
    const refresh = button(panel,"進捗を確認する",async()=>{
      refresh.textContent = "進捗を確認中…";
      try { await sync(); }
      finally { refresh.textContent = "進捗を確認する"; }
    });
    const form = element(panel,"fieldset");
    form.id = "changes";
    element(form,"legend","車番を変更する（数量・順番・配置の修正は事務所へ）");
    const original = s.dispatches.map(d=>plate(s,d));
    const inputs = s.dispatches.map((d,i)=>{
      const input = element(element(form,"label",d.label),"input");
      input.value = m.draft?.[i] ?? original[i];
      input.maxLength = 40;
      input.oninput = review;
      return input;
    });
    const details = element(form,"div");
    const checked = element(element(form,"label","変更とチェック全件リセットを確認しました"),"input");
    checked.type = "checkbox";
    const send = button(form,"同じ現場リンクへ改訂版を発行する",async()=>{
      if (!checked.checked || !m.draft || pending) return;
      const next = structuredClone(s);
      next.dispatches.forEach((d,i)=>d.plate=m.draft[i]);
      form.disabled = true;
      try {
        const r = await window.masterRequest("/"+m.token+"/update",m.owner,{
          case_snapshot:next,edition:m.edition,valid_until:m.valid_until
        });
        if (r.status !== 200) throw {userMessage:r.data.error};
        if (current === m) activate({...m,...r.data,case_snapshot:next,draft:null});
      } finally { form.disabled = Boolean(pending); }
    });
    checked.onchange = ()=>send.disabled = !checked.checked;
    function review() {
      const values = inputs.map(i=>i.value.trim());
      const changes = values.flatMap((v,i)=>v===original[i]?[]:[s.dispatches[i].label+"　"+original[i]+" → "+v]);
      m.draft = changes.length ? values : null;
      const ids = values.map(v=>v.replace(/\s/g,""));
      const invalid = ids.includes("") || new Set(ids).size !== ids.length;
      details.textContent = changes.length ? ["未発行。まだスタッフへ送られていません。",
        "第"+m.edition+"版 → 第"+(m.edition+1)+"版", ...changes,
        "数量・順番・配置は変更なし。発行済みの全数配置・検証結果を維持します。",
        "全号車のチェックがリセットされます。",
        invalid ? "空欄または重複した車番を修正してください。" : "車番を確認してください。"].join("\n") : "変更なし";
      checked.checked = false;
      checked.disabled = !changes.length || invalid;
      send.disabled = true;
      remember(m);
    }
    review();
  }
  function receive() {
    panel.replaceChildren();
    const code = element(element(panel,"label","現場マスター引き継ぎコード、または事務所へ戻すコード"),"input");
    Object.assign(code,{type:"password",autocomplete:"off",spellcheck:false});
    const check = button(panel,"案件を確認する",async()=>{
      const value = code.value.replace(/[-\s]/g,"").toLowerCase();
      if (!/^[a-f0-9]{64}$/.test(value)) return warn("引き継ぎ用の全文を入力してください。");
      const id = value.slice(0,32), key = value.slice(32);
      const data = await api(id,key,"preview");
      if (value !== code.value.replace(/[-\s]/g,"").toLowerCase()) return;
      preview.replaceChildren();
      const field = data.role === "field";
      element(preview,"strong",summary(data)+"｜第"+data.edition+"版\n"+data.vehicles.map(v=>v.join("　")).join("\n"));
      element(preview,"p","押すと、この端末が指示を出せるようになります。元の端末ではこの案件を編集できなくなります。");
      button(preview,field?"この端末を現場マスターにする":"この端末をマスターに戻す",async()=>{
        check.disabled = code.disabled = true;
        // Persist a fresh credential before the request so a lost response
        // can be recovered with resume. It has no rights until SQL commits.
        const owner = Array.from(crypto.getRandomValues(new Uint8Array(16)),
          b=>b.toString(16).padStart(2,"0")).join("");
        const recovery = "lf2:accept:"+id+":"+owner;
        try {
          localStorage.setItem(recovery,JSON.stringify({token:id,owner,role:data.role,name:data.name}));
          const accepted = await api(id,key,"accept",data.edition,undefined,owner);
          activate(accepted);
          for (const saved of Object.keys(localStorage)) {
            if (saved.startsWith("lf2:accept:"+id+":")) localStorage.removeItem(saved);
          }
        } catch (e) {
          if (e.status) localStorage.removeItem(recovery);
          else warn("受諾の結果を確認できません。通信回復後に入口から再開してください。");
          if (e.status) throw e;
        }
        finally { check.disabled = code.disabled = false; }
      });
    });
    const preview = element(panel,"div");
    code.oninput = ()=>preview.replaceChildren();
    button(panel,"入口へ戻る",()=>location.reload());
  }
  if (params.has("office") || params.has("wing")) { boot(); return; }
  workspace.hidden = true;
  panel.hidden = false;
  element(panel,"h2","Loadform 2 ｜ 役割を選んでください");
  button(panel,"スタッフとして見る・チェックする",()=>location.search="?mode=viewer");
  element(panel,"p","本番のスタッフは、届いた現場リンクを開いて子機用確認コードを入力してください。ここでは見本を表示します。");
  button(panel,"現場マスターとして引き継ぐ・事務所に戻す",receive);
  button(panel,"事務所で計画を作る",()=>{ panel.hidden = true; boot(); });
  for (const key of Object.keys(localStorage).filter(k=>k.startsWith(prefix) || k.startsWith("lf2:accept:"))) {
    let m;
    try { m = JSON.parse(localStorage.getItem(key)); } catch { continue; }
    if (!m || Date.parse(m.valid_until) <= Date.now()) continue;
    button(panel,"再開する｜"+(m.case_snapshot?.name || m.name || "発行済み案件")+"｜"+(m.role==="field"?"現場":"事務所"),async()=>{
      let latest;
      try { latest = await api(m.token,m.owner,"resume"); }
      catch (e) {
        if ([403,410].includes(e.status) && key.startsWith("lf2:accept:")) {
          localStorage.removeItem(key);
          throw {userMessage:"この端末での受諾は確認できません。最新の引き継ぎ用コードを確認してください。"};
        }
        if (e.status || m.role!=="field" || !m.case_snapshot) throw e;
        latest = m;
      }
      if (m.edition===latest.edition) latest.draft = m.draft;
      activate(latest);
      if (key.startsWith("lf2:accept:")) localStorage.removeItem(key);
    });
  }
}
