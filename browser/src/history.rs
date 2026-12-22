use super::*;
use js_sys::{Array, Promise, JSON};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{IdbDatabase, IdbObjectStoreParameters, IdbRequest, IdbTransactionMode as Mode};
const STORAGE_GUIDE: &str = include_str!("storage.html");
async fn wait_req(req: &IdbRequest) -> Result<JsValue, JsValue> {
    let done = Promise::new(&mut |ok, err| {
        req.set_onsuccess(Some(&ok));
        req.set_onerror(Some(&err));
    });
    JsFuture::from(done).await?;
    req.result()
}
async fn connect() -> Result<IdbDatabase, JsValue> {
    let req = win()
        .indexed_db()?
        .ok_or(JsValue::NULL)?
        .open_with_u32("loadform", 2)?;
    let r = req.clone();
    let cb = Closure::<dyn FnMut()>::new(move || {
        let db: IdbDatabase = r.result().unwrap().unchecked_into();
        let params = IdbObjectStoreParameters::new();
        params.set_auto_increment(true);
        if !db.object_store_names().contains("versions") {
            let _ = db.create_object_store_with_optional_parameters("versions", &params);
        }
        let _ = db.create_object_store("catalog");
    });
    req.set_onupgradeneeded(Some(cb.as_ref().unchecked_ref()));
    let db = wait_req(&req).await?;
    req.set_onupgradeneeded(None);
    Ok(db.unchecked_into())
}
fn decode(v: &JsValue) -> Result<V, JsValue> {
    parse(&JSON::stringify(v)?.as_string().unwrap_or_default()).map_err(JsValue::from)
}
async fn browser_catalog(save: Option<&str>) -> Result<Option<String>, JsValue> {
    let db = connect().await?;
    let mode = if save.is_some() {
        Mode::Readwrite
    } else {
        Mode::Readonly
    };
    let tx = db.transaction_with_str_and_mode("catalog", mode)?;
    let store = tx.object_store("catalog")?;
    let key = JsValue::from("base");
    if let Some(content) = save {
        db.close();
        let data = JSON::parse(content)?;
        let edition = js_sys::Reflect::get(&data, &"edition".into())?;
        // add is exclusive: two tabs editing the same edition cannot overwrite each other.
        store.add_with_key(
            &data,
            if edition.as_f64() == Some(1.) {
                &key
            } else {
                &edition
            },
        )?;
        let done = Promise::new(&mut |ok, err| {
            tx.set_oncomplete(Some(&ok));
            tx.set_onabort(Some(&err));
        });
        JsFuture::from(done).await.map_err(|_| {
            JsValue::from("元表を格納できません。別タブの更新や保存容量を確認してください")
        })?;
        return Ok(None);
    }
    let keys = wait_req(&store.get_all_keys()?).await?;
    let newest = Array::from(&keys)
        .iter()
        .filter_map(|k| k.as_f64())
        .fold(1., f64::max);
    let read = db.transaction_with_str_and_mode("catalog", Mode::Readonly)?;
    db.close();
    let key = if newest > 1. {
        JsValue::from(newest)
    } else {
        key
    };
    let value = wait_req(&read.object_store("catalog")?.get(&key)?).await?;
    if value.is_undefined() {
        return Ok(None);
    }
    Ok(Some(JSON::stringify(&value)?.into()))
}
async fn catalog_io(save: Option<String>) -> R<Option<(V, CatalogMeta)>> {
    let data = if is_master_app() {
        #[cfg(target_arch = "wasm32")]
        if let Some(content) = save {
            master_call("saveCatalog", &Array::of1(&content.into())).await?;
            None
        } else {
            master_call("loadCatalog", &Array::new()).await?.as_string()
        }
        #[cfg(not(target_arch = "wasm32"))]
        unreachable!()
    } else {
        browser_catalog(save.as_deref()).await.map_err(js_error)?
    };
    data.map(|raw| {
        need(raw.len() <= 8_000_000, "保有マスターは8 MBまでです")?;
        let data = parse(&raw)?;
        let edition = data.get("edition").map(n).unwrap_or(1);
        need(
            (1..=u32::MAX as i64).contains(&edition),
            "元表の版番号が不正です",
        )?;
        let base = load_catalog(data.clone())?;
        let meta = extract_catalog_meta(&data, &base);
        Ok((base, meta))
    })
    .transpose()
}
#[cfg(target_arch = "wasm32")]
pub fn jst_now_iso() -> String {
    let ms = js_sys::Date::now() + 9.0 * 3_600_000.0;
    let d = js_sys::Date::new(&JsValue::from_f64(ms));
    let iso = String::from(d.to_iso_string());
    format!("{}+09:00", iso.get(..19).unwrap_or("2026-01-01T00:00:00"))
}
#[cfg(not(target_arch = "wasm32"))]
pub fn jst_now_iso() -> String {
    "2026-01-01T00:00:00+09:00".into()
}
#[cfg(target_arch = "wasm32")]
fn storage_get(key: &str) -> Option<String> {
    let st = js_sys::Reflect::get(&win(), &"localStorage".into()).ok()?;
    let f = js_sys::Reflect::get(&st, &"getItem".into())
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()?;
    f.call1(&st, &key.into()).ok()?.as_string()
}
#[cfg(not(target_arch = "wasm32"))]
fn storage_get(_key: &str) -> Option<String> {
    None
}
#[cfg(target_arch = "wasm32")]
fn storage_set(key: &str, val: &str) {
    let Ok(st) = js_sys::Reflect::get(&win(), &"localStorage".into()) else {
        return;
    };
    if let Ok(f) =
        js_sys::Reflect::get(&st, &"setItem".into()).and_then(|v| v.dyn_into::<js_sys::Function>())
    {
        let _ = f.call2(&st, &key.into(), &val.into());
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn storage_set(_key: &str, _val: &str) {}
pub fn device_id() -> String {
    if let Some(id) = storage_get("lf2:device_id").filter(|s| s.len() >= 8) {
        return id;
    }
    let fresh = new_id().chars().take(16).collect::<String>();
    storage_set("lf2:device_id", &fresh);
    fresh
}
pub fn device_name() -> String {
    if let Some(name) = storage_get("lf2:device_name").filter(|s| !s.trim().is_empty()) {
        return name;
    }
    if is_master_app() {
        return "このMac（アプリ）".into();
    }
    #[cfg(target_arch = "wasm32")]
    {
        if let Ok(nav) = js_sys::Reflect::get(&win(), &"navigator".into()) {
            let ua = js_sys::Reflect::get(&nav, &"userAgent".into())
                .ok()
                .and_then(|v| v.as_string())
                .unwrap_or_default();
            let touch = js_sys::Reflect::get(&nav, &"maxTouchPoints".into())
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0)
                > 1.0;
            if ua.contains("iPad") || (ua.contains("Macintosh") && touch) {
                return "このiPad（ブラウザ）".into();
            }
        }
    }
    "このPC（ブラウザ）".into()
}
pub fn set_device_name(name: &str) -> R {
    let trimmed = name.trim();
    need(
        !trimmed.is_empty() && trimmed.chars().count() <= 40,
        "端末名は1〜40文字で入力してください",
    )?;
    storage_set("lf2:device_name", trimmed);
    Ok(())
}
pub fn sync_catalog_meta_hint(base: &V, meta: &CatalogMeta) {
    let units_count = arr(&base["units"]).len();
    let stock_total: i64 = arr(&base["units"]).iter().map(|u| n(&u["stock"])).sum();
    let trucks_count: usize = arr(&base["trucks"]).iter().map(|t| registered(t).count()).sum();
    let info = json!({
        "edition": meta.edition,
        "updated_at": meta.updated_at,
        "device_name": if meta.device_name.is_empty() { device_name() } else { meta.device_name.clone() },
        "local_device": device_name(),
        "units_count": units_count,
        "stock_total": stock_total,
        "trucks_count": trucks_count,
    });
    storage_set("lf2:catalog_meta", &info.to_string());
}
pub fn load_inventory() {
    spawn_local(async {
        let result = catalog_io(None).await;
        event(move |app| {
            let data = result.map_err(|e| {
                format!("元表を読み込めません。上書きを防ぐため保存を停止しました。{e}")
            })?;
            if let Some((base, meta)) = data {
                app.catalog_revision = meta.edition;
                sync_catalog_meta_hint(&base, &meta);
                app.catalog_meta = meta;
                app.inventory = base.clone();
                app.confirmed_catalog = Some(base);
            }
            app.catalog_ready = true;
            if matches!(app.page, 2 | 3 | 8) && !dialog().open() {
                app.render();
            }
            Ok(())
        });
    });
}
enum Action {
    Read,
    Save(V),
    Remove(u32),
}
async fn run(action: &Action) -> Result<(Vec<V>, i64), JsValue> {
    let db = connect().await?;
    let tx = db.transaction_with_str_and_mode(
        "versions",
        if matches!(action, Action::Read) {
            Mode::Readonly
        } else {
            Mode::Readwrite
        },
    )?;
    db.close();
    let store = tx.object_store("versions")?;
    let done = Promise::new(&mut |ok, err| {
        tx.set_oncomplete(Some(&ok));
        tx.set_onabort(Some(&err));
    });
    let mut rows = vec![];
    let version = 0;
    match action {
        Action::Remove(k) => {
            store.delete(&JsValue::from(*k))?;
        }
        Action::Read => {
            let a = store.get_all()?;
            let b = store.get_all_keys()?;
            let requests = Array::of2(&a, &b);
            let both = Array::new();
            for req in requests.iter() {
                let r: IdbRequest = req.unchecked_into();
                both.push(&Promise::new(&mut |ok, err| {
                    r.set_onsuccess(Some(&ok));
                    r.set_onerror(Some(&err));
                }));
            }
            JsFuture::from(Promise::all(&both)).await?;
            let keys = Array::from(&b.result()?);
            for (i, item) in Array::from(&a.result()?).iter().enumerate() {
                let Ok(mut row) = decode(&item) else {
                    continue;
                };
                if !row.is_object() || !row["s"].is_object() {
                    continue;
                }
                row["key"] = json!(keys.get(i as u32).as_f64().unwrap_or_default() as u32);
                rows.push(row);
            }
        }
        Action::Save(s) => {
            // Read maximum and insert synchronously in the same IDB transaction.
            let req = store.get_all()?;
            let snapshot = s.clone();
            let r = req.clone();
            let ver = std::rc::Rc::new(std::cell::Cell::new(0));
            let out = ver.clone();
            let write = tx.clone();
            let cb = Closure::<dyn FnMut()>::new(move || {
                let insert = || -> Result<(), JsValue> {
                    let mut next = n(&snapshot["version"]);
                    for row in Array::from(&r.result()?).iter() {
                        let Ok(v) = js_sys::Reflect::get(&row, &"s".into()) else {
                            continue;
                        };
                        if !v.is_object() {
                            continue;
                        }
                        let case_id = prop(&v, "case_id");
                        if case_id == t(&snapshot["case_id"])
                            || (case_id.is_empty() && prop(&v, "name") == t(&snapshot["name"]))
                        {
                            next = next.max(
                                js_sys::Reflect::get(&v, &"version".into())?
                                    .as_f64()
                                    .unwrap_or(0.) as i64,
                            )
                        }
                    }
                    if next >= 100000 {
                        return Err("版番号上限".into());
                    }
                    let mut copy = snapshot.clone();
                    copy["version"] = json!(next + 1);
                    let date = String::from(
                        js_sys::Date::new_0().to_locale_string("ja-JP", &JsValue::UNDEFINED),
                    );
                    store.add(&JSON::parse(&json!({"s":copy,"time":date}).to_string())?)?;
                    out.set(next + 1);
                    Ok(())
                };
                if insert().is_err() {
                    let _ = write.abort();
                }
            });
            req.set_onsuccess(Some(cb.as_ref().unchecked_ref()));
            JsFuture::from(done).await?;
            req.set_onsuccess(None);
            return Ok((rows, ver.get()));
        }
    }
    JsFuture::from(done).await?;
    Ok((rows, version))
}
fn start(action: Action, initial: bool) {
    spawn_local(async move {
        let result = run(&action).await;
        event(move |a| {
            if matches!(action, Action::Save(_)) {
                a.saving = false
            }
            let (rows, ver) = result.map_err(js_error)?;
            match action {
                Action::Read => {
                    a.hist = rows;
                    if a.page == 5 {
                        a.refresh_history_view()
                    } else if initial && !a.hist.is_empty() && matches!(a.page, 0 | 8) && !a.dirty {
                        toast(&format!(
                            "初期デモを表示中です。「履歴から開く」に {} 件あります",
                            a.hist.len()
                        ))
                    }
                }
                Action::Save(copy) => {
                    if a.s == copy && !a.modified {
                        if !a.relay.token.is_empty() && a.relay.case_id != t(&a.s["case_id"]) {
                            let confirmed = std::mem::take(&mut a.relay.confirmed_sig);
                            a.detach_session();
                            a.relay.confirmed_sig = confirmed;
                        }
                        a.s["version"] = json!(ver);
                        a.saved_version = Some((txt(&copy["case_id"]), ver));
                        a.saving = is_master_app();
                        a.dirty = false;
                        a.render();
                        a.reveal_active_step();
                        a.auto_load_key()
                    }
                    if is_master_app() {
                        let mut saved = copy.clone();
                        saved["version"] = json!(ver);
                        a.saving = true;
                        master_save_case(saved);
                    } else {
                        toast(&format!("保存{ver}回目をブラウザに保存しました"));
                    }
                    start(Action::Read, false)
                }
                Action::Remove(k) => {
                    if a.hist.iter().any(|r| {
                        id(&r["key"]) == k as usize
                            && (r["s"]["case_id"] == a.s["case_id"]
                                || (r["s"].get("case_id").is_none()
                                    && r["s"]["name"] == a.s["name"]))
                            && r["s"]["version"] == a.s["version"]
                    }) {
                        a.dirty = true
                    }
                    toast("保存履歴から削除しました");
                    start(Action::Read, false)
                }
            }
            Ok(())
        })
    })
}
pub fn refresh(initial: bool) {
    start(Action::Read, initial);
    if is_master_app() {
        master_refresh();
    }
}
#[cfg(target_arch = "wasm32")]
pub fn master_refresh() {
    spawn_local(async move {
        let result = async {
            let dir = master_call("dir", &Array::new())
                .await?
                .as_string()
                .ok_or("保存先不明")?;
            let list = master_call("listCases", &Array::new()).await?;
            Ok::<_, String>((dir, arr(&decode(&list).map_err(js_error)?).to_vec()))
        }
        .await;
        event(move |a| {
            let (dir, files) = result.map_err(|e| format!("Mac 保存先の取得失敗：{e}"))?;
            a.master_dir = dir;
            a.local_files = files;
            if a.page == 5 {
                a.refresh_history_view();
            }
            Ok(())
        });
    });
}
#[cfg(not(target_arch = "wasm32"))]
pub fn master_refresh() {}

#[cfg(target_arch = "wasm32")]
fn master_save_case(s: V) {
    let safe = |v: &V| {
        t(v).chars()
            .take(20)
            .map(|c| {
                if c.is_control() || r#"\/:*?"<>|."#.contains(c) {
                    '_'
                } else {
                    c
                }
            })
            .collect::<String>()
    };
    let fname = format!(
        "{}_{}_{}_v{}.json",
        safe(&s["date"]),
        safe(&s["name"]),
        t(&s["case_id"]),
        s["version"]
    );
    let body = s.to_string();
    spawn_local(async move {
        let args = Array::of2(&fname.into(), &body.into());
        let result = master_call("saveCase", &args).await;
        event(move |a| {
            a.saving = false;
            let version = n(&s["version"]);
            match result {
                Ok(_) => {
                    toast(&format!("保存{version}回目をブラウザと Mac に保存しました"));
                    if a.page == 5 {
                        a.refresh_history_view();
                        a.reveal_active_step();
                        a.auto_load_key();
                    }
                    master_refresh();
                }
                Err(e) => {
                    a.local_failures.push(s);
                    a.render();
                    toast(&format!(
                        "保存{version}回目はブラウザのみ保存済み。Mac 保存失敗：{e}"
                    ));
                }
            }
            Ok(())
        });
    });
}
#[cfg(not(target_arch = "wasm32"))]
fn master_save_case(_s: V) {}

#[cfg(target_arch = "wasm32")]
pub fn master_open_dir() {
    spawn_local(async move {
        match master_call("openDir", &Array::new()).await {
            Ok(_) => toast("Finder に保存フォルダを開くよう依頼しました"),
            Err(e) => toast(&format!("保存フォルダを開けませんでした。{e}")),
        }
    });
}
#[cfg(not(target_arch = "wasm32"))]
pub fn master_open_dir() {}

#[cfg(target_arch = "wasm32")]
pub fn master_load_case(filename: String) {
    spawn_local(async move {
        let args = Array::of1(&filename.into());
        let res = master_call("loadCase", &args).await;
        event(move |a| {
            let text = res?.as_string().ok_or("ローカルファイルを読み込めません")?;
            a.open(parse(&text)?)
        });
    });
}
#[cfg(not(target_arch = "wasm32"))]
pub fn master_load_case(_filename: String) {}
fn import_error(reason: String) -> String {
    format!("元表の取り込みに失敗しました。{reason}。案件データは変更していません。")
}
impl App {
    pub fn catalog_action(&mut self, action: &str) -> R {
        let result = self.run_catalog(action, false);
        if action == "catalogImport" {
            result.map_err(import_error)
        } else {
            result
        }
    }
    fn review_import(&mut self, base: V, meta: CatalogMeta) -> R {
        let edition = meta.edition;
        let current = &self.s;
        let before = catalog(current);

        let counts = |kind: &str| {
            let mut changed = 0;
            let mut removed = 0;
            let old = arr(&before[kind]);
            let incoming = arr(&base[kind]);
            for item in old {
                match incoming.iter().find(|new| new["id"] == item["id"]) {
                    None => removed += 1,
                    Some(new) if new != item => changed += 1,
                    _ => {}
                }
            }
            let added = incoming.len() - (old.len() - removed);
            format!("追加 {added}・変更 {changed}・削除 {removed}")
        };
        let previous = current["catalog_edition"]
            .as_u64()
            .map(|v| format!("第{v}版"))
            .unwrap_or_else(|| "案件内の元表".into());
        let mut snapshot = current.clone();
        if self.modified && self.page == 10 {
            snapshot = self.selection_snapshot(false)?;
        }
        let mut next = incorporate(snapshot, base.clone())?;
        next["catalog_edition"] = json!(edition);
        let plates: usize = arr(&base["trucks"])
            .iter()
            .map(|v| registered(v).count())
            .sum();
        let totals = format!(
            "機材{}種類、車両{}種類、登録車番{plates}台",
            arr(&base["units"]).len(),
            arr(&base["trucks"]).len()
        );
        let mut message=format!("{previous} → 第{edition}版（{totals}）\n機材：{}\n車両：{}\n号車と積荷は維持し、変更された仕様で配置を再検証します。元表から外れた使用中の車両は案件に残します。",counts("units"),counts("trucks"));
        if self.modified {
            message.push_str("\n選出中の数量と車両も反映し、見取り図を更新します。");
        }
        let issued = !self.relay.token.is_empty();
        if issued {
            message.push_str("\nスタッフへの配信は改訂版を発行するまで変わりません。");
        }
        let _ = el("output").set_attribute("hidden", "");
        self.ask_in_app(
            "確定済み元表の取り込み",
            &message,
            "この案件に取り込む",
            move |app| {
                if !app.sample_mode {
                    sync_catalog_meta_hint(&base, &meta);
                }
                app.catalog_revision = edition;
                app.catalog_meta = meta;
                app.revising_catalog = false;
                app.confirmed_catalog = Some(base.clone());
                app.inventory = base;
                app.inventory_edited = false;
                let changed = app.s != next;
                app.replace(next, app.page, app.dirty || changed);
                app.render();
                let action = if issued && app.relay_needs_update() {
                    "未発行の変更です。保存後、改訂版を発行してください。"
                } else {
                    "案件を保存してください。"
                };
                toast(&format!(
                    "元表を第{edition}版に取り込みました。{totals}。{action}"
                ));
                Ok(())
            },
        )
    }
    fn run_catalog(&mut self, action: &str, approved: bool) -> R {
        self.require_editor()?;
        need(!self.catalog_busy, "保有マスターの処理中です")?;
        let save = if action == "catalogSave" {
            need(
                self.catalog_ready,
                "元表を読み込めていません。再起動して確認してください",
            )?;
            let mut seen = std::collections::HashSet::new();
            for tr in arr(&self.inventory["trucks"]) {
                for plate in registered(tr) {
                    need(
                        seen.insert(plate_key(plate)),
                        &format!("車番 {plate} が重複しています。車種と寸法を確認してください"),
                    )?;
                }
            }
            need(!self.catalog_locked(), "格納済みの元表は変更できません")?;
            let base_clean = load_catalog(self.inventory.clone())?;
            let edition = self
                .catalog_revision
                .checked_add(1)
                .ok_or("元表の版番号上限です")?;
            let mut ancestors = self.catalog_meta.ancestors.clone();
            if let Some(prev) = &self.confirmed_catalog {
                let prev_hash = catalog_fingerprint(prev);
                if !ancestors.contains(&prev_hash) {
                    ancestors.push(prev_hash);
                }
            }
            let lineage = if self.catalog_meta.lineage_id.is_empty() {
                new_id()
            } else {
                self.catalog_meta.lineage_id.clone()
            };
            let next_meta = CatalogMeta {
                edition,
                updated_at: jst_now_iso(),
                device_id: device_id(),
                device_name: device_name(),
                lineage_id: lineage,
                content_hash: catalog_fingerprint(&base_clean),
                ancestors,
            };
            let record = attach_catalog_meta(&base_clean, &next_meta);
            let content = record.to_string();
            need(content.len() <= 8_000_000, "保有マスターは8 MBまでです")?;
            if !approved {
                let units = arr(&record["units"]);
                let stock: i64 = units.iter().map(|u| n(&u["stock"])).sum();
                let cars: usize = arr(&record["trucks"])
                    .iter()
                    .map(|t| registered(t).count())
                    .sum();
                let place = if is_master_app() {
                    "このMacの「書類」内の Loadform2 フォルダ"
                } else {
                    "このブラウザ内"
                };
                let reviewed = self.inventory.clone();
                let key_hint = if !is_master_app() {
                    "\n\n※ Web版（PC・iPad）からスタッフへ指示を送る（発行する）には、管理者から受け取った「発行キーファイル」または発行キーの貼り付けが必要です（事前にこの端末へ用意しておいてください）。"
                } else {
                    ""
                };
                return self.ask_in_app(&format!("データ元表を第{edition}版として保存しますか？"),
                    &format!("機材 {} 種類・在庫 {stock} 点・登録車番 {cars} 台\n更新端末　{}\n保存先　{place}\n\n格納後はこの版を編集できません。修正するときは新版を作成します。既存の案件と以前の版は変わりません。{key_hint}",units.len(), next_meta.device_name),
                    "確定保存して格納", move |app| {
                        need(app.catalog_revision.checked_add(1) == Some(edition) && app.inventory == reviewed, "内容が変わりました。もう一度確認してください")?;
                        app.run_catalog("catalogSave", true)
                    });
            }
            if self.sample_mode {
                self.catalog_revision = edition;
                self.revising_catalog = false;
                self.catalog_meta = next_meta;
                self.confirmed_catalog = Some(base_clean.clone());
                self.inventory = base_clean;
                self.inventory_edited = false;
                if matches!(self.page, 2 | 3 | 8) && !dialog().open() {
                    self.render();
                    win().scroll_to_with_x_and_y(0., 0.);
                }
                toast(&format!(
                    "見本モードで元表を第{edition}版として確定しました（自分の元表には影響しません）"
                ));
                return Ok(());
            }
            Some((content, next_meta))
        } else {
            None
        };
        let action_is_save = save.is_some();
        let save_meta = save.as_ref().map(|(_, m)| m.clone());
        let save_content = save.map(|(c, _)| c);
        let new_case = matches!(action, "new" | "festival");
        let guided = action == "festival";
        if new_case || action == "catalogImport" {
            need(
                !self.inventory_dirty(),
                "「元表管理」で編集中の元表を先に確定保存してください",
            )?;
        }
        if new_case {
            need(
                self.confirmed_catalog.is_some(),
                "先に「元表管理」で元表を確定保存してください",
            )?;
            if !approved && (self.dirty || self.modified || !self.relay.token.is_empty()) {
                let action = action.to_owned();
                return self.ask(
                    "新しいフェスを開くと未保存の変更と現在の配布画面は閉じます。続けますか？",
                    "新しく作成する",
                    move |app| app.run_catalog(&action, true),
                );
            }
        }
        let importing = action == "catalogImport";
        if importing {
            toast("確定済み元表を取り込んでいます…");
        }
        if self.sample_mode && !action_is_save {
            let base = self
                .confirmed_catalog
                .clone()
                .ok_or("先に「元表管理」で機材・車両を確定保存してください")?;
            let edition = self.catalog_revision.max(1);
            if new_case {
                let mut s = self.s.clone();
                s["catalog_edition"] = json!(edition);
                s["trucks"] = base["trucks"].clone();
                s["units"] = base["units"].clone();
                s["vehicle"] = s["trucks"][0]["id"].clone();
                s["entry"] = json!("後方");
                s["extra"] = json!(0);
                s["version"] = json!(1);
                s["case_id"] = json!(new_id());
                for k in ["team", "leader", "venue", "address", "date", "time"] {
                    s[k] = json!("");
                }
                s["name"] = json!("新規案件（見本）");
                s["edges"] = json!([[], []]);
                s["choices"] = json!([]);
                s["selected"] = json!(0);
                s["dispatches"] = json!([]);
                s["active_dispatch"] = json!(0);
                s["venue_layout"] = default_venue_layout();
                s["festival_needs"] = json!({});
                s["venue_pending"] = json!(true);
                s["select_trucks"] = json!(true);
                self.replace(valid(s)?, if guided { 10 } else { 1 }, true);
                toast("見本モードで新しい架空案件を作成しました（通常データには影響しません）");
                self.render();
                win().scroll_to_with_x_and_y(0., 0.);
            } else {
                return self.review_import(base, self.catalog_meta.clone());
            }
            return Ok(());
        }
        let saved_catalog = self.inventory.clone();
        let snapshot = self.s.clone();
        let page = self.page;
        let edited = self.modified;
        self.catalog_busy = true;
        if action_is_save {
            if let Some(button) = find("[data-do=catalogSave]") {
                button.set_text_content(Some("元表を保存中…"));
                let _ = button.set_attribute("disabled", "");
            }
            if let Some(sheet) = find("#body") {
                let _ = sheet.set_attribute("inert", "");
            }
            toast("機材・在庫・トラック・車番を保存中です…");
        } else if !importing {
            toast("保有マスターを読み込んでいます…");
        }
        spawn_local(async move {
            let result = catalog_io(save_content).await;
            event(move |app| {
                app.catalog_busy = false;
                if importing {
                    return (|| {
                        app.require_editor()?;
                        need(
                            app.s == snapshot
                                && app.modified == edited
                                && app.page == page
                                && app.worker.is_none()
                                && !dialog().open()
                                && !app.inventory_dirty()
                                && app.inventory == saved_catalog,
                            "画面または案件が変わりました。もう一度実行してください",
                        )?;
                        let (base, meta) = result?.ok_or("確定済みの元表がありません")?;
                        app.review_import(base, meta)
                    })()
                    .map_err(import_error);
                }
                app.require_editor()?;
                let c = result.map_err(|e| {
                    if action_is_save {
                        app.render();
                        let msg = format!(
                            "元表を保存できませんでした。編集内容は画面に残っています。{e}"
                        );
                        text("#catalogError", &msg);
                        msg
                    } else {
                        format!("保有マスターの読み込みに失敗しました。{e}")
                    }
                })?;
                if action_is_save {
                    app.catalog_revision += 1;
                    app.revising_catalog = false;
                    if let Some(m) = save_meta {
                        sync_catalog_meta_hint(&saved_catalog, &m);
                        app.catalog_meta = m;
                    }
                    app.confirmed_catalog = Some(saved_catalog);
                    app.inventory_edited = false;
                    if matches!(app.page, 2 | 3 | 8) && !dialog().open() {
                        app.render();
                        win().scroll_to_with_x_and_y(0., 0.);
                    }
                    toast(&format!(
                        "保有マスターを保存しました。第{}版を格納しました",
                        app.catalog_revision
                    ));
                    return Ok(());
                }
                need(
                    app.s == snapshot
                        && app.modified == edited
                        && app.page == page
                        && app.worker.is_none()
                        && !dialog().open(),
                    "案件が変更されました。もう一度実行してください",
                )?;
                if new_case {
                    let (base, meta) =
                        c.ok_or("先に「元表管理」で機材・車両を確定保存してください")?;
                    let edition = meta.edition;
                    app.catalog_revision = edition;
                    sync_catalog_meta_hint(&base, &meta);
                    app.catalog_meta = meta;
                    app.revising_catalog = false;
                    app.confirmed_catalog = Some(base.clone());
                    app.inventory = base.clone();
                    let mut s = snapshot;
                    s["catalog_edition"] = json!(edition);
                    s["trucks"] = base["trucks"].clone();
                    s["units"] = base["units"].clone();
                    s["vehicle"] = s["trucks"][0]["id"].clone();
                    s["entry"] = json!("後方");
                    s["extra"] = json!(0);
                    s["version"] = json!(1);
                    s["case_id"] = json!(new_id());
                    for k in ["team", "leader", "venue", "address", "date", "time"] {
                        s[k] = json!("");
                    }
                    s["name"] = json!("新規案件");
                    s["edges"] = json!([[], []]);
                    s["choices"] = json!([]);
                    s["selected"] = json!(0);
                    s["dispatches"] = json!([]);
                    s["active_dispatch"] = json!(0);
                    s["venue_layout"] = default_venue_layout();
                    s["festival_needs"] = json!({});
                    s["venue_pending"] = json!(true);
                    s["select_trucks"] = json!(true);
                    app.replace(valid(s)?, if guided { 10 } else { 1 }, true);
                    toast("新しいフェスを作成しました。案件名を入力してください");
                    app.render();
                    win().scroll_to_with_x_and_y(0., 0.);
                }
                Ok(())
            });
        });
        Ok(())
    }
    fn refresh_history_view(&mut self) {
        // Asynchronous IndexedDB and Finder results can arrive during key entry.
        let focused = doc().active_element().and_then(|e| e.get_attribute("name"));
        let form =
            find("[name=publishKey]").map(|_| (input("publishKey"), input("relayValidUntil")));
        self.render();
        if let Some((key, until)) = form {
            set_value("[name=publishKey]", &key);
            set_value("[name=relayValidUntil]", &until);
            relay::key_status();
            if let Some(name @ ("publishKey" | "relayValidUntil")) = focused.as_deref() {
                if let Some(input) = find(&format!("[name={name}]")) {
                    let _ = input.unchecked_ref::<web_sys::HtmlElement>().focus();
                }
            }
        }
    }
    pub fn retry_local(&mut self, i: usize) -> R {
        self.require_editor()?;
        need(
            is_master_app() && !self.saving && i < self.local_failures.len(),
            "保存状態を確認してください",
        )?;
        self.saving = true;
        master_save_case(self.local_failures.remove(i));
        self.render();
        Ok(())
    }
    pub fn save(&mut self) -> R {
        self.require_editor()?;
        if self.saving {
            toast("案件を保存中です。完了までお待ちください");
            return Ok(());
        }
        if self.modified {
            if self.page == 10 {
                return self.apply_selection_then(false, App::save);
            } else {
                self.apply(false)?;
            }
        }
        if self.sample_mode {
            let next_ver = n(&self.s["version"]) + 1;
            self.s["version"] = json!(next_ver);
            let now_label = relay::readable_jst(&jst_now_iso());
            let key = self.sample_hist.len() + 1;
            self.sample_hist.push(json!({
                "key": key,
                "s": self.s.clone(),
                "time": now_label,
                "sample": true,
            }));
            self.saved_version = Some((txt(&self.s["case_id"]), next_ver));
            self.dirty = false;
            self.render();
            toast(&format!(
                "見本専用エリアに保存（保存{next_ver}回目）しました。自分の案件・元表・通常の保存履歴には影響しません"
            ));
            return Ok(());
        }
        self.saving = true;
        toast("案件を保存中です…");
        start(Action::Save(self.s.clone()), false);
        Ok(())
    }
    pub fn remove(&mut self, i: usize) -> R {
        if self.sample_mode {
            need(i < self.sample_hist.len(), "履歴なし")?;
            self.sample_hist.remove(i);
            self.render();
            toast("見本専用履歴から削除しました");
            return Ok(());
        }
        let row = self.hist.get(i).ok_or("履歴なし")?;
        let key = id(&row["key"]) as u32;
        self.ask(
            &format!(
                "{} 保存{}回目 を履歴から削除しますか？元に戻せません。",
                t(&row["s"]["name"]),
                row["s"]["version"]
            ),
            "履歴から削除",
            move |_| {
                start(Action::Remove(key), false);
                Ok(())
            },
        )
    }
    pub fn catalog_rename_device(&self) -> R {
        self.require_editor()?;
        let cur = device_name();
        modal(
            "この端末の名前を設定",
            format!(
                "<p>PC と iPad を使い分けるときに、どちらの端末で更新した元表かを区別するための名前です。</p>\
                 <label>端末名（例：事務所PC、指揮者iPad）<input name='deviceNameInput' maxlength='40' value='{}'></label>",
                esc(&cur)
            ),
            b("close", "キャンセル") + &btn("catalogSaveDeviceName", "この名前にする", "primary"),
        );
        Ok(())
    }
    pub fn catalog_save_device_name(&mut self) -> R {
        self.require_editor()?;
        let name = input("deviceNameInput");
        set_device_name(&name)?;
        if let Some(base) = &self.confirmed_catalog {
            sync_catalog_meta_hint(base, &self.catalog_meta);
        }
        close();
        self.render();
        toast(&format!("この端末の名前を「{}」に設定しました", name.trim()));
        Ok(())
    }
    pub fn catalog_transfer_out(&self) -> R {
        self.require_editor()?;
        need(
            self.confirmed_catalog.is_some() && !self.inventory_dirty(),
            "先に元表を確定保存してから、別の端末へ移してください",
        )?;
        let base = self.confirmed_catalog.as_ref().unwrap();
        let mut meta = self.catalog_meta.clone();
        if meta.edition == 0 {
            meta.edition = self.catalog_revision.max(1);
        }
        if meta.device_name.is_empty() {
            meta.device_name = device_name();
        }
        if meta.updated_at.is_empty() {
            meta.updated_at = jst_now_iso();
        }
        let packed = attach_catalog_meta(base, &meta);
        let date = meta
            .updated_at
            .get(..10)
            .unwrap_or("catalog")
            .replace('-', "");
        let fname = format!("loadform-moto-v{}-{date}.json", meta.edition);
        download(&fname, &serde_json::to_string_pretty(&packed).unwrap())?;
        modal(
            "元表を別の端末へ移すファイルを作成しました",
            format!(
                "<div class='operation-done'>✓ 元表ファイル（第{}版・{}）を書き出しました</div>\
                 <p style='margin-top:10px'>1. 書き出した元表ファイルを AirDrop・iCloud・USB 等で別の PC や iPad へ渡します。</p>\
                 <p>2. 受け取る側の端末で「① 元表管理」を開き、<strong>「別の端末の元表を受け取る」</strong>からこの元表ファイルを選んでください。</p>\
                 <p class='hint-box'>※ 案件の引き継ぎコードでは元表は移りません。PC と iPad で元表の大元を切り替えるときは、必ずこの手順を使ってください。</p>",
                meta.edition,
                esc(&meta.device_name),
            ),
            btn("close", "閉じる", "primary"),
        );
        Ok(())
    }
    pub fn catalog_transfer_in(&self) -> R {
        self.require_editor()?;
        need(
            self.catalog_ready && !self.catalog_busy,
            "元表の読み込み完了までお待ちください",
        )?;
        need(
            !self.inventory_dirty(),
            "編集中の元表があります。先に確定保存するか編集を取り消してから受け取ってください",
        )?;
        let dev = device_name();
        let current_card = if let Some(loc) = &self.confirmed_catalog {
            let lu = arr(&loc["units"]).len();
            let lst: i64 = arr(&loc["units"]).iter().map(|x| n(&x["stock"])).sum();
            let ltr: usize = arr(&loc["trucks"])
                .iter()
                .map(|x| registered(x).count())
                .sum();
            let lt = if self.catalog_meta.updated_at.is_empty() {
                "更新日時なし".into()
            } else {
                relay::readable_jst(&self.catalog_meta.updated_at)
            };
            let ld = if self.catalog_meta.device_name.is_empty() {
                dev.clone()
            } else {
                self.catalog_meta.device_name.clone()
            };
            format!(
                "<div class='transfer-card'><b>この端末の現在の元表</b><div>第{}版｜{}</div><div>端末名：{}（更新端末：{}）</div><div>機材 {lu} 種類・保有合計 {lst} 点・登録車番 {ltr} 台</div></div>",
                self.catalog_revision,
                esc(&lt),
                esc(&dev),
                esc(&ld)
            )
        } else {
            format!(
                "<div class='transfer-card'><b>この端末の現在の元表</b><div>未確定（初回見本のみ）</div><div>端末名：{}</div></div>",
                esc(&dev)
            )
        };
        modal(
            "別の端末の元表を受け取る（手順と現在の確認）",
            format!(
                "{current_card}\
                 <div class='hint-box' style='margin-top:10px'>\
                   <b>受け取りの流れ（すぐには上書きされません）</b>\
                   <ol style='margin:6px 0 0;padding-left:1.4em'>\
                     <li><strong>ファイルの入手方法：</strong>送り元の PC・iPad で「① 元表管理」→「元表を別の端末へ移す」を押して作成した元表ファイルを、AirDrop・iCloud・USB 等でこの端末へ用意します。</li>\
                     <li><strong>選んですぐ比較画面が開きます：</strong>現在の元表と受け取る元表を並べて表示し、機材・車両ごとの差分を確認してから新しい版として格納します。</li>\
                     <li><strong>両方の端末で別々に変更していた場合：</strong>自動では混ぜずに停止し、項目ごとにどちらを採用するか選べます。</li>\
                   </ol>\
                 </div>"
            ),
            b("close", "キャンセル") + &btn("catalogPickFile", "元表ファイルを選ぶ →", "primary"),
        );
        Ok(())
    }
    pub fn catalog_pick_file(&self) -> R {
        self.require_editor()?;
        close();
        if let Some(el) = find("#catalogFileInput") {
            let input: web_sys::HtmlInputElement = el.unchecked_into();
            input.set_value("");
            input.click();
        }
        Ok(())
    }
    pub fn catalog_read_transfer_file(&mut self, target: Element) -> R {
        self.require_editor()?;
        let input: web_sys::HtmlInputElement = target.unchecked_into();
        let Some(file) = input.files().and_then(|f| f.get(0)) else {
            return Ok(());
        };
        input.set_value("");
        need(file.size() <= 8_000_000., "元表ファイルは 8 MB 以下です")?;
        let gen = self.generation;
        spawn_local(async move {
            let result = JsFuture::from(file.text()).await;
            event(move |a| {
                if a.generation != gen || a.viewer_only {
                    return Ok(());
                }
                let raw_text = result
                    .map_err(js_error)?
                    .as_string()
                    .ok_or("元表ファイルを読み込めませんでした")?;
                let raw = parse(&raw_text)?;
                let base = load_catalog(raw.clone())?;
                let inc_meta = extract_catalog_meta(&raw, &base);
                a.open_catalog_transfer_modal(base, inc_meta)
            });
        });
        Ok(())
    }
    fn open_catalog_transfer_modal(&mut self, incoming: V, inc_meta: CatalogMeta) -> R {
        let local_pair = self
            .confirmed_catalog
            .as_ref()
            .map(|c| (c, &self.catalog_meta));
        let rel = classify_catalog_transfer(local_pair, &incoming, &inc_meta);
        let next_ed = self
            .catalog_revision
            .checked_add(1)
            .ok_or("元表の版番号上限です")?;
        let stats = |c: &V| -> (usize, i64, usize) {
            let u = arr(&c["units"]).len();
            let st: i64 = arr(&c["units"]).iter().map(|x| n(&x["stock"])).sum();
            let tr: usize = arr(&c["trucks"]).iter().map(|x| registered(x).count()).sum();
            (u, st, tr)
        };
        let (iu, ist, itr) = stats(&incoming);
        let inc_time = if inc_meta.updated_at.is_empty() {
            "更新日時なし".into()
        } else {
            relay::readable_jst(&inc_meta.updated_at)
        };
        let inc_dev = if inc_meta.device_name.is_empty() {
            "別の端末".into()
        } else {
            inc_meta.device_name.clone()
        };
        let local_card = if let Some(loc) = &self.confirmed_catalog {
            let (lu, lst, ltr) = stats(loc);
            let lt = if self.catalog_meta.updated_at.is_empty() {
                "更新日時なし".into()
            } else {
                relay::readable_jst(&self.catalog_meta.updated_at)
            };
            let ld = if self.catalog_meta.device_name.is_empty() {
                device_name()
            } else {
                self.catalog_meta.device_name.clone()
            };
            format!(
                "<div class='transfer-card'><b>この端末の現在の元表</b><div>第{}版｜{}</div><div>更新端末：{}</div><div>機材 {lu} 種類・保有合計 {lst} 点・車番 {ltr} 台</div></div>",
                self.catalog_revision,
                esc(&lt),
                esc(&ld)
            )
        } else {
            "<div class='transfer-card'><b>この端末の現在の元表</b><div>未登録（初回見本のみ）</div></div>".into()
        };
        let inc_card = format!(
            "<div class='transfer-card transfer-in'><b>受け取る元表</b><div>第{}版｜{}</div><div>更新端末：{}</div><div>機材 {iu} 種類・保有合計 {ist} 点・車番 {itr} 台</div></div>",
            inc_meta.edition,
            esc(&inc_time),
            esc(&inc_dev)
        );
        let compare_grid = format!("<div class='transfer-compare'>{local_card}{inc_card}</div>");

        if rel == CatalogRelation::Identical {
            self.pending_transfer = None;
            modal(
                "別の端末の元表を確認",
                format!(
                    "{compare_grid}<div class='operation-done' style='margin-top:12px'>✓ この端末の元表と同じ内容です（差分はありません）。</div>"
                ),
                btn("close", "閉じる", "primary"),
            );
            return Ok(());
        }

        let diffs = self
            .confirmed_catalog
            .as_ref()
            .map(|loc| diff_catalogs(loc, &incoming))
            .unwrap_or_default();
        self.pending_transfer = Some((incoming, inc_meta));

        match rel {
            CatalogRelation::Conflict => {
                let mut rows_html = String::new();
                for (idx, row) in diffs.iter().enumerate() {
                    let kind_lbl = if row.kind == "unit" { "機材" } else { "車両" };
                    rows_html += &format!(
                        "<tr>\
                          <td><span class='pill'>{kind_lbl}</span> <b>{}</b><small>{}</small></td>\
                          <td><label class='diff-pick'><input type='radio' name='mergePick_{idx}' value='local' checked> {}</label></td>\
                          <td><label class='diff-pick'><input type='radio' name='mergePick_{idx}' value='incoming'> {}</label></td>\
                        </tr>",
                        esc(&row.name),
                        esc(&row.id),
                        esc(&row.local_summary),
                        esc(&row.incoming_summary)
                    );
                }
                let diff_table = if rows_html.is_empty() {
                    "<p class='hint-box'>詳細項目に差異があります。どちらを大元にするか選んでください。</p>".into()
                } else {
                    table("対象|この端末を採用|受け取る側を採用", rows_html)
                };
                modal(
                    "⚠ 元表の競合：両方で変更されています",
                    format!(
                        "<div class='field-alert' role='alert'><strong>両方で変更されています。どちらを大元にするか選んでください。</strong><br>自動では混ぜません。このまま中止して現在の元表を残すか、下の表で採用する側を選んで新しい版（第{next_ed}版）として格納してください。</div>\
                         {compare_grid}\
                         <h3 style='margin:12px 0 6px'>変更がある項目（{} 件）</h3>\
                         {diff_table}",
                        diffs.len()
                    ),
                    b("close", "この端末のまま残す（中止）")
                        + &b("catalogAcceptIncoming", "すべて受け取る側を大元にする")
                        + &btn(
                            "catalogMergeApply",
                            &format!("選んだ内容で第{next_ed}版として格納"),
                            "primary",
                        ),
                );
            }
            CatalogRelation::Behind => {
                let diff_list = diffs
                    .iter()
                    .map(|r| {
                        format!(
                            "<li><b>{}</b>：現在「{}」→ 受け取る側「{}」</li>",
                            esc(&r.name),
                            esc(&r.local_summary),
                            esc(&r.incoming_summary)
                        )
                    })
                    .collect::<String>();
                modal(
                    "別の端末の元表を受け取る（古い版の注意）",
                    format!(
                        "<div class='edition-draft-note' role='alert'><strong>受け取る元表は、この端末の元表より前の版です。</strong><br>通常はキャンセルして、この端末の元表を大元としてお使いください。</div>\
                         {compare_grid}\
                         {}",
                        if diff_list.is_empty() {
                            String::new()
                        } else {
                            format!("<ul class='relay-log'>{diff_list}</ul>")
                        }
                    ),
                    btn("close", "キャンセル（現在の元表を残す）", "primary")
                        + &b(
                            "catalogAcceptIncoming",
                            &format!("それでも受け取る側を第{next_ed}版として格納"),
                        ),
                );
            }
            CatalogRelation::Initial | CatalogRelation::FastForward => {
                let diff_rows = diffs
                    .iter()
                    .map(|r| {
                        let kind_lbl = if r.kind == "unit" { "機材" } else { "車両" };
                        format!(
                            "<tr><td><span class='pill'>{kind_lbl}</span> <b>{}</b><small>{}</small></td><td>{}</td><td><b>{}</b></td></tr>",
                            esc(&r.name),
                            esc(&r.id),
                            esc(&r.local_summary),
                            esc(&r.incoming_summary)
                        )
                    })
                    .collect::<String>();
                let diff_section = if !diffs.is_empty() {
                    format!(
                        "<h3 style='margin:12px 0 6px'>機材・車両ごとの変更点（{} 件）</h3>{}",
                        diffs.len(),
                        table("対象|現在の元表|受け取る元表", diff_rows)
                    )
                } else {
                    let preview_rows: String = arr(&self.pending_transfer.as_ref().unwrap().0["units"])
                        .iter()
                        .take(12)
                        .map(|u| {
                            format!(
                                "<tr><td><b>{}</b><small>{}</small></td><td>{} 点</td></tr>",
                                e(&u["name"]),
                                e(&u["id"]),
                                n(&u["stock"])
                            )
                        })
                        .collect();
                    format!(
                        "<p class='hint-box'>この端末の新しい大元（第1版）として格納します。内容を確認してください。</p>{}",
                        table("受け取る主な機材|保有総数", preview_rows)
                    )
                };
                modal(
                    "別の端末の元表を比較して受け取る",
                    format!(
                        "<p>上書きではなく、この端末の新しい版（<strong>第{next_ed}版</strong>）として安全に格納します。</p>\
                         {compare_grid}{diff_section}"
                    ),
                    b("close", "キャンセル")
                        + &btn(
                            "catalogAcceptIncoming",
                            &format!("受け取る元表を第{next_ed}版として格納"),
                            "primary",
                        ),
                );
            }
            CatalogRelation::Identical => {}
        }
        Ok(())
    }
    fn commit_transferred_catalog(&mut self, base: V, incoming_meta: CatalogMeta) -> R {
        need(
            self.catalog_ready && !self.catalog_busy,
            "元表の処理中です",
        )?;
        let edition = self
            .catalog_revision
            .checked_add(1)
            .ok_or("元表の版番号上限です")?;
        let mut ancestors = self.catalog_meta.ancestors.clone();
        if let Some(prev) = &self.confirmed_catalog {
            let ph = catalog_fingerprint(prev);
            if !ancestors.contains(&ph) {
                ancestors.push(ph);
            }
        }
        for h in &incoming_meta.ancestors {
            if !ancestors.contains(h) {
                ancestors.push(h.clone());
            }
        }
        if !incoming_meta.content_hash.is_empty() && !ancestors.contains(&incoming_meta.content_hash)
        {
            ancestors.push(incoming_meta.content_hash.clone());
        }
        let lineage = if !incoming_meta.lineage_id.is_empty() {
            incoming_meta.lineage_id.clone()
        } else if !self.catalog_meta.lineage_id.is_empty() {
            self.catalog_meta.lineage_id.clone()
        } else {
            new_id()
        };
        let next_meta = CatalogMeta {
            edition,
            updated_at: jst_now_iso(),
            device_id: device_id(),
            device_name: device_name(),
            lineage_id: lineage,
            content_hash: catalog_fingerprint(&base),
            ancestors,
        };
        let record = attach_catalog_meta(&base, &next_meta);
        let content = record.to_string();
        need(content.len() <= 8_000_000, "保有マスターは8 MBまでです")?;
        self.catalog_busy = true;
        close();
        toast("受け取った元表を格納しています…");
        spawn_local(async move {
            let res = catalog_io(Some(content)).await;
            event(move |app| {
                app.catalog_busy = false;
                res.map_err(|e| format!("元表を格納できませんでした。{e}"))?;
                app.catalog_revision = edition;
                app.revising_catalog = false;
                app.inventory_edited = false;
                app.pending_transfer = None;
                sync_catalog_meta_hint(&base, &next_meta);
                app.catalog_meta = next_meta;
                app.inventory = base.clone();
                app.confirmed_catalog = Some(base);
                app.render();
                toast(&format!(
                    "別の端末の元表を第{edition}版として格納しました（この端末が大元になりました）"
                ));
                Ok(())
            });
        });
        Ok(())
    }
    pub fn catalog_accept_incoming(&mut self) -> R {
        self.require_editor()?;
        let (incoming, inc_meta) = self
            .pending_transfer
            .take()
            .ok_or("受け取る元表が見つかりません")?;
        self.commit_transferred_catalog(incoming, inc_meta)
    }
    pub fn catalog_merge_apply(&mut self) -> R {
        self.require_editor()?;
        let (incoming, inc_meta) = self
            .pending_transfer
            .clone()
            .ok_or("受け取る元表が見つかりません")?;
        let local = self
            .confirmed_catalog
            .as_ref()
            .ok_or("現在の元表が見つかりません")?;
        let diffs = diff_catalogs(local, &incoming);
        let mut pick_incoming = std::collections::HashSet::new();
        for (idx, row) in diffs.iter().enumerate() {
            let sel = format!("dialog [name='mergePick_{idx}']:checked");
            if find(&sel).is_some_and(|el| prop(&el, "value") == "incoming") {
                pick_incoming.insert((row.kind.to_string(), row.id.clone()));
            }
        }
        let merged = merge_catalog_choices(local, &incoming, &pick_incoming)?;
        self.pending_transfer = None;
        self.commit_transferred_catalog(merged, inc_meta)
    }
    pub fn history(&self) -> String {
        let mut s = String::new();
        if self.sample_mode {
            s += "<section class='pad sample-banner' role='status'>\
                  <strong>見本お試しモード（保存は通常データから隔離されています）</strong>\
                  <p style='margin:6px 0 0'>ここでの「保存」や元表の操作は見本専用です。自分の案件・元表・通常の保存履歴には一切影響しません。<a class='link' href='./'>自分の機材で始める（通常画面へ）→</a></p>\
                  </section>";
        }
        s += &self.relay_panel();
        if is_master_app() && !self.sample_mode {
            s += &format!(
                "<section class='pad' id='macHistory'>\
                  <div class='bar'><h2>Mac ローカルフォルダ保存（マスター）</h2>{}</div>\
                  <p class='hint-box'>保存先：<code>{}</code>（右上の「保存」を押すと自動的にこのフォルダにも案件を保存します）</p>",
                b("masterOpenDir", "Finder で保存フォルダを開く"),
                esc(&self.master_dir)
            );
            if self.local_files.is_empty() {
                s += "<p style='margin-top:8px'>ローカルフォルダに保存された案件はまだありません。</p>";
            } else {
                for (i, row) in self.local_files.iter().enumerate() {
                    let kb = (n(&row["size_bytes"]) as f64 / 1024.0).ceil() as i64;
                    s += &format!(
                        "<div class='item'><span><b>{}</b> <small style='display:inline'>({kb} KB)</small></span>{}</div>",
                        e(&row["filename"]),
                        b(&format!("masterLoad:{i}"), "開く")
                    );
                }
            }
            s += "</section>";
        }
        let hist_title = if self.sample_mode {
            "見本専用の保存履歴（通常履歴には保存されません）"
        } else {
            "保存履歴"
        };
        s += &format!("<section class='pad'><h2>バックアップ・スタッフ画面の確認</h2><p>「保存」は案件・元表・積載計画をまとめてこの端末内へ記録します。発行済み案件の指揮権は引き継ぎ用コードで移します（引き継ぎコードでは元表は移りません）。</p><details id='backupTools'><summary>管理者用バックアップ・復旧</summary><p>バックアップから復元しても発行権限は移りません。元表の大元を別端末へ移す場合は「① 元表管理」の移動ボタンを使ってください。</p>{}{}</details><div class='tools'>{}<a class='link' href='?mode=viewer' target='_blank' rel='noopener'>スタッフ用画面（見本・変更不可）で開く ↗</a></div></section><section class='pad' id='hist'><h2>{hist_title}</h2>",b("export","案件バックアップを保存"),b("restore","案件バックアップを開く"),b("sample","架空例を開く"));
        let rows_list = if self.sample_mode {
            &self.sample_hist
        } else {
            &self.hist
        };
        for (i, row) in rows_list.iter().enumerate().rev() {
            let v = &row["s"];
            let is_sample_row = self.sample_mode || v["case_id"] == self.demo_id;
            let sample_tag = if is_sample_row {
                "<span class='pill'>見本</span> "
            } else {
                ""
            };
            let changed = v["trucks"] != self.s["trucks"]
                || arr(&v["units"])
                    .iter()
                    .map(|u| (&u["id"], &u["revision"]))
                    .ne(arr(&self.s["units"])
                        .iter()
                        .map(|u| (&u["id"], &u["revision"])));
            s += &format!(
                "<div class='item'><span>{sample_tag}{} 保存{}回目　{} {}</span><span class='tools'>{}{}</span></div>",
                e(&v["name"]),
                e(&v["version"]),
                e(&row["time"]),
                if changed {
                    "マスター版に差異"
                } else {
                    ""
                },
                b(&format!("open:{i}"), "開く"),
                b(&format!("removeVersion:{i}"), "この版を削除")
            );
        }
        if rows_list.is_empty() {
            s += "保存された版はありません"
        }
        s + "</section>" + STORAGE_GUIDE
    }
}
