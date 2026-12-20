use super::*;
#[cfg(target_arch = "wasm32")]
use settings::plate;

#[derive(Default)]
pub struct RelayState {
    pub url: String,
    pub token: String,
    pub valid_until: String,
    pub share_url: String,
    pub line_text: String,
    pub server_date: String,
    pub expired_error: String,
    pub remote_events: Vec<V>,
    pub last_sync: String,
    pub polling: bool,
    pub poll_tick: u32,
}

#[cfg(target_arch = "wasm32")]
async fn relay_call(method: &str, args: &js_sys::Array) -> Result<JsValue, String> {
    let m = js_sys::Reflect::get(&win(), &"loadformRelay".into()).map_err(js_error)?;
    let f: js_sys::Function = js_sys::Reflect::get(&m, &method.into())
        .map_err(js_error)?
        .unchecked_into();
    let val = f.apply(&m, args).map_err(js_error)?;
    if val.is_instance_of::<js_sys::Promise>() {
        let p: js_sys::Promise = val.unchecked_into();
        wasm_bindgen_futures::JsFuture::from(p)
            .await
            .map_err(js_error)
    } else {
        Ok(val)
    }
}

pub fn saved_relay_url() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::Reflect::get(&win(), &"loadformRelay".into())
            .ok()
            .and_then(|m| {
                let f: js_sys::Function = js_sys::Reflect::get(&m, &"getSavedUrl".into())
                    .ok()?
                    .dyn_into()
                    .ok()?;
                f.call0(&m).ok()?.as_string()
            })
            .unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        String::new()
    }
}

fn default_valid_until(date: &str) -> String {
    let d = date.trim();
    if d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-' {
        format!("{d}T23:59:00+09:00")
    } else {
        String::new()
    }
}

#[cfg(target_arch = "wasm32")]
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
        会場：{} {}\n\
        指揮者：{}（{}）\n\
        トラック：\n{}\n\
        有効期限：{}\n\
        ▼ iPad / スマホで開く\n{}",
        t(&s["date"]),
        t(&s["time"]),
        t(&s["name"]),
        t(&s["venue"]),
        t(&s["address"]),
        t(&s["leader"]),
        t(&s["team"]),
        plates.join("\n"),
        valid_until,
        share_url
    )
}

#[cfg(target_arch = "wasm32")]
pub fn push_event(base_url: String, token: String, ev: V) {
    if base_url.is_empty() || token.is_empty() {
        return;
    }
    wasm_bindgen_futures::spawn_local(async move {
        let args = js_sys::Array::of3(&base_url.into(), &token.into(), &ev.to_string().into());
        let _ = relay_call("sendEvent", &args).await;
    });
}
#[cfg(not(target_arch = "wasm32"))]
pub fn push_event(_base_url: String, _token: String, _ev: V) {}

#[cfg(target_arch = "wasm32")]
pub fn load_remote_session(base_url: String, token: String) {
    wasm_bindgen_futures::spawn_local(async move {
        let args = js_sys::Array::of2(&base_url.clone().into(), &token.clone().into());
        let res = relay_call("fetchSession", &args).await;
        event(move |a| {
            let text = res?.as_string().ok_or("中継サーバー応答不正")?;
            let wrapped = parse(&text)?;
            let status = n(&wrapped["status"]);
            let data = &wrapped["data"];
            if status == 410 || data["expired"] == true {
                a.relay.expired_error = txt(&data["error"]);
                if a.relay.expired_error.is_empty() {
                    a.relay.expired_error = "この現場リンクは有効期限切れのため無効です".into();
                }
                a.render();
                return Ok(());
            }
            need(
                status == 200 && data["case_snapshot"].is_object(),
                &format!("現場データの取得に失敗しました（HTTP {status}）"),
            )?;
            let next = valid(data["case_snapshot"].clone())?;
            a.replace(next, 8, false);
            a.relay.url = base_url;
            a.relay.token = token;
            a.relay.valid_until = txt(&data["valid_until"]);
            a.relay.server_date = txt(&data["server_date_jst"]);
            a.relay.expired_error.clear();
            // 既存の進捗イベントを復元
            for ev in arr(&data["events"]) {
                if ev["type"] == "plate_verified" {
                    a.field.plate_verified = true;
                    a.field.staff = txt(&ev["staff_name"]);
                    a.field.plate_verified_at = txt(&ev["server_ts"]);
                } else if ev["type"] == "item_check" {
                    let ph = id(&ev["phase"]).min(1);
                    let idx = id(&ev["item_index"]);
                    if ev["checked"] == true {
                        a.field.checked[ph].insert(idx);
                        a.field.checked_meta[ph].insert(
                            idx,
                            (txt(&ev["staff_name"]), txt(&ev["server_ts"])),
                        );
                    } else {
                        a.field.checked[ph].remove(&idx);
                        a.field.checked_meta[ph].remove(&idx);
                    }
                } else if ev["type"] == "phase_completed" {
                    let ph = id(&ev["phase"]).min(1);
                    a.field.completed[ph] = true;
                }
                a.field.events.push(ev.clone());
            }
            a.render();
            toast("現場データを読み込みました（閲覧・チェック専用）");
            Ok(())
        });
    });
}
#[cfg(not(target_arch = "wasm32"))]
pub fn load_remote_session(_base_url: String, _token: String) {}

#[cfg(target_arch = "wasm32")]
pub fn poll_remote_events(base_url: String, token: String) {
    if base_url.is_empty() || token.is_empty() {
        return;
    }
    wasm_bindgen_futures::spawn_local(async move {
        let args = js_sys::Array::of2(&base_url.into(), &token.into());
        let Ok(res) = relay_call("pollEvents", &args).await else {
            return;
        };
        let Some(text) = res.as_string() else { return };
        let Ok(wrapped) = parse(&text) else { return };
        if n(&wrapped["status"]) != 200 {
            return;
        }
        let data = wrapped["data"].clone();
        event(move |a| {
            let prev_len = a.relay.remote_events.len();
            a.relay.remote_events = arr(&data["events"]).to_vec();
            a.relay.last_sync = txt(&data["server_now_jst"]);
            if a.relay.remote_events.len() > prev_len {
                if let Some(last) = a.relay.remote_events.last() {
                    let who = t(&last["staff_name"]);
                    let msg = match t(&last["type"]) {
                        "plate_verified" => format!("現場信号：{who} さんが車番確認を完了しました"),
                        "item_check" => format!(
                            "現場信号：{who} さんが {} をチェックしました",
                            t(&last["item_key"])
                        ),
                        "phase_completed" => format!("現場信号：{who} さんが全数チェックを完了しました！"),
                        _ => "現場から進捗を受信しました".into(),
                    };
                    toast(&msg);
                }
            }
            if a.page == 5 {
                a.render();
            }
            Ok(())
        });
    });
}
#[cfg(not(target_arch = "wasm32"))]
pub fn poll_remote_events(_base_url: String, _token: String) {}

impl App {
    pub fn relay_publish(&mut self) -> R {
        let base_url = input("relayUrl");
        need(
            base_url.starts_with("https://") || base_url.starts_with("http://"),
            "中継サーバー URL（https://...）を入力してください",
        )?;
        let _valid_until = input("relayValidUntil");
        #[cfg(target_arch = "wasm32")]
        {
            let valid_until = _valid_until;
            let _ = js_sys::Reflect::get(&win(), &"loadformRelay".into()).and_then(|m| {
                let f: js_sys::Function =
                    js_sys::Reflect::get(&m, &"setSavedUrl".into())?.unchecked_into();
                f.call1(&m, &base_url.clone().into())
            });
            let snapshot = serde_json::to_string(&self.s).unwrap_or_default();
            let base_clone = base_url.clone();
            let valid_clone = valid_until.clone();
            let public_base = if is_master_app() {
                "https://atatakeisi.github.io/Loadform2/".to_string()
            } else {
                let loc = win().location();
                format!(
                    "{}{}",
                    loc.origin().unwrap_or_default(),
                    loc.pathname().unwrap_or_default()
                )
            };
            wasm_bindgen_futures::spawn_local(async move {
                let args = js_sys::Array::of3(
                    &base_clone.clone().into(),
                    &snapshot.into(),
                    &valid_clone.into(),
                );
                let res = relay_call("publish", &args).await;
                event(move |a| {
                    let text = res?.as_string().ok_or("発行応答不正")?;
                    let wrapped = parse(&text)?;
                    let status = n(&wrapped["status"]);
                    let data = &wrapped["data"];
                    need(
                        status == 200 && data["token"].is_string(),
                        &format!("発行に失敗しました: {}", txt(&data["error"])),
                    )?;
                    let token = txt(&data["token"]);
                    let until = txt(&data["valid_until"]);
                    let enc_relay = String::from(js_sys::encode_uri_component(&base_clone));
                    let share_url = format!("{public_base}?session={token}&relay={enc_relay}");
                    a.relay.url = base_clone.clone();
                    a.relay.token = token.clone();
                    a.relay.valid_until = until.clone();
                    a.relay.share_url = share_url.clone();
                    a.relay.line_text = build_line_text(&a.s, &share_url, &until);
                    a.relay.polling = true;
                    a.relay.remote_events.clear();
                    a.render();
                    toast("現場用リンクを発行しました。LINE へ貼り付けて共有できます");
                    Ok(())
                });
            });
        }
        Ok(())
    }

    pub fn relay_copy_line(&self) -> R {
        need(!self.relay.line_text.is_empty(), "先に現場用リンクを発行してください")?;
        #[cfg(target_arch = "wasm32")]
        {
            let txt_copy = self.relay.line_text.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let args = js_sys::Array::of1(&txt_copy.into());
                if relay_call("copyText", &args).await.is_ok() {
                    toast("LINE 送付用テキストをコピーしました");
                }
            });
        }
        Ok(())
    }

    pub fn relay_copy_url(&self) -> R {
        need(!self.relay.share_url.is_empty(), "先に現場用リンクを発行してください")?;
        #[cfg(target_arch = "wasm32")]
        {
            let url_copy = self.relay.share_url.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let args = js_sys::Array::of1(&url_copy.into());
                if relay_call("copyText", &args).await.is_ok() {
                    toast("子機 URL だけをコピーしました");
                }
            });
        }
        Ok(())
    }

    pub fn relay_panel(&self) -> String {
        let cur_url = if self.relay.url.is_empty() {
            saved_relay_url()
        } else {
            self.relay.url.clone()
        };
        let default_until = if self.relay.valid_until.is_empty() {
            default_valid_until(t(&self.s["date"]))
        } else {
            self.relay.valid_until.clone()
        };
        let mut out = format!(
            "<section class='pad relay-panel'>\
              <div class='bar'><h2>現場へ発行（LINE 送付用リンク）＆ リアルタイム監視</h2><span class='pill'>4G / 5G 連携</span></div>\
              <p class='hint-box'>マスターで発行した URL を LINE 等で送ると、現場の iPad / スマホでは自動的に<strong>変更不可の子機モード</strong>で開き、チェックした瞬間にこちらへ進捗が届きます。</p>\
              <div class='form'>\
                <label>中継サーバー URL（Cloudflare Workers 等）<input name='relayUrl' type='text' placeholder='https://loadform2-relay.xxxx.workers.dev' value='{}'></label>\
                <label>有効終了日時（JST・過ぎると自動無効）<input name='relayValidUntil' type='text' placeholder='2027-07-25T05:00:00+09:00' value='{}'></label>\
              </div>\
              <div class='tools'>{}</div>",
            esc(&cur_url),
            esc(&default_until),
            btn("relayPublish", "現場用リンクを発行する", "primary")
        );

        if !self.relay.token.is_empty() {
            let verified_who = self
                .relay
                .remote_events
                .iter()
                .rev()
                .find(|e| e["type"] == "plate_verified")
                .map(|e| format!("{}（{}）", t(&e["staff_name"]), t(&e["server_ts"])))
                .unwrap_or_else(|| "未確認".into());
            let mut checked_set = std::collections::HashSet::new();
            for ev in &self.relay.remote_events {
                if ev["type"] == "item_check" {
                    let key = format!("{}:{}", id(&ev["phase"]), id(&ev["item_index"]));
                    if ev["checked"] == true {
                        checked_set.insert(key);
                    } else {
                        checked_set.remove(&key);
                    }
                }
            }
            let recent: String = self
                .relay
                .remote_events
                .iter()
                .rev()
                .take(5)
                .map(|ev| {
                    let desc = match t(&ev["type"]) {
                        "plate_verified" => "車番一致を確認".to_string(),
                        "item_check" => format!(
                            "{} {}",
                            t(&ev["item_key"]),
                            if ev["checked"] == true { "チェック済" } else { "解除" }
                        ),
                        "phase_completed" => "全数チェック完了".to_string(),
                        other => other.to_string(),
                    };
                    format!(
                        "<li><b>{}</b>：{} <small style='display:inline'>({})</small></li>",
                        e(&ev["staff_name"]),
                        esc(&desc),
                        e(&ev["server_ts"])
                    )
                })
                .collect();

            out += &format!(
                "<div class='relay-issued'>\
                  <div class='bar'><b>発行済み（自動監視中・5秒ごと更新）</b><div class='tools'>{}{}{}{}<a class='link' href='{}' target='_blank' rel='noopener'>子機画面を開く ↗</a></div></div>\
                  <label>子機 URL（ブラウザにそのまま貼れます）<input type='text' readonly value='{}'></label>\
                  <label>LINE 貼り付け用テキスト<textarea readonly rows='6'>{}</textarea></label>\
                  <div class='relay-status-grid'>\
                    <div><small>車番確認</small><b>{}</b></div>\
                    <div><small>チェック済み</small><b>{} 件</b></div>\
                    <div><small>受信イベント総数</small><b>{} 件</b></div>\
                    <div><small>最終同期</small><b>{}</b></div>\
                  </div>\
                  {}\
                </div>",
                btn("relayCopyUrl", "URL だけコピー", "primary"),
                b("relayCopy", "LINE 用テキストをコピー"),
                b("relayPollNow", "今すぐ更新"),
                "",
                esc(&self.relay.share_url),
                esc(&self.relay.share_url),
                esc(&self.relay.line_text),
                esc(&verified_who),
                checked_set.len(),
                self.relay.remote_events.len(),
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
