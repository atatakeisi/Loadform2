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
const localTime = date => new Intl.DateTimeFormat("ja-JP", {
  dateStyle:"long", timeStyle:"short", timeZone:"Asia/Tokyo"
}).format(date).replace(/(\d+):(\d+)$/, "$1時$2分");
function role(name) { document.body.dataset.role = name; }
function done(m,title,follow) {
  const box = document.createElement("div");
  box.className = "operation-done";
  box.setAttribute("role","status");
  element(box,"strong","✓ 完了　"+title);
  element(box,"div",m.case_snapshot.name+"｜第"+m.edition+"版｜"+localTime(new Date())+"（日本時間・完了確認）");
  element(box,"div",follow);
  panel.prepend(box);
}
function progressText(snapshot, events) {
  const rows = snapshot.dispatches.map(d=>{
    const list = events.filter(e=>e.dispatch_id===d.id);
    const total = Object.values(d.q).reduce((a,b)=>a+b,0);
    const counts = [0,1].map(phase=>list.filter(e=>e.type==="item_check" && e.checked && e.phase===phase).length);
    return {verified:list.some(e=>e.type==="plate_verified"),
      line:d.label+"　積み込み "+counts[0]+"/"+total+"点　荷降ろし "+counts[1]+"/"+total+"点"};
  });
  return "車番確認 "+rows.filter(r=>r.verified).length+"/"+rows.length+"号車\n"+
    rows.map(r=>r.line).join("\n")+"\n未送信のチェックは含まれません。";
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
    role("staff");
    boot();
    return;
  }
  window.currentOffice = id => {
    if (current?.role !== "office" || id !== current.token) throw Error();
    return current;
  };
  window.officeSession = m => activate(m,false);
  function lock(message, transferred = false) {
    const m = current;
    const saved = JSON.parse(localStorage.getItem(prefix+current.token) || "null");
    if (saved?.owner === current.owner) localStorage.removeItem(prefix+current.token);
    current = null;
    workspace.inert = true;
    document.querySelector("dialog").close();
    workspace.hidden = bar.hidden = true;
    $("fieldBar")?.remove();
    panel.replaceChildren();
    panel.hidden = false;
    panel.classList.remove("awaiting");
    if (transferred) {
      element(panel,"h2",m.role==="field"?"現場指揮者（現場マスター）":"事務所");
      const back = m.role === "field";
      done(m,back ? "事務所へ戻りました" : "現場指揮者へ引き継ぎました",
        (back ? "事務所の担当者が編集できます。" : "現場指揮者が車番を変更できます。")+
        "この端末では編集できません。再び指揮権を受け取るまでお待ちください。この画面を閉じて大丈夫です。");
      const info = element(panel,"p","進捗を確認中…");
      window.masterRequest("/"+m.token+"/monitor",m.monitor_key,null,null,m.edition)
        .then(r=>{
          if(r.status!==200) throw Error();
          info.textContent="進捗（第"+r.data.edition+"版・"+localTime(new Date())+"確認）\n"+
            progressText(r.data.case_snapshot || m.case_snapshot,r.data.events);
        }).catch(()=>info.textContent="進捗を取得できませんでした。現在の指揮者に確認してください。");
    } else element(panel,"strong",message);
    button(panel,"役割を選び直す",()=>location.assign(location.pathname));
  }
  function countdown() {
    if (!pending || !current || !$("pending")) return;
    const seconds = Math.max(0,Math.ceil((Date.parse(pending)-Date.now())/1000));
    $("pending").textContent = "受諾待ち・編集と保存は止まっています。\n"+
      localTime(new Date(pending))+"まで（日本時間）　"+(seconds ?
      "残り "+Math.floor(seconds/60)+"分"+seconds%60+"秒" : "期限を確認中です");
  }
  setInterval(countdown,1000);
  function freeze(until) {
    offerVersion++;
    pending = until;
    if ((current.pending || null) !== (until || null)) {
      current.pending = until;
      remember(current);
    }
    workspace.inert = Boolean(until);
    $("changes")?.toggleAttribute("disabled",Boolean(until));
    if (until) countdown();
    else $("pending").textContent = "";
    panel.classList.toggle("awaiting",Boolean(until));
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
        $("progress").textContent = "子機の進捗（押し忘れ・誤操作を含む参考値）　"+new Date().toLocaleTimeString("ja-JP")+" 確認済み\n"+
          progressText(m.case_snapshot,r.data.events);
      }
    } catch (e) {
      if (current !== m) return;
      if ([403,410].includes(e.status)) lock(e.userMessage,e.status===403);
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
    role(m.role);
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
      title.textContent = "現場指揮者（現場マスター）｜"+s.name+"｜第"+m.edition+"版";
      panel.before(title);
      fieldEditor(m);
    }
    element(panel,"div").id = "connection";
    const area = element(panel,"details");
    element(area,"summary",field ? "事務所へ戻す" : "現場へ引き継ぐ");
    element(area,"p","発行すると、相手が受け取るか取り消すまで、この端末での編集と保存が止まります。");
    if (!field) element(area,"p","※ 引き継ぎコードで移るのはこの案件の指揮権だけです。会社で持っている機材・車両の元表は移りません。");
    const duration = element(area,"label","有効時間（分）");
    const minutes = element(duration,"input");
    Object.assign(minutes,{type:"number",min:1,max:120,value:30});
    const issue = button(area,label(!field)+"を発行・再発行",async()=>{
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
      element(out,"p",(field ? "事務所の担当者へ送ってください。" : "現場指揮者だけに送ってください。")+"子機用確認コードとは別に送ります。再発行すると前のコードは無効です。");
      const copied = element(out,"div");
      copied.setAttribute("role","status");
      const copy=button(out,label(!field)+"をコピー",async()=>{
        try {
          await navigator.clipboard.writeText(code);
          copy.classList.remove("primary");
          copied.textContent = label(!field)+"をコピーしました。";
        } catch {
          copied.textContent = "コピーできませんでした。上のコードを選択してコピーしてください。";
        }
      });
      copy.className="primary";
    });
    issue.className="offer-button";
    element(area,"div").id = "issued";
    element(panel,"strong").id = "pending";
    button(panel,"コードを取り消して編集に戻る",async()=>{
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
    element(panel,"p","子機の進捗（押し忘れ・誤操作を含む参考値）").id = "progress";
    const refresh = button(panel,"進捗を確認する",async()=>{
      refresh.textContent = "進捗を確認中…";
      try { await sync(); }
      finally { refresh.textContent = "進捗を確認する"; }
    });
    const form = element(panel,"fieldset");
    form.id = "changes";
    element(form,"legend","車番を変更する（数量・順番・配置は事務所の担当者に電話で依頼してください）");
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
    checked.parentElement.prepend(checked);
    element(form,"small","チェックを入れると発行できます。スタッフには「最新を確認する」を押すよう伝えてください。");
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
        if (current === m) {
          const latest={...m,...r.data,case_snapshot:next,draft:null};
          activate(latest);
          done(latest,"改訂版を発行しました","スタッフに最新の確認と全件の再チェックを依頼してください。");
        }
      } finally { form.disabled = Boolean(pending); }
    });
    checked.onchange = ()=>send.disabled = !checked.checked;
    function review() {
      const values = inputs.map(i=>i.value.trim());
      const changes = values.flatMap((v,i)=>v===original[i]?[]:[i]);
      m.draft = changes.length ? values : null;
      const ids = values.map(v=>v.replace(/\s/g,""));
      const invalid = ids.includes("") || new Set(ids).size !== ids.length;
      details.textContent = changes.length ? ["未発行。まだスタッフへ送られていません。",
        "第"+m.edition+"版 → 第"+(m.edition+1)+"版",
        "数量・順番・配置は変更なし。発行済みの全数配置・検証結果を維持します。",
        "全号車のチェックがリセットされます。",
        invalid ? "空欄または重複した車番を修正してください。" : "車番を確認してください。"].join("\n") : "変更なし";
      form.classList.toggle("dirty",!!changes.length);
      workspace.hidden = !!changes.length;
      for(const i of changes) element(details,"small",s.dispatches[i].label+"　変更前 "+original[i]);
      checked.checked = false;
      checked.disabled = !changes.length || invalid;
      send.disabled = true;
      remember(m);
    }
    review();
  }
  function receive(toField) {
    role(toField ? "field" : "office-return");
    panel.replaceChildren();
    element(panel,"h2",toField ? "→ 現場指揮者（現場マスター）として受け取る" : "← 事務所として受け取る（現場からの返却）");
    const entry = element(panel,"div");
    const code = element(element(entry,"label",label(toField)),"input");
    const reveal = element(entry,"button","コードを表示");
    reveal.type = "button";
    reveal.onclick = () => {
      code.type = code.type === "password" ? "text" : "password";
      reveal.textContent = code.type === "password" ? "コードを表示" : "コードを隠す";
    };
    element(entry,"p","半角英数字64桁。ハイフン付きのまま貼り付けできます。案件の確認後、もう一度ボタンを押して確定します。");
    Object.assign(code,{type:"password",autocomplete:"off",spellcheck:false});
    const check = button(entry,"案件を確認する",async()=>{
      const value = code.value.replace(/[-\s]/g,"").toLowerCase();
      if (!/^[a-f0-9]{64}$/.test(value)) {
        code.setAttribute("aria-invalid","true");
        return warn(value ? label(toField)+"の形式が違います。半角英数字64桁の全文を確認してください。" : label(toField)+"が空欄です。コードを入力してください。");
      }
      code.removeAttribute("aria-invalid");
      const id = value.slice(0,32), key = value.slice(32);
      const data = await api(id,key,"preview");
      if (value !== code.value.replace(/[-\s]/g,"").toLowerCase()) return;
      preview.replaceChildren();
      const field = data.role === "field";
      if (field !== toField) {
        code.setAttribute("aria-invalid","true");
        return warn("受け取り方向が違います。入口に戻り、「"+(field?"現場指揮者として引き継ぐ":"事務所として受け取る")+"」を選んでください。");
      }
      entry.hidden = true;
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
          done(accepted,field ? "現場の指揮権を受け取りました" : "事務所へ戻りました",
            field ? "この端末で車番を変更し、改訂版を発行できます。" : "この端末で案件の編集を再開できます。");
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
      const retry = element(preview,"button","コードを入れ直す");
      retry.type = "button";
      retry.className = "secondary-inline";
      retry.onclick = () => { preview.replaceChildren(); entry.hidden = false; code.focus(); };
    });
    check.className="primary";
    const preview = element(panel,"div");
    preview.className="review-transfer";
    code.oninput = ()=>{ code.removeAttribute("aria-invalid"); preview.replaceChildren(); };
    button(panel,"入口へ戻る",()=>location.reload());
  }
  role("office");
  if (params.has("office") || params.has("wing") || params.has("sample")) { boot(); return; }
  workspace.hidden = true;
  panel.hidden = false;
  role("entry");
  element(panel,"h2","Loadform 2 ｜ 役割と方向を選んでください");
  element(panel,"p","トラックのほか、バン・軽バン・レンタカーにも対応しています。");
  const cards = element(panel,"div");
  cards.className="role-cards";
  function card(kind,dirTag,title,hint,work) {
    const b = button(cards,"",work);
    b.dataset.kind=kind;
    const tag = element(b,"span",dirTag);
    tag.className = "role-dir";
    const head = element(b,"span",title);
    head.className = "role-title";
    element(b,"small",hint);
  }
  card("staff","→ 閲覧・チェック専用","スタッフとして参加する","届いた現場リンク・子機用確認コード",()=>{
    role("staff");
    panel.replaceChildren();
    element(panel,"h2","→ スタッフとして参加する（閲覧・チェック専用）");
    element(panel,"p","指揮者から届いた現場リンクを開き、別に届いた子機用確認コードを入力してください。");
    const link=element(element(panel,"label","現場リンクを貼り付け"),"input");
    button(panel,"確認コードの入力へ進む",()=>{
      let u;
      try { u=new URL(link.value.trim()); } catch { return warn("届いた現場リンクを貼り付けてください。"); }
      const token=u.searchParams.get("session");
      if(!/^[a-f0-9]{32}$/.test(token||"")) return warn("現場リンクを指揮者に確認してください。");
      location.search="?session="+token+(u.searchParams.get("checks")==="1"?"&checks=1":"");
    }).className="primary";
    button(panel,"見本で試す",()=>location.search="?mode=viewer");
    button(panel,"入口へ戻る",()=>location.reload());
  });
  card("field","→ 事務所から指揮を引き継ぐ","現場指揮者として引き継ぐ","現場指揮者（現場マスター）｜引き継ぎコード",()=>receive(true));
  card("office-return","← 現場から事務所へ戻す","← 事務所として受け取る","現場指揮者から届いた戻しコードを受け取る",()=>receive(false));
  card("office","→ 新しく計画・編集する","事務所で計画を作る →","元表管理・案件作成・スタッフへの指示出し",()=>{ role("office");panel.hidden=true;boot(); });
  // Show actual local catalog master status on the entry screen immediately (§3-6 / Fix 3).
  const originBox = element(panel,"div");
  originBox.className = "entry-catalog-origin";
  const devName = localStorage.getItem("lf2:device_name") ||
    (window.loadformMaster?.active ? "このMac（アプリ）" : (/iPad/.test(navigator.userAgent) || (/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1)) ? "このiPad（ブラウザ）" : "このPC（ブラウザ）");
  function summarizeCatalog(raw) {
    if (!raw || typeof raw !== "object" || !Array.isArray(raw.units) || !Array.isArray(raw.trucks)) return null;
    const edition = Number(raw.edition) || 1;
    const units_count = raw.units.length;
    const stock_total = raw.units.reduce((acc, u) => acc + (Number(u?.stock) || 0), 0);
    const trucks_count = raw.trucks.reduce((acc, tr) => {
      const list = Array.isArray(tr?.plates) && tr.plates.length ? tr.plates : (tr?.plate ? [tr.plate] : []);
      return acc + list.filter(p => String(p || "").trim()).length;
    }, 0);
    return {
      edition,
      updated_at: typeof raw.updated_at === "string" ? raw.updated_at : "",
      device_name: typeof raw.device_name === "string" && raw.device_name.trim() ? raw.device_name.trim() : devName,
      local_device: devName,
      units_count,
      stock_total,
      trucks_count,
    };
  }
  function renderOrigin(catMeta) {
    originBox.replaceChildren();
    originBox.classList.toggle("origin-unconfirmed", !(catMeta && catMeta.edition));
    if (catMeta && catMeta.edition) {
      const upd = catMeta.updated_at ? localTime(new Date(catMeta.updated_at)) : "記録なし";
      element(originBox,"strong","この端末が元表の大元です（端末名："+devName+"｜第"+catMeta.edition+"版）");
      element(originBox,"div","更新日時："+upd+"｜更新端末："+(catMeta.device_name || devName)+"｜機材 "+catMeta.units_count+" 種類・総保有数 "+catMeta.stock_total+" 点・登録車番 "+catMeta.trucks_count+" 台");
    } else {
      element(originBox,"strong","元表はまだ確定保存されていません（端末名："+devName+"）");
      element(originBox,"div","理由：この端末に確定済みの元表がまだありません。先に「事務所で計画を作る →」から「① 元表管理」を開いて確定保存してください。");
    }
    element(originBox,"small","元表はこの端末内にだけあります。別のPC・iPadには自動で移りません。引き継ぎコードでは元表は移りません。");
  }
  let cachedMeta = null;
  try { cachedMeta = JSON.parse(localStorage.getItem("lf2:catalog_meta") || "null"); } catch {}
  renderOrigin(cachedMeta);
  async function readActualCatalog() {
    if (window.loadformMaster?.active) {
      try {
        const text = await window.loadformMaster.loadCatalog();
        if (!text) return null;
        return summarizeCatalog(JSON.parse(text));
      } catch { return cachedMeta; }
    }
    return new Promise(resolve => {
      try {
        const req = indexedDB.open("loadform");
        let fresh = false;
        req.onupgradeneeded = e => {
          fresh = true;
          try { e.target.transaction.abort(); } catch {}
        };
        req.onerror = () => resolve(fresh ? null : cachedMeta);
        req.onsuccess = () => {
          const db = req.result;
          if (!db.objectStoreNames.contains("catalog")) { db.close(); return resolve(null); }
          const tx = db.transaction("catalog", "readonly");
          const all = tx.objectStore("catalog").getAll();
          all.onsuccess = () => {
            db.close();
            const list = (all.result || []).filter(r => r && typeof r === "object");
            if (!list.length) return resolve(null);
            list.sort((a, b) => (Number(a.edition) || 0) - (Number(b.edition) || 0));
            resolve(summarizeCatalog(list[list.length - 1]));
          };
          all.onerror = () => { db.close(); resolve(cachedMeta); };
        };
      } catch { resolve(cachedMeta); }
    });
  }
  readActualCatalog().then(actual => {
    if (actual) {
      try { localStorage.setItem("lf2:catalog_meta", JSON.stringify(actual)); } catch {}
    } else {
      try { localStorage.removeItem("lf2:catalog_meta"); } catch {}
    }
    renderOrigin(actual);
  });
  element(panel,"p","試作・実運搬不可　架空の案件でお試しください。").className="prototype";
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
      if (key.startsWith("lf2:accept:")) done(latest,latest.role==="field"?"現場の指揮権を受け取りました":"事務所へ戻りました","この端末で編集できます。");
      if (key.startsWith("lf2:accept:")) localStorage.removeItem(key);
    });
  }
}

document.addEventListener("click",event=>{
  if(event.target.id!=="revealCode") return;
  const input=document.querySelector("[name=sessionCode]");
  input.type=input.type==="password"?"text":"password";
  event.target.textContent=input.type==="password"?"確認コードを表示":"確認コードを隠す";
});
