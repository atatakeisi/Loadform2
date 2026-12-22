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
async fn catalog_io(save: Option<String>) -> R<Option<(V, u32)>> {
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
        Ok((load_catalog(data)?, edition as u32))
    })
    .transpose()
}
pub fn load_inventory() {
    spawn_local(async {
        let result = catalog_io(None).await;
        event(move |app| {
            let data = result.map_err(|e| {
                format!("元表を読み込めません。上書きを防ぐため保存を停止しました。{e}")
            })?;
            if let Some((base, edition)) = data {
                app.catalog_revision = edition;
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
                        toast(&format!("v{ver} をブラウザに保存しました"));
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
                    toast(&format!("v{version} をブラウザと Mac に保存しました"));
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
                        "v{version} はブラウザのみ保存済み。Mac 保存失敗：{e}"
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
impl App {
    pub fn catalog_action(&mut self, action: &str) -> R {
        self.run_catalog(action, false)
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
            let mut record = load_catalog(self.inventory.clone())?;
            let edition = self
                .catalog_revision
                .checked_add(1)
                .ok_or("元表の版番号上限です")?;
            record["edition"] = json!(edition);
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
                return self.ask_in_app(&format!("データ元表を第{edition}版として保存しますか？"),
                    &format!("機材 {} 種類・在庫 {stock} 点・登録車番 {cars} 台\n保存先　{place}\n\n格納後はこの版を編集できません。修正するときは新版を作成します。既存の案件と以前の版は変わりません。",units.len()),
                    "確定保存して格納", move |app| {
                        need(app.catalog_revision.checked_add(1) == Some(edition) && app.inventory == reviewed, "内容が変わりました。もう一度確認してください")?;
                        app.run_catalog("catalogSave", true)
                    });
            }
            Some(content)
        } else {
            None
        };
        let action_is_save = save.is_some();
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
        } else {
            toast("保有マスターを読み込んでいます…");
        }
        spawn_local(async move {
            let result = catalog_io(save).await;
            event(move |app| {
                app.catalog_busy = false;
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
                    let (base, edition) =
                        c.ok_or("先に「元表管理」で機材・車両を確定保存してください")?;
                    app.catalog_revision = edition;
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
                } else {
                    let (base, edition) = c.ok_or("保有マスターが未保存です")?;
                    let mut next = incorporate(snapshot, base.clone())?;
                    next["catalog_edition"] = json!(edition);
                    let adopt = move |app: &mut App| {
                        app.catalog_revision = edition;
                        app.revising_catalog = false;
                        app.confirmed_catalog = Some(base.clone());
                        app.inventory = base;
                    };
                    if next == app.s {
                        adopt(app);
                        toast("保有マスターは最新です");
                    } else {
                        return app.ask("全号車に最新の在庫・仕様と標準設置場所を取り込み、配置を再検証しますか？ 寸法変更時は再計算してください。", "取り込む", move |app| {
                            adopt(app);
                            app.replace(next,page,true);
                            app.render();
                            toast("取り込みました。寸法・仕様が変わった号車は再計算してください");
                            Ok(())
                        });
                    }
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
        self.saving = true;
        toast("案件を保存中です…");
        start(Action::Save(self.s.clone()), false);
        Ok(())
    }
    pub fn remove(&mut self, i: usize) -> R {
        let row = self.hist.get(i).ok_or("履歴なし")?;
        let key = id(&row["key"]) as u32;
        self.ask(
            &format!(
                "{} v{} を履歴から削除しますか？元に戻せません。",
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
    pub fn history(&self) -> String {
        let mut s = self.relay_panel();
        if is_master_app() {
            s += &format!(
                "<section class='pad' id='macHistory'>\
                  <div class='bar'><h2>Mac ローカルフォルダ保存（マスター）</h2>{}</div>\
                  <p class='hint-box'>保存先：<code>{}</code>（右上の「保存」を押すと自動的にこのフォルダにも JSON が記録されます）</p>",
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
        s += &format!("<section class='pad'><h2>バックアップ・子機モード確認</h2><p>「保存」は案件・マスター・積載計画をまとめてこのブラウザ内へ記録します。発行済み案件の指揮権は引き継ぎ用コードで移します。</p><details id='backupTools'><summary>管理者用バックアップ・復旧</summary><p>復元しても発行権限は移りません。</p>{}{}</details><div class='tools'>{}<a class='link' href='?mode=viewer' target='_blank' rel='noopener'>子機モード（変更不可）で開く ↗</a></div></section><section class='pad' id='hist'><h2>保存履歴</h2>",b("export","完全 JSON 出力"),b("restore","JSON 復元"),b("sample","架空例を開く"));
        for (i, row) in self.hist.iter().enumerate().rev() {
            let v = &row["s"];
            let changed = v["trucks"] != self.s["trucks"]
                || arr(&v["units"])
                    .iter()
                    .map(|u| (&u["id"], &u["revision"]))
                    .ne(arr(&self.s["units"])
                        .iter()
                        .map(|u| (&u["id"], &u["revision"])));
            s += &format!(
                "<div class='item'>{} v{}　{} {}{}{}</div>",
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
        if self.hist.is_empty() {
            s += "保存された版はありません"
        }
        s + "</section>" + STORAGE_GUIDE
    }
}
