use super::*;
use settings::plate;

#[derive(Default)]
pub struct RelayState {
    pub token: String,
    key: String,
    pub blocked: String,
    pub busy: bool,
    share_url: String,
    field_code: String,
    valid_until: String,
    line_text: String,
    pub server_date: String,
    events: Vec<V>,
    pending: Vec<V>,
    last_sync: String,
    status: String,
    revision: i64,
    next_poll: f64,
    deadline: f64,
    refresh: bool,
}
pub fn valid_token(value: &str) -> bool {
    value.len() == 32
        && value
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}
fn bridge() -> R<JsValue> {
    js_sys::Reflect::get(&win(), &"loadformRelay".into()).map_err(js_error)
}
pub fn base_url() -> String {
    bridge().map(|v| prop(&v, "base")).unwrap_or_default()
}
fn call(method: &str, args: &js_sys::Array) -> R<JsValue> {
    let m = bridge()?;
    let f: js_sys::Function = js_sys::Reflect::get(&m, &method.into())
        .map_err(js_error)?
        .dyn_into()
        .map_err(js_error)?;
    f.apply(&m, args).map_err(js_error)
}
async fn request(method: &str, args: &js_sys::Array) -> R<V> {
    let p: js_sys::Promise = call(method, args)?.dyn_into().map_err(js_error)?;
    let result = wasm_bindgen_futures::JsFuture::from(p)
        .await
        .map_err(|_| "通信できません。接続を確認してください".to_string())?;
    parse(&result.as_string().ok_or("応答不正")?)
}
fn outbox(id: &str) -> R<Vec<V>> {
    let raw = call("pending", &js_sys::Array::of1(&id.into()))?
        .as_string()
        .ok_or("未送信データを読み取れません")?;
    serde_json::from_str(&raw).map_err(|_| "未送信データを読み取れません".into())
}
fn default_valid_until(date: &str) -> String {
    let d = date.trim();
    if d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-' {
        format!("{d}T23:59:00+09:00")
    } else {
        String::new()
    }
}

fn build_line_text(s: &V, share_url: &str, valid_until: &str) -> String {
    let mut plates = vec![];
    for (idx, d) in arr(&s["dispatches"]).iter().enumerate() {
        let tr = truck_by_id(s, t(&d["vehicle"]));
        let lbl = if t(&d["label"]).is_empty() {
            format!("{}号車", idx + 1)
        } else {
            txt(&d["label"])
        };
        plates.push(format!("・{lbl}：{}", plate(tr)));
    }
    format!(
        "【Loadform 2 現場確認リンク（閲覧・チェック専用）】\n\
        日付：{} {}\n\
        フェス：{}\n\
        会場：{}\n\
        指揮者：{}（{}）\n\
        トラック：\n{}\n\
        有効期限：{}\n\
        確認コードは別途お知らせします。\n\
        ▼ iPad / スマホで開く\n{}",
        t(&s["date"]),
        t(&s["time"]),
        t(&s["name"]),
        t(&s["venue"]),
        t(&s["leader"]),
        t(&s["team"]),
        plates.join("\n"),
        valid_until,
        share_url
    )
}

impl App {
    fn set_clock(&mut self, data: &V, start: f64) -> R {
        need(n(&data["remaining_ms"]) > 0, "有効期限を確認できません")?;
        self.relay.deadline = start + n(&data["remaining_ms"]) as f64;
        self.relay.server_date = txt(&data["server_date_jst"]);
        self.relay.last_sync = txt(&data["server_now_jst"]);
        Ok(())
    }
    pub fn open_session(&mut self) -> R {
        let key = input("sessionCode");
        let token = self.relay.token.clone();
        need(
            self.viewer_only
                && !self.relay.busy
                && !self.relay.blocked.is_empty()
                && valid_token(&token)
                && valid_token(&key),
            "確認コードを確認してください",
        )?;
        self.relay.busy = true;
        self.relay.blocked = "読み込み中…".into();
        self.render();
        let gen = self.generation;
        wasm_bindgen_futures::spawn_local(async move {
            let start = js_sys::Date::now();
            let res = request(
                "open",
                &js_sys::Array::of2(&token.clone().into(), &key.clone().into()),
            )
            .await;
            event(move |a| {
                if a.generation != gen {
                    return Ok(());
                }
                a.relay.busy = false;
                let result = (|| -> R {
                    let response = res?;
                    let data = &response["data"];
                    need(response["status"] == 200, t(&data["error"]))?;
                    let next = import_snapshot(data["case_snapshot"].clone())?;
                    need(
                        n(&data["remaining_ms"]) > 0 && data["events"].is_array(),
                        "現場データが不正です",
                    )?;
                    let pending = outbox(&token)?;
                    a.replace(next, 8, false);
                    a.relay.token = token;
                    a.relay.key = key;
                    a.relay.pending = pending;
                    a.set_clock(data, start)?;
                    a.relay.events = arr(&data["events"]).to_vec();
                    a.relay.revision = n(&data["revision"]);
                    a.restore_progress();
                    Ok(())
                })();
                if let Err(err) = result {
                    a.relay.blocked = format!("現場データを開けません。{err}");
                }
                a.render();
                Ok(())
            });
        });
        Ok(())
    }
    pub fn restore_progress(&mut self) {
        if !self.viewer_only || self.relay.key.is_empty() {
            return;
        }
        let items = units(&self.s);
        let events: Vec<_> = self
            .relay
            .events
            .iter()
            .chain(self.relay.pending.iter())
            .filter(|ev| {
                ev["session_id"] == self.relay.token
                    && ev["case_id"] == self.s["case_id"]
                    && ev["case_version"] == self.s["version"]
                    && ev["dispatch_id"] == dispatch_id(&self.s)
                    && ev["vehicle_id"] == self.s["vehicle"]
            })
            .cloned()
            .collect();
        let full = planning::full(self.current()) && !items.is_empty();
        let field = &mut self.field;
        if field.events != events {
            field.missing_alert.clear();
        }
        field.checked = Default::default();
        field.checked_meta = Default::default();
        field.completed = [false; 2];
        field.events = events;
        // A remote confirmation is never a credential for this device.
        for ev in &field.events {
            if !range(&ev["phase"], 0, 1) {
                continue;
            }
            let ph = id(&ev["phase"]);
            if ev["type"] == "item_check" {
                let i = id(&ev["item_index"]);
                if !items.get(i).is_some_and(|u| u["key"] == ev["item_key"]) {
                    continue;
                }
                field.completed[ph] = false;
                if ev["checked"] == true {
                    field.checked[ph].insert(i);
                    field.checked_meta[ph]
                        .insert(i, (txt(&ev["staff_name"]), txt(&ev["server_ts"])));
                } else {
                    field.checked[ph].remove(&i);
                    field.checked_meta[ph].remove(&i);
                }
            } else if ev["type"] == "phase_completed" {
                field.completed[ph] =
                    full && ev["seq"].is_u64() && field.checked[ph].len() == items.len();
            }
        }
    }
    pub fn record_event(&mut self, mut ev: V) -> R {
        ev["dispatch_id"] = json!(dispatch_id(&self.s));
        ev["vehicle_id"] = self.s["vehicle"].clone();
        ev["case_version"] = self.s["version"].clone();
        ev["case_id"] = self.s["case_id"].clone();
        ev["event_id"] = json!(new_id());
        if self.viewer_only && !self.relay.token.is_empty() {
            ev["session_id"] = json!(self.relay.token);
            let mut payload = ev.clone();
            // Keep photo filenames on the device as well as the image itself.
            payload.as_object_mut().unwrap().remove("photo_meta");
            payload["gate_id"] = json!(self.field.gate_id);
            let args = js_sys::Array::of2(
                &self.relay.token.clone().into(),
                &payload.to_string().into(),
            );
            if call("enqueue", &args).is_err() {
                if ev["type"] == "plate_verified" {
                    self.field.plate_verified = false;
                }
                self.restore_progress();
                self.render();
                return Err(
                    "端末に保存できません。空き容量とブラウザ設定を確認してください".into(),
                );
            }
            self.relay.status.clear();
            self.relay.pending.push(ev.clone());
            self.relay.refresh = true;
        }
        self.field.events.push(ev);
        Ok(())
    }
    pub fn sync_status(&self) -> String {
        if !self.viewer_only || self.relay.key.is_empty() {
            return "<p class='hint-box'>端末内の確認用です。中継サーバーへの送信は現場リンクから行ってください。</p>".into();
        }
        let r = &self.relay;
        let message = if !r.status.is_empty() {
            format!("{}（未送信 {} 件）", r.status, r.pending.len())
        } else if !r.pending.is_empty() {
            format!(
                "{} {} 件",
                if r.busy { "送信中" } else { "未送信" },
                r.pending.len()
            )
        } else {
            "同期済み".into()
        };
        format!(
            "<div class='bar' id='syncStatus' role='status'><b>{}</b>{}</div>",
            esc(&message),
            b("relayPollNow", "再同期")
        )
    }
    pub fn relay_tick(&mut self) {
        if self.relay.key.is_empty() {
            return;
        }
        let now = js_sys::Date::now();
        if self.relay.deadline > 0. && now >= self.relay.deadline {
            self.expire_session();
        } else if !self.relay.busy && (self.relay.refresh || self.relay.next_poll <= now) {
            self.poll_session();
        }
    }
    fn expire_session(&mut self) {
        if self.viewer_only {
            self.invalidate_plan();
            close();
            self.reset_step();
            self.relay.blocked =
                "現場リンクの期限が切れました。新しいリンクを取得してください。".into();
        } else {
            self.detach_session();
        }
        self.render();
        toast("現場リンクは無効です。同期を停止しました");
    }
    pub fn poll_session(&mut self) {
        if self.relay.key.is_empty() || self.relay.busy {
            return;
        }
        self.relay.busy = true;
        self.relay.refresh = false;
        let gen = self.generation;
        let token = self.relay.token.clone();
        let key = self.relay.key.clone();
        let revision = self.relay.revision.to_string();
        let viewer = self.viewer_only;
        if viewer && !self.relay.pending.is_empty() {
            text("#syncStatus b", "送信中");
        }
        wasm_bindgen_futures::spawn_local(async move {
            let start = js_sys::Date::now();
            let args = js_sys::Array::of3(&token.clone().into(), &key.into(), &revision.into());
            let res = request(if viewer { "sync" } else { "monitor" }, &args).await;
            event(move |a| {
                if gen != a.generation {
                    return Ok(());
                }
                a.relay.busy = false;
                a.relay.next_poll = js_sys::Date::now() + 5000.;
                let result = (|| -> R {
                    let response = res?;
                    if response["status"] == 410 || response["status"] == 401 {
                        a.expire_session();
                        return Ok(());
                    }
                    let data = &response["data"];
                    need(
                        response["status"] == 200 && data["revision"].is_i64(),
                        "同期失敗。自動再試行します",
                    )?;
                    a.set_clock(data, start)?;
                    if viewer {
                        a.relay.pending = outbox(&token)?;
                    }
                    if data["events"].is_array() {
                        a.relay.events = arr(&data["events"]).to_vec();
                        a.relay.revision = n(&data["revision"]);
                    }
                    if !t(&data["rejected"]).is_empty() {
                        a.relay.status = format!("送信拒否：{}", t(&data["rejected"]));
                        toast(&a.relay.status);
                        a.field.plate_verified = false;
                    } else if !a.relay.status.starts_with("送信拒否") {
                        a.relay.status.clear();
                    }
                    a.restore_progress();
                    Ok(())
                })();
                if let Err(msg) = result {
                    a.relay.status = msg
                }
                if a.page == 5 || (viewer && a.page == 7 && !a.relay.key.is_empty()) {
                    if viewer
                        && !a.field.plate_verified
                        && find("[name=fieldStaff]:focus").is_some()
                    {
                        if !a.relay.status.is_empty() {
                            text("#syncStatus b", &a.relay.status);
                        }
                    } else {
                        a.render();
                    }
                }
                Ok(())
            })
        });
    }

    pub fn relay_publish(&mut self) -> R {
        self.require_editor()?;
        need(
            !base_url().is_empty() && !self.relay.busy && self.relay.token.is_empty(),
            "中継設定を確認してください",
        )?;
        let next = valid(self.s.clone())?;
        need(
            arr(&next["dispatches"]).iter().all(|d| {
                let c = &d["choices"][id(&d["selected"])];
                planning::full(c)
                    && !arr(&c["plan"]["boxes"]).is_empty()
                    && !t(&truck_by_id(&next, t(&d["vehicle"]))["plate"])
                        .trim()
                        .is_empty()
            }),
            "全号車の車番登録・全数配置・検証が必要です",
        )?;
        let key = input("publishKey");
        need(key.len() >= 32, "発行キーを入力してください")?;
        let until = input("relayValidUntil");
        self.relay.busy = true;
        self.render();
        let gen = self.generation;
        wasm_bindgen_futures::spawn_local(async move {
            let args = js_sys::Array::of3(&key.into(), &next.to_string().into(), &until.into());
            let response = request("publish", &args).await;
            event(move |a| {
                if a.generation != gen {
                    return Ok(());
                }
                a.relay.busy = false;
                a.render();
                let res = response?;
                let data = &res["data"];
                need(
                    res["status"] == 200,
                    &format!("発行失敗：{}", txt(&data["error"])),
                )?;
                need(
                    ["token", "field_code", "monitor_key"]
                        .iter()
                        .all(|k| valid_token(t(&data[*k]))),
                    "発行応答不正",
                )?;
                let public_base = if is_master_app() {
                    "https://atatakeisi.github.io/Loadform2/".to_string()
                } else {
                    let loc = win().location();
                    format!(
                        "{}{}",
                        loc.origin().map_err(js_error)?,
                        loc.pathname().map_err(js_error)?
                    )
                };
                a.relay.token = txt(&data["token"]);
                a.relay.key = txt(&data["monitor_key"]);
                a.relay.field_code = txt(&data["field_code"]);
                a.relay.valid_until = txt(&data["valid_until"]);
                a.relay.share_url = format!("{public_base}?session={}", a.relay.token);
                a.relay.line_text =
                    build_line_text(&next, &a.relay.share_url, &a.relay.valid_until);
                a.render();
                Ok(())
            });
        });
        Ok(())
    }
    pub fn relay_copy_line(&self) -> R {
        need(
            !self.relay.line_text.is_empty(),
            "先に現場用リンクを発行してください",
        )?;
        #[cfg(target_arch = "wasm32")]
        {
            let txt_copy = self.relay.line_text.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let args = js_sys::Array::of1(&txt_copy.into());
                if clipboard(&args).await {
                    toast("LINE 送付用テキストをコピーしました");
                }
            });
        }
        Ok(())
    }

    pub fn relay_copy_url(&self) -> R {
        need(
            !self.relay.share_url.is_empty(),
            "先に現場用リンクを発行してください",
        )?;
        #[cfg(target_arch = "wasm32")]
        {
            let url_copy = self.relay.share_url.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let args = js_sys::Array::of1(&url_copy.into());
                if clipboard(&args).await {
                    toast("子機 URL だけをコピーしました");
                }
            });
        }
        Ok(())
    }

    pub fn relay_panel(&self) -> String {
        let base = base_url();
        if base.is_empty() {
            return "<section class='pad'><h2>現場リンク</h2><p>中継先は未設定です。ローカル試験は node relay/local-dev.mjs で起動してください。</p></section>".into();
        }
        let mut out = format!(
            "<section class='pad relay-panel'><h2>現場リンクの発行と進捗確認</h2><p>{}</p>",
            esc(&base)
        );
        if self.relay.token.is_empty() {
            let until = default_valid_until(t(&self.s["date"]));
            out+=&format!("<div class='form'><label>有効期限（JST・366日以内）<input name='relayValidUntil' value='{}' placeholder='2027-07-25T05:00:00+09:00'></label><label>発行キー<input name='publishKey' type='password' autocomplete='off'></label></div>{}",esc(&until),if self.relay.busy {"発行中…".into()}else{btn("relayPublish","現場リンクを発行","primary")});
        } else {
            out+=&format!("<p class='hint-box'>確認コードはURLと別の手段で担当者に伝えてください。監視終了後も発行済みリンクは期限まで有効です。</p><label>確認コード<input name='fieldCode' readonly value='{}'></label><p role='alert'>{}</p>",esc(&self.relay.field_code),esc(&self.relay.status));
        }
        if !self.relay.token.is_empty() {
            let verified_who = self
                .relay
                .events
                .iter()
                .rev()
                .find(|e| e["type"] == "plate_verified" && e["dispatch_id"] == dispatch_id(&self.s))
                .map(|e| format!("{}（{}）", t(&e["staff_name"]), t(&e["server_ts"])))
                .unwrap_or_else(|| "未確認".into());
            let mut checked_set = std::collections::HashSet::new();
            for ev in &self.relay.events {
                if ev["type"] == "item_check" {
                    let key = format!(
                        "{}:{}:{}",
                        t(&ev["dispatch_id"]),
                        id(&ev["phase"]),
                        t(&ev["item_key"])
                    );
                    if ev["checked"] == true {
                        checked_set.insert(key);
                    } else {
                        checked_set.remove(&key);
                    }
                }
            }
            let recent: String = self
                .relay
                .events
                .iter()
                .rev()
                .take(5)
                .map(|ev| {
                    let desc = match t(&ev["type"]) {
                        "plate_verified" => "車番一致を確認".to_string(),
                        "item_check" => format!(
                            "{} {}",
                            t(&ev["item_key"]),
                            if ev["checked"] == true {
                                "チェック済"
                            } else {
                                "解除"
                            }
                        ),
                        "phase_completed" => "全数チェック完了".to_string(),
                        other => other.to_string(),
                    };
                    format!(
                        "<li><b>{}</b>：{} <small style='display:inline'>({})</small></li>",
                        e(&ev["staff_name"]),
                        format_args!("{}　{}", e(&ev["vehicle_id"]), esc(&desc)),
                        e(&ev["server_ts"])
                    )
                })
                .collect();

            out += &format!(
                "<div class='relay-issued'>\
                  <div class='bar'><b>発行済み（自動監視中・5秒ごと更新）</b><div class='tools'>{}{}{}{}<a class='link' href='{}' target='_blank' rel='noopener noreferrer'>子機画面を開く ↗</a></div></div>\
                  <label>子機 URL（ブラウザにそのまま貼れます）<input type='text' readonly value='{}'></label>\
                  <label>LINE 貼り付け用テキスト<textarea readonly rows='6'>{}</textarea></label>\
                  <div class='relay-status-grid'>\
                    <div><small>選択号車の車番確認</small><b>{}</b></div>\
                    <div><small>全号車のチェック済み</small><b>{} 件</b></div>\
                    <div><small>受信イベント総数</small><b>{} 件</b></div>\
                    <div><small>最終同期</small><b>{}</b></div>\
                  </div>\
                  {}\
                </div>",
                btn("relayCopyUrl", "URL だけコピー", "primary"),
                b("relayCopy", "LINE 用テキストをコピー"),
                b("relayPollNow", "今すぐ更新"),
                b("relayStop","監視を終了"),
                esc(&self.relay.share_url),
                esc(&self.relay.share_url),
                esc(&self.relay.line_text),
                esc(&verified_who),
                checked_set.len(),
                self.relay.revision,
                if self.relay.last_sync.is_empty() {
                    "待機中".into()
                } else {
                    esc(&self.relay.last_sync)
                },
                if recent.is_empty() {
                    "<p class='hint-box'>現場からのチェック信号を待機中です…</p>".into()
                } else {
                    format!("<ul class='relay-log'>{recent}</ul>")
                }
            );
        }
        out + "</section>"
    }
}

#[cfg(target_arch = "wasm32")]
async fn clipboard(args: &js_sys::Array) -> bool {
    if let Ok(p) = call("copyText", args) {
        if wasm_bindgen_futures::JsFuture::from(p.unchecked_into::<js_sys::Promise>())
            .await
            .is_ok()
        {
            return true;
        }
    }
    toast("コピーに失敗しました。テキストを選択してコピーしてください");
    false
}
