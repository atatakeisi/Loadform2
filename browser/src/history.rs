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
        .open_with_u32("loadform", 1)?;
    let r = req.clone();
    let cb = Closure::<dyn FnMut()>::new(move || {
        let db: IdbDatabase = r.result().unwrap().unchecked_into();
        let params = IdbObjectStoreParameters::new();
        params.set_auto_increment(true);
        let _ = db.create_object_store_with_optional_parameters("versions", &params);
    });
    req.set_onupgradeneeded(Some(cb.as_ref().unchecked_ref()));
    let db = wait_req(&req).await?;
    req.set_onupgradeneeded(None);
    Ok(db.unchecked_into())
}
fn decode(v: &JsValue) -> Result<V, JsValue> {
    parse(&JSON::stringify(v)?.as_string().unwrap_or_default()).map_err(JsValue::from)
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
                        if prop(&v, "name") == t(&snapshot["name"]) {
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
                        a.render()
                    } else if initial && !a.hist.is_empty() && matches!(a.page, 0 | 8) && !a.dirty {
                        toast(&format!(
                            "初期デモを表示中です。保存・履歴に {} 件あります",
                            a.hist.len()
                        ))
                    }
                }
                Action::Save(copy) => {
                    if a.s == copy && !a.modified {
                        a.s["version"] = json!(ver);
                        a.dirty = false;
                        a.render()
                    }
                    toast(&format!("v{ver} を保存しました"));
                    start(Action::Read, false)
                }
                Action::Remove(k) => {
                    if a.hist.iter().any(|r| {
                        id(&r["key"]) == k as usize
                            && r["s"]["name"] == a.s["name"]
                            && r["s"]["version"] == a.s["version"]
                    }) {
                        a.dirty = true
                    }
                    start(Action::Read, false)
                }
            }
            Ok(())
        })
    })
}
pub fn refresh(initial: bool) {
    start(Action::Read, initial)
}
impl App {
    pub fn save(&mut self) -> R {
        if self.saving {
            return Ok(());
        }
        if self.modified {
            self.apply(false)?
        }
        self.saving = true;
        start(Action::Save(self.s.clone()), false);
        Ok(())
    }
    pub fn remove(&self, i: usize) -> R {
        let row = self.hist.get(i).ok_or("履歴なし")?;
        if confirm(&format!(
            "{} v{} を履歴から削除しますか？元に戻せません。",
            t(&row["s"]["name"]),
            row["s"]["version"]
        )) {
            start(Action::Remove(id(&row["key"]) as u32), false)
        }
        Ok(())
    }
    pub fn history(&self) -> String {
        let mut s=format!("<section class='pad'><h2>バックアップ</h2><p>「保存」は案件・マスター・積載計画をまとめてこのブラウザ内へ記録します。自動同期はされないため、別端末への移行や保管には完全 JSON を使ってください。</p><div class='tools'>{}{}{}</div></section><section class='pad' id='hist'><h2>保存履歴</h2>",b("export","完全 JSON 出力"),b("restore","JSON 復元"),b("sample","架空例を開く"));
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
