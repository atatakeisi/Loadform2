use super::*;

// Manual verification window, configurable via <meta name="check-window-minutes">.
const CHECK_WINDOW_MS: f64 = 3.0 * 60_000.0;
fn check_window_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(m) = find("meta[name='check-window-minutes']")
            .and_then(|e| e.get_attribute("content"))
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|&v| v.is_finite() && (0.1..=60.0).contains(&v))
        {
            return m * 60_000.0;
        }
    }
    CHECK_WINDOW_MS
}

#[derive(Default)]
pub struct RelayState {
    pub token: String,
    pub case_id: String,
    key: String,
    pub blocked: String,
    pub busy: bool,
    share_url: String,
    issued_caption: String,
    field_code: String,
    valid_until: String,
    line_text: String,
    pub server_date: String,
    pub edition: i64,
    pub updated_at: String,
    pub update_notice: String,
    published_sig: String,
    events: Vec<V>,
    pending: Vec<V>,
    last_sync: String,
    status: String,
    revision: i64,
    deadline: f64,
    verified_at: f64,
    offline: bool,
    stale_minute: Option<u64>,
    pub changed_trucks: Vec<String>,
    refresh: bool,
    pub(super) confirmed_sig: String,
    copied_line: bool,
    copied_url: bool,
    copied_code: bool,
}
pub fn key_status() {
    let key = input("publishKey");
    text(
        "#keyStatus",
        if key.is_empty() {
            ""
        } else if valid_key(&key) {
            "✓ 発行キー入力済み"
        } else {
            "空白を含まない半角英数字・記号32〜256文字で入力してください"
        },
    );
}
fn valid_key(key: &str) -> bool {
    (32..=256).contains(&key.len()) && key.bytes().all(|c| c.is_ascii_graphic())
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

pub(crate) fn readable_jst(value: &str) -> String {
    if value.ends_with("+09:00") && value.get(10..11) == Some("T") {
        if let (Some(date), Some(time)) = (value.get(..10), value.get(11..16)) {
            return format!(
                "{}日 {}分（日本時間）",
                date.replacen('-', "年", 1).replace('-', "月"),
                time.replace(':', "時")
            );
        }
    }
    value.to_owned()
}
fn issued_caption(s: &V, edition: i64) -> String {
    format!(
        "<div class='issued-caption'><b>{} ｜ {}</b><br>{} ・ 第{}版</div>",
        e(&s["name"]),
        e(&s["venue"]),
        e(&s["date"]),
        edition.max(1)
    )
}

fn build_line_text(s: &V, share_url: &str, valid_until: &str, edition: i64) -> String {
    let mut plates = vec![];
    for (idx, d) in arr(&s["dispatches"]).iter().enumerate() {
        let lbl = if t(&d["label"]).is_empty() {
            format!("{}号車", idx + 1)
        } else {
            txt(&d["label"])
        };
        plates.push(format!("・{lbl}：{}", dispatch_plate(s, d)));
    }
    let ed = edition.max(1);
    let head = if ed > 1 {
        format!(
            "【Loadform 2 計画更新のお知らせ（第{ed}版）】\n\
            指揮者が計画を更新しました。同じリンクを開き「最新を確認」を押してください。"
        )
    } else {
        "【Loadform 2 スタッフ用指示書】".to_string()
    };
    format!(
        "{head}\n\
        版数：第{ed}版\n\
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
        readable_jst(valid_until),
        share_url
    )
}

impl App {
    pub fn relay_needs_update(&self) -> bool {
        !self.relay.token.is_empty()
            && !self.viewer_only
            && self.relay.published_sig != self.case_confirm_sig()
    }
    pub fn staff_session(&self) -> bool {
        self.viewer_only && !self.relay.key.is_empty()
    }
    fn elapsed_ms(&self) -> f64 {
        js_sys::Date::now() - self.relay.verified_at
    }
    pub fn stale(&self) -> bool {
        self.staff_session()
            && (self.relay.offline
                || !(0.0..check_window_ms()).contains(&self.elapsed_ms())
                || js_sys::Date::now() >= self.relay.deadline)
    }
    pub fn mark_offline(&mut self) {
        if self.staff_session() {
            self.relay.offline = true;
            self.relay.refresh = false;
            self.render();
        }
    }
    pub fn confirmed_time(&self) -> String {
        self.relay
            .last_sync
            .get(11..16)
            .unwrap_or("--:--")
            .replace(':', "時")
            + "分"
    }
    pub fn freshness_banner(&self) -> String {
        if !self.stale() {
            return String::new();
        }
        let mins = (self.elapsed_ms() / 60000.).max(0.) as u64;
        let warning = if self.relay.offline && mins == 0 {
            "通信が切れているため最新の指示を確認できません。新しい指示があるかもしれません。通信できる場所で最新を確認してください。指揮者にも連絡してください。".to_string()
        } else if self.relay.offline {
            format!("最後の確認から{mins}分過ぎました。通信できる場所で最新を確認してください。指揮者にも連絡してください。")
        } else {
            format!("最後の確認から{mins}分過ぎました。新しい指示があるかもしれません。作業を続ける前に最新を確認してください。")
        };
        format!(
            "<div class='freshness' role='alert'><b>未確認のまま閲覧中</b> {} {}</div>",
            warning,
            btn(
                "relayPollNow",
                if self.relay.busy {
                    "確認中…"
                } else {
                    "最新を確認する"
                },
                "primary"
            )
        )
    }
    pub fn check_write_allowed(&self) -> R {
        need(
            !self.stale() && self.relay.update_notice.is_empty(),
            "作業を止めて最新の指示を確認してください",
        )
    }
    fn revision_summary(&self, next: &V, edition: i64) -> (String, Vec<String>) {
        let mut lines = vec![format!("第{edition}版になりました。")];
        let mut changed = Vec::new();
        let old = arr(&self.s["dispatches"]);
        for d in arr(&next["dispatches"]) {
            let label = txt(&d["label"]);
            let mut details = Vec::new();
            if let Some(prev) = old.iter().find(|v| v["id"] == d["id"]) {
                let before = dispatch_plate(&self.s, prev);
                let after = dispatch_plate(next, d);
                if before != after {
                    details.push(format!("車番が {before} から {after} に変わりました"));
                }
                if prev["vehicle"] != d["vehicle"] {
                    details.push("車種変更".into());
                }
                if prev["q"] != d["q"] {
                    details.push("機材・数量変更".into());
                }
                if prev["choices"][id(&prev["selected"])]["plan"]
                    != d["choices"][id(&d["selected"])]["plan"]
                {
                    details.push("積載配置・手順の変更".into());
                }
            } else {
                details.push("号車追加".into());
            }
            if !details.is_empty() {
                changed.push(txt(&d["id"]));
                lines.push(format!("{label}　{}", details.join("／")));
            }
        }
        for prev in old {
            if !arr(&next["dispatches"])
                .iter()
                .any(|v| v["id"] == prev["id"])
            {
                lines.push(format!("{} は今回の指示から外れました", t(&prev["label"])));
            }
        }
        for (k, title) in [
            ("date", "日付"),
            ("time", "時刻"),
            ("venue", "会場"),
            ("address", "住所"),
            ("name", "案件名"),
            ("leader", "指揮者"),
            ("venue_layout", "設置順・見取り図"),
        ] {
            if self.s[k] != next[k] {
                lines.push(format!("{title}が変更されました。"));
            }
        }
        if self.staff_checks() {
            lines.push(
            "全号車のチェックをリセットしました。担当者名の入力と車番確認からやり直してください。"
                .into(),
        );
        } else {
            lines.push("新しい指示書の号車と順番を確認してください。".into());
        }
        (lines.join("\n"), changed)
    }
    pub fn viewer_sync_controls(&self) -> String {
        if !self.staff_session() || self.stale() {
            return String::new();
        }
        let ed = self.relay.edition.max(1);
        let pending = if self.relay.pending.is_empty() {
            String::new()
        } else {
            format!(
                "<span class='notice'>未送信 {} 件</span>",
                self.relay.pending.len()
            )
        };
        format!(
            "<div class='viewer-sync-bar'>\
              <span class='pill'>第{ed}版｜{}に確認済み</span>\
              {pending}\
              {}\
            </div>",
            self.confirmed_time(),
            btn(
                "relayPollNow",
                if self.relay.busy {
                    "確認中…"
                } else {
                    "🔄 最新を確認"
                },
                "tactile-sync-btn"
            )
        )
    }
    pub fn update_banner(&self) -> String {
        if !self.staff_session() || self.relay.changed_trucks.is_empty() {
            return String::new();
        }
        let names = arr(&self.s["dispatches"])
            .iter()
            .filter(|d| self.relay.changed_trucks.contains(&txt(&d["id"])))
            .map(|d| txt(&d["label"]))
            .collect::<Vec<_>>();
        format!(
            "<div class='changed-plan'>第{}版で変更　{}　車番と作業手順を確認してください。</div>",
            self.relay.edition,
            esc(&names.join("・"))
        )
    }
    fn case_confirm_sig(&self) -> String {
        // All dispatches are already synchronized. Ignore only the active edit
        // buffer and the local save counter when checking the reviewed content.
        let mut snapshot = self.s.clone();
        for k in [
            "version",
            "active_dispatch",
            "choices",
            "selected",
            "vehicle",
            "entry",
            "extra",
            "edges",
        ] {
            snapshot.as_object_mut().unwrap().remove(k);
        }
        for u in snapshot["units"].as_array_mut().unwrap() {
            u.as_object_mut().unwrap().remove("q");
        }
        snapshot.to_string()
    }
    fn dispatches_ready(&self) -> bool {
        self.preparation_issue().is_none()
    }
    fn saved_for_field(&self) -> bool {
        !self.dirty
            && !self.modified
            && !self.saving
            && self.saved_version.as_ref().is_some_and(|(case, version)| {
                self.s["case_id"] == *case && self.s["version"] == *version
            })
            && !self
                .local_failures
                .iter()
                .any(|v| v["case_id"] == self.s["case_id"] && v["version"] == self.s["version"])
    }
    pub fn relay_review_modal(&self) -> R {
        self.require_editor()?;
        need(
            self.dispatches_ready(),
            "先に全号車の車番登録・全数配置・検証を完了してください",
        )?;
        let s = &self.s;
        let date_disp = format!("{} {}", t(&s["date"]), t(&s["time"]))
            .trim()
            .to_string();
        let mut trucks_html = String::new();
        for (idx, d) in arr(&s["dispatches"]).iter().enumerate() {
            let tr = truck_by_id(s, t(&d["vehicle"]));
            let lbl = if t(&d["label"]).is_empty() {
                format!("{}号車", idx + 1)
            } else {
                txt(&d["label"])
            };
            let count: i64 = arr(&s["units"])
                .iter()
                .map(|u| d["q"].get(t(&u["id"])).map(n).unwrap_or(0))
                .sum();
            trucks_html += &format!(
                "<div class='review-truck'><div>{}<small>{} · {count}点　配置OK</small></div>\
                <div class='review-plate'>{}</div></div>",
                esc(&lbl),
                e(&tr["name"]),
                field::format_plate_html(dispatch_plate(s, d))
            );
        }
        let display = |key: &str| {
            if t(&s[key]).trim().is_empty() {
                "未設定".to_owned()
            } else {
                e(&s[key])
            }
        };
        let body = format!(
            "<div class='publish-review'>\
              <div class='qg-step qg-1'><b>① 開催日・時刻</b><div>{}</div></div>\
              <div class='qg-step qg-4'><b>② フェス名称</b><div>{}</div></div>\
              <div class='qg-step qg-2'><b>③ 会場・住所</b><div>{}<small>{}</small></div></div>\
              <div class='qg-step qg-2'><b>④ 当日車番（全{}台）</b><div>{trucks_html}</div></div>\
              <div class='qg-step qg-3'><b>⑤ 運搬チーム・指揮者</b><div>{}<small>作業指揮者　{}</small></div></div>\
            </div>",
            if date_disp.is_empty() { "未設定".into() } else { esc(&date_disp) },
            display("name"), display("venue"), display("address"),
            arr(&s["dispatches"]).len(), display("team"), display("leader")
        );
        modal(
            "STEP 1：発行前の最終確認",
            body,
            btn(
                "relayConfirm",
                "上記内容に間違いがないことを確認（次へ）",
                "primary",
            ),
        );
        Ok(())
    }
    pub fn reveal_active_step(&self) {
        if self.page == 5 {
            if let Some(step) = find(".wizard-active") {
                let bounds = step.get_bounding_client_rect();
                if bounds.top() < 0.
                    || bounds.bottom() + 80.
                        > win().inner_height().unwrap().as_f64().unwrap_or_default()
                {
                    step.scroll_into_view();
                }
            }
        }
    }
    pub fn relay_confirm(&mut self) -> R {
        self.require_editor()?;
        need(
            self.dispatches_ready(),
            "全号車の車番登録・全数配置・検証が必要です",
        )?;
        self.relay.confirmed_sig = self.case_confirm_sig();
        close();
        self.render();
        self.reveal_active_step();
        if !self.saved_for_field() {
            toast("STEP 2 で保存してください");
        } else {
            self.auto_load_key();
            toast("保存済みです。STEP 3 で発行キーと有効期限を確認してください");
        }
        Ok(())
    }
    pub fn auto_load_key(&self) {
        if is_master_app() && self.key_unlocked() && input("publishKey").is_empty() {
            let _ = self.relay_load_key();
        }
    }
    fn key_unlocked(&self) -> bool {
        !self.viewer_only
            && self.page == 5
            && self.saved_for_field()
            && !self.relay.busy
            && (self.relay.token.is_empty() || self.relay_needs_update())
            && self.relay.confirmed_sig == self.case_confirm_sig()
            && find("[name=publishKey]:enabled").is_some()
    }
    pub fn relay_load_key(&self) -> R {
        self.require_editor()?;
        need(self.key_unlocked(), "先に最終確認と保存を完了してください")?;
        if is_master_app() {
            #[cfg(target_arch = "wasm32")]
            self.read_key(async { master_call("loadPublishKey", &js_sys::Array::new()).await });
        } else {
            let picker: web_sys::HtmlInputElement = el("#publishKeyFile").unchecked_into();
            picker.set_value("");
            picker.click();
        }
        Ok(())
    }
    pub fn read_key_file(&self, target: Element) -> R {
        self.require_editor()?;
        need(self.key_unlocked(), "先に最終確認と保存を完了してください")?;
        let picker: web_sys::HtmlInputElement = target.unchecked_into();
        let Some(file) = picker.files().and_then(|files| files.get(0)) else {
            return Ok(());
        };
        picker.set_value("");
        self.read_key(async move {
            need(
                file.name().eq_ignore_ascii_case("PUBLISH_KEY.txt") && file.size() <= 512.,
                "512 バイト以内の PUBLISH_KEY.txt を選んでください",
            )?;
            wasm_bindgen_futures::JsFuture::from(file.text())
                .await
                .map_err(|_| "ファイルを読み込めません。もう一度選んでください".to_owned())
        });
        Ok(())
    }
    fn read_key(&self, read: impl std::future::Future<Output = R<JsValue>> + 'static) {
        let gen = self.generation;
        set_value("[name=publishKey]", "");
        text("#keyStatus", "発行キーを読み込んでいます…");
        wasm_bindgen_futures::spawn_local(async move {
            let result = read.await;
            event(move |a| {
                if gen != a.generation || !a.key_unlocked() || !input("publishKey").is_empty() {
                    return Ok(());
                }
                match result {
                    Ok(value) => {
                        let raw = value.as_string().unwrap_or_default();
                        let key = raw.trim().trim_start_matches('\u{feff}').trim();
                        if valid_key(key) {
                            set_value("[name=publishKey]", key);
                            text("#keyStatus", "✓ 発行キーを読み込みました");
                        } else {
                            text("#keyStatus","ファイルの形式を確認してください。発行キーは空白を含まない半角英数字・記号32〜256文字です。");
                        }
                    }
                    Err(message) => text("#keyStatus", &message),
                }
                Ok(())
            })
        });
    }
    pub fn staff_checks(&self) -> bool {
        self.staff_session() && self.record_checks
    }
    pub fn master_checks_enabled(&self) -> bool {
        if !self.relay.share_url.is_empty() {
            self.relay.share_url.ends_with("&checks=1")
        } else {
            self.draft_checks.contains(t(&self.s["case_id"]))
        }
    }
    fn distribution(&self) -> String {
        let issued = !self.relay.share_url.is_empty();
        let active = self.master_checks_enabled();
        let state = if active {
            "使う"
        } else {
            "使わない（見るだけ）"
        };
        let (state_line, timing_line) = match (active, issued) {
            (false, false) => (
                "現在の設定：チェック記録は無効です。見るだけが標準です。",
                "反映時期：次の発行から反映します（無効時は「現場チェック」タブ・表紙ボタンも非表示）。",
            ),
            (true, false) => (
                "現在の設定：チェック記録は有効です（進捗は参考情報・完了送信は任意）。",
                "反映時期：配布版への反映は次の発行からです。",
            ),
            (false, true) => (
                "現在の設定：チェック記録は無効です。見るだけが標準です。",
                "反映時期：次に渡すURL・QRは「見るだけ」です。配布済みのリンクは変わりません。",
            ),
            (true, true) => (
                "現在の設定：チェック記録は有効です（進捗は参考情報・完了送信は任意）。",
                "反映時期：次に渡すURL・QRで有効になります。配布済みのリンクは変わりません。",
            ),
        };
        let history_line = if issued {
            "記録済みの履歴は無効化しても消えません（STEP 4「進捗確認」で確認可）。再起動後は配布前に設定を確認してください。"
        } else {
            "記録済みの履歴は無効化しても消えません（再有効化・発行後の進捗確認で確認可）。再起動後は配布前に設定を確認してください。"
        };
        let qr = if issued {
            b("staffQr", "スタッフ用QRを表示")
        } else {
            "<small>発行後、STEP 4 の「スタッフ用QRを表示」から開けます。</small>".into()
        };
        format!("<div class='staff-options'>{}\
            <b>QRで渡す（対面配布）</b><p>集まったスタッフにこの端末のQRを読み取ってもらいます。QRは指示書専用です。指揮権の引き継ぎには使えません。</p>{qr}\
            <p><b>離れたスタッフにはURL</b>　発行後に「LINE 用テキストをコピー」でLINEやメールに貼り付けます。確認コードはQR・URLと別経路で渡してください。</p>\
            <button type='button' role='switch' aria-checked='{active}' data-do='staffChecks'>チェック記録を{state}</button>\
            <p><strong>{state_line}</strong>　{timing_line}</p>\
            <small>{history_line}</small></div>",self.relay.issued_caption)
    }
    pub fn toggle_staff_checks(&mut self) -> R {
        self.require_editor()?;
        if self.relay.share_url.is_empty() {
            let case = txt(&self.s["case_id"]);
            if !self.draft_checks.remove(&case) {
                self.draft_checks.insert(case);
            }
            // Leave the expiry and key inputs intact while keeping master tabs in sync.
            html("#staffDraft", &self.distribution());
            if let Some(links) = find(".workflow-links") {
                links.set_outer_html(&self.shortcuts());
            }
            return Ok(());
        }
        let r = &mut self.relay;
        let base = r.share_url.trim_end_matches("&checks=1");
        let url = if base == r.share_url {
            format!("{base}&checks=1")
        } else {
            base.to_owned()
        };
        // Preserve the published metadata even when the master has unsent edits.
        let prefix = r
            .line_text
            .strip_suffix(&r.share_url)
            .ok_or("配布文面を確認してください")?;
        r.line_text = format!("{prefix}{url}");
        r.share_url = url;
        r.copied_url = false;
        r.copied_line = false;
        let reopen = dialog().open();
        self.render();
        if reopen {
            self.relay_issued_modal()?;
        }
        Ok(())
    }
    pub fn staff_qr(&self) -> R {
        self.require_editor()?;
        let url = &self.relay.share_url;
        need(!url.is_empty(), "発行してください")?;
        let code = qrcode::QrCode::new(url.as_bytes()).map_err(|_| "QRを生成できません")?;
        let w = code.width();
        let side = w + 8;
        let mut path = String::new();
        for y in 0..w {
            for x in 0..w {
                if code[(x, y)] == qrcode::Color::Dark {
                    path += &format!("M{} {}h1v1h-1z", x + 4, y + 4);
                }
            }
        }
        modal("スタッフ用指示書",format!("{}<svg class='staff-qr' role='img' aria-label='スタッフ用URL' viewBox='0 0 {side} {side}' shape-rendering='crispEdges'><rect width='100%' height='100%' fill='white'/><path d='{path}' fill='black'/></svg><p>確認コードは別経路でお渡しください。</p>",self.relay.issued_caption),b("relayIssuedModal","配布ガイドに戻る"));
        Ok(())
    }
    pub fn relay_issued_modal(&self) -> R {
        need(!self.relay.token.is_empty(), "発行済みのリンクがありません")?;
        let ed = self.relay.edition.max(1);
        let (title, lead) = if ed > 1 {
            (
                format!("第{ed}版 反映完了：現場へのお知らせ"),
                format!("同じ URL・確認コードのまま<strong>第{ed}版</strong>へ更新しました。LINE 等で更新を伝え、子機側で「最新を確認」を押してもらってください。"),
            )
        } else {
            (
                "発行完了：現場への配布ガイド".into(),
                "現場への配布は以下の順番で行ってください。<strong>確認コードは URL とは別のメッセージや口頭で渡してください。</strong>".into(),
            )
        };
        let distribution = self.distribution();
        let body = format!(
            "{distribution}<p class='hint-box'>{lead}</p>\
            <div class='quick-guide'>\
              <div class='qg-step qg-1'><b>① LINE 送付用テキストをコピーして送信</b><label>子機 URL<input readonly data-copy='url' value='{}'></label>\
              <label>LINE 送付用テキスト<textarea readonly data-copy='line' rows='4'>{}</textarea></label><div class='tools' style='margin-top:6px'>{} {}</div></div>\
              <div class='qg-step qg-2'><b>② 確認コード（別経路で共有・更新時も同じ）</b><p>子機で最初に 1 回だけ入力する合言葉です。</p><input readonly data-copy='code' value='{}' style='margin-top:6px;width:100%'><div class='tools' style='margin-top:6px'>{}</div></div>\
            </div><p role='status' class='copy-status'></p>",
            esc(&self.relay.share_url),esc(&self.relay.line_text),
            btn("relayCopy", "LINE 用テキストをコピー", "primary"),
            b("relayCopyUrl", "URL だけコピー"),
            esc(&self.relay.field_code),
            b("relayCopyCode", "確認コードをコピー")
        );
        modal(&title, body, b("close", "閉じる"));
        Ok(())
    }
    fn set_clock(&mut self, data: &V, start: f64) -> R {
        need(n(&data["remaining_ms"]) > 0, "有効期限を確認できません")?;
        self.relay.deadline = start + n(&data["remaining_ms"]) as f64;
        self.relay.server_date = txt(&data["server_date_jst"]);
        self.relay.last_sync = txt(&data["server_now_jst"]);
        self.relay.verified_at = start;
        self.relay.offline = false;
        self.relay.stale_minute = None;
        Ok(())
    }
    pub fn open_session(&mut self) -> R {
        let key = input("sessionCode").trim().to_owned();
        if !valid_token(&key) {
            self.relay.blocked = if key.is_empty() {
                "確認コードが空欄です。コードを入力してください。"
            } else {
                "現場データを開けません。確認コードは半角英数字32桁です。指揮者に確認してください。"
            }
            .into();
            self.render();
            return Ok(());
        }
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
                    let has_pending = !pending.is_empty();
                    let case_id = txt(&next["case_id"]);
                    a.replace(next, 8, false);
                    a.relay.token = token;
                    a.relay.case_id = case_id;
                    a.relay.key = key;
                    a.relay.pending = pending;
                    a.relay.edition = n(&data["edition"]).max(1);
                    a.relay.updated_at = txt(&data["updated_at"]);
                    a.relay.valid_until = txt(&data["valid_until"]);
                    a.relay.update_notice.clear();
                    a.relay.refresh = has_pending;
                    a.set_clock(data, start)?;
                    a.relay.events = arr(&data["events"]).to_vec();
                    a.relay.revision = n(&data["revision"]);
                    a.restore_progress();
                    Ok(())
                })();
                if let Err(err) = result {
                    a.relay.blocked =
                        format!("現場データを開けません。{err}。指揮者に確認してください。");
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
            .chain(
                self.relay
                    .pending
                    .iter()
                    .filter(|ev| ev["edition"].as_i64().unwrap_or(1) == self.relay.edition),
            )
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
        self.check_write_allowed()?;
        ev["dispatch_id"] = json!(dispatch_id(&self.s));
        ev["vehicle_id"] = self.s["vehicle"].clone();
        ev["case_version"] = self.s["version"].clone();
        ev["case_id"] = self.s["case_id"].clone();
        ev["event_id"] = json!(new_id());
        if self.viewer_only && !self.relay.token.is_empty() {
            ev["session_id"] = json!(self.relay.token);
            ev["edition"] = json!(self.relay.edition.max(1));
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
    pub fn staff_freshness_strip(&self) -> String {
        if !self.viewer_only || self.field_master {
            return String::new();
        }
        if self.staff_session() {
            let ed = self.relay.edition.max(1);
            let rev_note = if ed > 1 {
                "｜改訂内容をご確認ください。"
            } else {
                ""
            };
            return format!(
                "<div class='staff-fresh-bar bar' role='status'>\
                  <div><b>第{ed}版｜最終確認 {}</b><small>手動更新（3分後に未確認表示）{rev_note}</small></div>\
                  {}\
                </div>",
                esc(&self.confirmed_time()),
                b("relayPollNow", "🔄 最新を確認する")
            );
        }
        let now_hm = history::jst_now_iso()
            .get(11..16)
            .unwrap_or("--:--")
            .replace(':', "時")
            + "分";
        format!(
            "<div class='staff-fresh-bar bar' role='status'>\
              <div><b>見本表示｜確認時刻 {}</b><small>実案件は手動更新・3分後に未確認表示</small></div><button disabled>最新を確認する（見本では無効）</button>\
            </div>",
            esc(&now_hm)
        )
    }
    pub fn sync_status(&self) -> String {
        if !self.viewer_only || self.relay.key.is_empty() {
            if self.viewer_only && !self.field_master {
                return self.staff_freshness_strip();
            }
            return "<p class='hint-box'>端末内の確認用です。中継サーバーへの送信は現場リンクから行ってください。</p>".into();
        }
        let r = &self.relay;
        let ed = r.edition.max(1);
        let message = if !r.status.is_empty() {
            format!("第{ed}版 · {}（未送信 {} 件）", r.status, r.pending.len())
        } else if !r.pending.is_empty() {
            format!(
                "第{ed}版 · {} {} 件",
                if r.busy { "送信中" } else { "未送信" },
                r.pending.len()
            )
        } else {
            format!(
                "第{ed}版｜{}に確認済み（3分超過で未確認表示）",
                self.confirmed_time()
            )
        };
        format!(
            "<div class='bar' id='syncStatus' role='status'><b>{}</b>{}</div>",
            esc(&message),
            b("relayPollNow", "🔄 最新を確認する")
        )
    }
    pub fn relay_tick(&mut self) {
        if self.relay.key.is_empty() {
            return;
        }
        let now = js_sys::Date::now();
        if self.relay.deadline > 0. && now >= self.relay.deadline {
            self.expire_session();
        } else if self.stale() {
            let minutes = (self.elapsed_ms() / 60000.) as u64;
            if self.relay.stale_minute != Some(minutes) {
                self.relay.stale_minute = Some(minutes);
                self.render();
            }
        } else if !self.relay.busy && self.relay.refresh {
            self.poll_session(false);
        }
    }
    fn expire_session(&mut self) {
        if self.viewer_only {
            self.detach_session();
            self.reset_fields();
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
    pub fn poll_session(&mut self, manual: bool) {
        if self.relay.key.is_empty() || self.relay.busy {
            return;
        }
        self.relay.busy = true;
        self.relay.refresh = false;
        let gen = self.generation;
        let token = self.relay.token.clone();
        let key = self.relay.key.clone();
        let revision = self.relay.revision.to_string();
        let edition = self.relay.edition.max(1).to_string();
        let viewer = self.viewer_only;
        if viewer && !self.relay.pending.is_empty() {
            text("#syncStatus b", "送信中");
        } else if manual {
            self.render();
        }
        wasm_bindgen_futures::spawn_local(async move {
            let start = js_sys::Date::now();
            let args = js_sys::Array::of4(
                &token.clone().into(),
                &key.into(),
                &revision.into(),
                &edition.into(),
            );
            let res = request(if viewer { "sync" } else { "monitor" }, &args).await;
            event(move |a| {
                if gen != a.generation {
                    return Ok(());
                }
                a.relay.busy = false;
                let mut edition_updated = false;
                let result = (|| -> R {
                    let response = res?;
                    if response["status"] == 410 || response["status"] == 401 {
                        a.expire_session();
                        return Ok(());
                    }
                    let data = &response["data"];
                    need(
                        response["status"] == 200 && data["revision"].is_i64(),
                        "通信に失敗しました。「最新を確認」で再試行してください",
                    )?;
                    let new_ed = n(&data["edition"]).max(1);
                    let updated_at = txt(&data["updated_at"]);
                    if viewer {
                        a.relay.pending = outbox(&token)?;
                    }
                    if viewer && new_ed != a.relay.edition {
                        need(
                            new_ed > a.relay.edition && data["case_snapshot"].is_object(),
                            "最新版を取得できませんでした",
                        )?;
                        let prev_dispatch = dispatch_id(&a.s).to_string();
                        let mut next = import_snapshot(data["case_snapshot"].clone())?;
                        if let Some(pos) = arr(&next["dispatches"])
                            .iter()
                            .position(|d| t(&d["id"]) == prev_dispatch)
                        {
                            let _ = switch_dispatch(&mut next, pos);
                        }
                        let (summary, changed) = a.revision_summary(&next, new_ed);
                        a.set_clock(data, start)?;
                        a.reset_fields();
                        a.show_dispatch(next, a.page, false);
                        a.relay.edition = new_ed;
                        a.relay.updated_at = updated_at.clone();
                        a.relay.valid_until = txt(&data["valid_until"]);
                        a.relay.events = arr(&data["events"]).to_vec();
                        a.relay.revision = n(&data["revision"]);
                        a.relay.status.clear();
                        a.relay.update_notice = summary;
                        a.relay.changed_trucks = changed;
                        a.restore_progress();
                        edition_updated = true;
                        return Ok(());
                    }
                    a.set_clock(data, start)?;
                    a.relay.edition = new_ed;
                    if !updated_at.is_empty() {
                        a.relay.updated_at = updated_at;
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
                    if manual && a.relay.status.is_empty() {
                        if viewer {
                            let message =
                                format!("✓ 最新です。第{}版のままです。", a.relay.edition);
                            text("#freshResult", &message);
                            later(4000, move || {
                                if find("#freshResult").and_then(|e| e.text_content()).as_ref()
                                    == Some(&message)
                                {
                                    text("#freshResult", "")
                                }
                            });
                        } else {
                            toast("最新の進捗を確認しました");
                        }
                    }
                    Ok(())
                })();
                if let Err(msg) = result {
                    if viewer {
                        a.relay.offline = true;
                        a.relay.refresh = false;
                    }
                    a.relay.status = msg;
                    if manual {
                        toast(&a.relay.status);
                    }
                }
                if edition_updated || a.page == 5 || (viewer && !a.relay.key.is_empty()) {
                    if !edition_updated
                        && !manual
                        && !a.stale()
                        && viewer
                        && a.page == 7
                        && !a.field.plate_verified
                        && find("[name=fieldStaff]:focus").is_some()
                    {
                        if !a.relay.status.is_empty() {
                            text("#syncStatus b", &a.relay.status);
                        }
                    } else {
                        a.render();
                    }
                    if edition_updated {
                        html("dialog",&format!("<div class='edition-banner' role='alert'><h2>新しい指示があります</h2><p>{}</p>{}</div>",esc(&a.relay.update_notice),btn("dismissNotice","変更を確認しました","primary")));
                        dialog().show_modal().map_err(js_error)?;
                    }
                }
                Ok(())
            })
        });
    }

    pub fn relay_publish(&mut self) -> R {
        self.require_editor()?;
        need(
            self.relay.confirmed_sig == self.case_confirm_sig(),
            "先に STEP 1 の最終確認を完了してください",
        )?;
        need(
            self.saved_for_field() && self.dispatches_ready(),
            "先に STEP 2 で保存して確定版を作成してください",
        )?;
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
                    && !dispatch_plate(&next, d).is_empty()
            }),
            "全号車の車番登録・全数配置・検証が必要です",
        )?;
        let key = input("publishKey");
        need(
            valid_key(&key),
            "発行キーを読み込むか、32〜256文字で入力してください",
        )?;
        let until = input("relayValidUntil");
        self.relay.busy = true;
        self.render();
        let gen = self.generation;
        wasm_bindgen_futures::spawn_local(async move {
            let args = js_sys::Array::of3(
                &key.into(),
                &next.to_string().into(),
                &JsValue::from_str(&until),
            );
            let response = request("publish", &args).await;
            event(move |a| {
                if a.generation != gen {
                    return Ok(());
                }
                a.relay.busy = false;
                a.render();
                set_value("[name=relayValidUntil]", &until);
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
                a.relay.case_id = txt(&next["case_id"]);
                a.relay.key = txt(&data["monitor_key"]);
                a.relay.field_code = txt(&data["field_code"]);
                a.relay.valid_until = txt(&data["valid_until"]);
                a.relay.edition = n(&data["edition"]).max(1);
                a.relay.updated_at = txt(&data["updated_at"]);
                a.relay.last_sync = txt(&data["updated_at"]);
                a.relay.published_sig = a.case_confirm_sig();
                a.relay.events.clear();
                a.relay.revision = 0;
                a.relay.share_url = format!("{public_base}?session={}", a.relay.token);
                if a.draft_checks.remove(t(&next["case_id"])) {
                    a.relay.share_url.push_str("&checks=1");
                }
                a.relay.issued_caption = issued_caption(&next, a.relay.edition);
                a.relay.line_text = build_line_text(
                    &next,
                    &a.relay.share_url,
                    &a.relay.valid_until,
                    a.relay.edition,
                );
                a.relay.copied_line = false;
                a.relay.copied_url = false;
                a.relay.copied_code = false;
                a.render();
                let _ = a.relay_issued_modal();
                Ok(())
            });
        });
        Ok(())
    }
    pub fn relay_update(&mut self) -> R {
        self.require_editor()?;
        need(
            !self.relay.token.is_empty() && self.relay_needs_update(),
            "更新対象の発行済みリンクがありません",
        )?;
        need(
            self.relay.confirmed_sig == self.case_confirm_sig(),
            "先に STEP 1 の最終確認を完了してください",
        )?;
        need(
            self.saved_for_field() && self.dispatches_ready(),
            "先に STEP 2 で保存して確定版を作成してください",
        )?;
        need(
            !base_url().is_empty() && !self.relay.busy,
            "中継設定を確認してください",
        )?;
        let next = valid(self.s.clone())?;
        need(
            t(&next["case_id"]) == self.relay.case_id,
            "別の案件では同じ現場リンクを更新できません",
        )?;
        need(
            arr(&next["dispatches"]).iter().all(|d| {
                let c = &d["choices"][id(&d["selected"])];
                planning::full(c)
                    && !arr(&c["plan"]["boxes"]).is_empty()
                    && !dispatch_plate(&next, d).is_empty()
            }),
            "全号車の車番登録・全数配置・検証が必要です",
        )?;
        let edition = self.relay.edition;
        let until = input("relayValidUntil");
        let token = self.relay.token.clone();
        self.relay.busy = true;
        self.render();
        let gen = self.generation;
        wasm_bindgen_futures::spawn_local(async move {
            let args = js_sys::Array::of4(
                &token.into(),
                &JsValue::from_f64(edition as f64),
                &next.to_string().into(),
                &JsValue::from_str(&until),
            );
            let response = request("update", &args).await;
            event(move |a| {
                if a.generation != gen {
                    return Ok(());
                }
                a.relay.busy = false;
                a.render();
                set_value("[name=relayValidUntil]", &until);
                let res = response?;
                if res["status"] == 410 {
                    a.expire_session();
                    return Ok(());
                }
                let data = &res["data"];
                need(
                    res["status"] == 200,
                    &format!("更新反映に失敗：{}", txt(&data["error"])),
                )?;
                a.relay.edition = n(&data["edition"]).max(a.relay.edition + 1);
                a.relay.updated_at = txt(&data["updated_at"]);
                a.relay.valid_until = txt(&data["valid_until"]);
                a.relay.last_sync = txt(&data["updated_at"]);
                a.relay.published_sig = a.case_confirm_sig();
                a.relay.events.clear();
                a.relay.revision = 0;
                a.relay.status.clear();
                a.relay.issued_caption = issued_caption(&next, a.relay.edition);
                a.relay.line_text = build_line_text(
                    &next,
                    &a.relay.share_url,
                    &a.relay.valid_until,
                    a.relay.edition,
                );
                a.relay.copied_line = false;
                a.render();
                toast(&format!(
                    "第{}版を同じ現場リンクへ反映しました",
                    a.relay.edition
                ));
                let _ = a.relay_issued_modal();
                Ok(())
            });
        });
        Ok(())
    }
    pub fn relay_copy(&self, action: &str) -> R {
        self.require_editor()?;
        let button = format!("[data-do='{action}']");
        let (kind, value, label) = match action {
            "relayCopyUrl" => ("url", &self.relay.share_url, "子機 URL"),
            "relayCopyCode" => ("code", &self.relay.field_code, "確認コード"),
            _ => ("line", &self.relay.line_text, "LINE 送付用テキスト"),
        };
        need(!value.is_empty(), "先に現場用リンクを発行してください")?;
        // Start the clipboard request in the user's click handler for WebKit.
        let request = call("copyText", &js_sys::Array::of1(&value.into()));
        let gen = self.generation;
        wasm_bindgen_futures::spawn_local(async move {
            let copied = match request {
                Ok(p) => wasm_bindgen_futures::JsFuture::from(js_sys::Promise::resolve(&p))
                    .await
                    .is_ok(),
                Err(_) => false,
            };
            event(move |a| {
                if a.generation != gen {
                    return Ok(());
                }
                let message = if copied {
                    match kind {
                        "url" => a.relay.copied_url = true,
                        "code" => a.relay.copied_code = true,
                        _ => a.relay.copied_line = true,
                    }
                    for parent in ["dialog[open]", ".relay-issued"] {
                        text(
                            &format!("{parent} {button}"),
                            &format!("✓ {label}（コピー済）"),
                        );
                    }
                    format!("{label}をコピーしました")
                } else {
                    let parent = if dialog().open() {
                        "dialog[open]"
                    } else {
                        ".relay-issued"
                    };
                    if let Some(field) = find(&format!("{parent} [data-copy='{kind}']")) {
                        if let Some(input) = field.dyn_ref::<web_sys::HtmlInputElement>() {
                            let _ = input.focus();
                            input.select();
                        } else if let Some(area) = field.dyn_ref::<web_sys::HtmlTextAreaElement>() {
                            let _ = area.focus();
                            area.select();
                        }
                    }
                    format!("{label}の自動コピーができません。選択した文字を ⌘C または長押しでコピーしてください。")
                };
                if dialog().open() {
                    text("dialog [role=status]", &message);
                } else {
                    toast(&message);
                }
                Ok(())
            })
        });
        Ok(())
    }

    pub fn relay_panel(&self) -> String {
        let draft_options = if self.relay.share_url.is_empty() {
            format!("<div id='staffDraft'>{}</div>", self.distribution())
        } else {
            String::new()
        };
        let base = base_url();
        if base.is_empty() {
            return format!("<section class='pad'><h2>現場リンク</h2><p>中継先は未設定です。ローカル試験は node relay/local-dev.mjs で起動してください。</p>{draft_options}</section>");
        }
        let ready = self.dispatches_ready();
        let issued = !self.relay.token.is_empty();
        let needs_update = self.relay_needs_update();
        let cur_ed = self.relay.edition.max(1);
        let next_ed = if issued { cur_ed + 1 } else { 1 };
        let step1_done = ready && self.relay.confirmed_sig == self.case_confirm_sig();
        let step2_done = step1_done && self.saved_for_field();
        let step3_done = issued && !needs_update;
        let until = if issued && !self.relay.valid_until.is_empty() {
            self.relay.valid_until.clone()
        } else {
            default_valid_until(t(&self.s["date"]))
        };
        let saved = if self.saved_for_field() {
            format!("済み（{}回目）", self.s["version"])
        } else {
            "未保存".into()
        };
        let live = if issued {
            format!("第{cur_ed}版")
        } else {
            "未発行".into()
        };
        let draft = if !issued || needs_update || self.dirty {
            "あり"
        } else {
            "なし"
        };
        let draft_notice = if needs_update {
            format!(
                "<div class='edition-draft-note' role='status'>\
                  <b>📝 配信中の第{cur_ed}版から変更があります（マスター側の下書き／未反映）</b><br>\
                  STEP 1〜3 を完了すると、<strong>同じ現場 URL・確認コードのまま「第{next_ed}版」</strong>として子機へ反映できます。\
                </div>"
            )
        } else {
            String::new()
        };

        let guidance = if step3_done {
            "発行済みです。配布用のURLと確認コードは下の「STEP 4」でコピーできます。"
        } else if !ready {
            "上の確認事項を修正すると、最終確認に進めます。"
        } else if !step1_done {
            "次は最終確認です。日付・会場・車番を確認してから、保存と子機への反映に進みます。"
        } else if self
            .local_failures
            .iter()
            .any(|v| v["case_id"] == self.s["case_id"] && v["version"] == self.s["version"])
        {
            "Macへの保存が完了していません。上の「再試行」で保存してください。"
        } else if self.saving {
            "保存中です。完了までお待ちください。"
        } else if !step2_done {
            "次は確定版を保存します。保存が完了すると発行キーの欄が使えます。"
        } else if needs_update {
            "次は発行キーを確認し、同じURLに変更を反映します。"
        } else {
            "次は有効期限と発行キーを確認して、現場リンクを発行します。"
        };
        let mut out = format!(
            "<section class='pad relay-panel'>\
              <div class='bar'><h2>子機への配布と進捗確認</h2><span class='pill'>{}</span></div>\
              {draft_options}<p>この端末の保存：{saved}　スタッフへ配信中：{live}　まだ配信していない変更：{draft}</p><p>第{next_ed}版を発行すると、スタッフが「最新を確認する」を押したときに届きます。</p><p class='hint-box'>{guidance}</p>\
              {draft_notice}\
              <div class='wizard-steps'>",
            esc(&base)
        );

        // STEP 1: 最終確認
        let step1_state = if step1_done || step3_done {
            "<span class='pass'>✓ 最終確認済み</span>"
        } else if !ready {
            "<span class='bad'>未完了（上の確認事項を修正）</span>"
        } else {
            "<span class='notice'>要確認</span>"
        };
        out += &format!(
            "<div class='wizard-step {}'>\
              <div class='bar'><b>STEP 1：表紙順の最終確認（日付・フェス名・会場・全台車番・指揮者）</b>{step1_state}</div>\
              <p>誤認防止のため、ポップアップで確定内容を順番に確認してから次へ進みます。</p>\
              <div class='tools'>{}</div>\
            </div>",
            if step1_done || step3_done { "wizard-done" } else if ready { "wizard-active" } else { "wizard-locked" },
            if ready {
                btn(
                    "relayReview",
                    if step1_done || step3_done {
                        "最終確認ポップアップを再表示"
                    } else {
                        "最終確認ポップアップを開く →"
                    },
                    if step1_done || step3_done { "" } else { "primary" },
                )
            } else {
                String::new()
            }
        );

        // STEP 2: 保存
        let step2_locked = !step1_done && !step3_done;
        let step2_state = if step2_locked {
            "<span class='pill'>🔒 STEP 1 完了後に解除</span>".to_string()
        } else if step2_done || step3_done {
            format!(
                "<span class='pass'>✓ 保存済み（{}回目）</span>",
                self.s["version"]
            )
        } else {
            "<span class='notice'>未保存の変更あり</span>".to_string()
        };
        let save_btn = if step2_locked {
            "<button type='button' disabled>保存して確定版を作る</button>".to_string()
        } else if !self.saved_for_field() {
            btn("save", "保存して確定版を作る →", "primary")
        } else {
            b("save", "別版として追加保存")
        };
        out += &format!(
            "<div class='wizard-step {}'>\
              <div class='bar'><b>STEP 2：マスターへ保存（確定版の記録）</b>{step2_state}</div>\
              <p>発行前に現在の確定状態を保存し、履歴とローカルフォルダへ残します。</p>\
              <div class='tools'>{save_btn}</div>\
            </div>",
            if step2_locked {
                "wizard-locked"
            } else if step2_done || step3_done {
                "wizard-done"
            } else {
                "wizard-active"
            }
        );

        // STEP 3: 発行キー＆発行（または同URLへの改訂反映）
        let step3_locked = !step2_done && !step3_done;
        let step3_title = if needs_update {
            format!("STEP 3：同じ現場リンクへ第{next_ed}版を反映")
        } else {
            "STEP 3：現場リンク発行".into()
        };
        let step3_state = if step3_locked {
            "<span class='pill'>🔒 STEP 2 完了後に解除</span>".to_string()
        } else if step3_done {
            format!("<span class='pass'>✓ 配信中（第{cur_ed}版）</span>")
        } else if needs_update {
            format!("<span class='notice'>第{next_ed}版の反映待ち</span>")
        } else {
            "<span class='notice'>発行待ち</span>".to_string()
        };
        let key_action = if is_master_app() {
            "PUBLISH_KEY.txt を再読込"
        } else {
            "PUBLISH_KEY.txt を選択"
        };
        let key_help = if is_master_app() {
            "書類 → Loadform2 → PUBLISH_KEY.txt から自動で読み込みます。"
        } else {
            "「PUBLISH_KEY.txt を選択」を押し、書類 → Loadform2 のファイルを選ぶか、発行キーを貼り付けてください。"
        };
        let step3_body = if needs_update {
            let disabled = if step3_locked || self.relay.busy {
                "disabled"
            } else {
                ""
            };
            format!("<label>有効期限<input name='relayValidUntil' value='{}' {disabled}></label><p>全号車のチェックがリセットされます。</p><button class='primary' data-do='relayUpdate' {disabled}>第{next_ed}版を同じ現場リンクへ発行する</button>", esc(&until))
        } else if step3_done {
            format!(
                "<p>配信版：<b>第{cur_ed}版</b>　有効期限：<b>{}</b></p>\
                 <p class='hint-box'>計画を変更して保存すると、同じ URL・確認コードのまま「第{}版」として子機へ反映できます（下書き中は子機に影響しません）。</p>",
                esc(&readable_jst(&self.relay.valid_until)),
                cur_ed + 1
            )
        } else {
            let dis = if step3_locked || self.relay.busy {
                "disabled"
            } else {
                ""
            };
            format!(
                "<label>有効期限（JST・366日以内）<input name='relayValidUntil' value='{}' {dis}></label>\
                <details id='issueSetup'><summary>初回発行の設定・復旧（事務所担当者用）</summary>\
                  <label>発行キー（管理者が設定済みなら触らなくて大丈夫です）<input name='publishKey' type='password' autocomplete='off' {dis}></label>\
                  <input type='file' id='publishKeyFile' accept='.txt' hidden {dis}>\
                  <div class='key-help'>{key_help}</div>\
                  <button data-do='relayLoadKey' {dis}>{key_action}</button>\
                </details><span id='keyStatus' role='status'></span>\
                <button class='primary' data-do='relayPublish' {dis}>現場リンクを発行</button>",
                esc(&until)
            )
        };
        out += &format!(
            "<div class='wizard-step {}'>\
              <div class='bar'><b>{step3_title}</b>{step3_state}</div>\
              {step3_body}\
            </div>",
            if step3_locked {
                "wizard-locked"
            } else if step3_done {
                "wizard-done"
            } else {
                "wizard-active"
            }
        );

        // STEP 4: リンクコピー・配布＆進捗確認（オンデマンド同期）
        if !issued {
            out += "<div class='wizard-step wizard-locked'>\
              <div class='bar'><b>STEP 4：リンクコピー・配布 ＆ 進捗確認</b><span class='pill'>🔒 STEP 3 完了後に解除</span></div>\
              <p>発行が完了すると配布ポップアップが開き、LINE 送付テキスト・URL・確認コードを順番にコピーできます。</p>\
              <div class='tools'><button type='button' disabled>LINE 用テキストをコピー</button><button type='button' disabled>URL だけコピー</button><button type='button' disabled>確認コードをコピー</button></div>\
            </div>";
        } else {
            let verified_who = self
                .relay
                .events
                .iter()
                .rev()
                .find(|e| e["type"] == "plate_verified" && e["dispatch_id"] == dispatch_id(&self.s))
                .map(|e| {
                    format!(
                        "{}（{}）",
                        t(&e["staff_name"]),
                        readable_jst(t(&e["server_ts"]))
                    )
                })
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
                        esc(&readable_jst(t(&ev["server_ts"])))
                    )
                })
                .collect();

            let line_lbl = if self.relay.copied_line {
                "✓ LINE 用テキスト（コピー済）"
            } else {
                "① LINE 用テキストをコピー"
            };
            let url_lbl = if self.relay.copied_url {
                "✓ URL だけ（コピー済）"
            } else {
                "② URL だけコピー"
            };
            let code_lbl = if self.relay.copied_code {
                "✓ 確認コード（コピー済）"
            } else {
                "③ 確認コードをコピー（別経路）"
            };

            let step4_badge = if needs_update {
                format!("<span class='notice'>配信中：第{cur_ed}版（改訂版の反映待ち）</span>")
            } else {
                format!("<span class='pass'>配信中：第{cur_ed}版（オンデマンド同期）</span>")
            };
            out += &format!(
                "<div class='wizard-step {}'>\
                  <div class='bar'><b>STEP 4：リンクコピー・配布 ＆ 進捗確認</b>{step4_badge}</div>\
                  <p class='hint-box'>確認コードは URL と別の手段で担当者に伝えてください。常時通信は行わないため、現場の最新状況を見る時は「最新の進捗を確認」を押してください。</p>\
                  <div class='relay-issued'>{}\
                    <div class='bar'><b>配布ボタン</b><div class='tools'>{}{}{}{}{}{}<a class='link' href='{}' target='_blank' rel='noopener noreferrer'>子機画面を開く ↗</a></div></div>\
                    <label>確認コード（別経路で共有）<input name='fieldCode' data-copy='code' readonly value='{}'></label>\
                    <label>子機 URL（ブラウザにそのまま貼れます）<input type='text' data-copy='url' readonly value='{}'></label>\
                    <label>LINE 貼り付け用テキスト<textarea readonly data-copy='line' rows='6'>{}</textarea></label>\
                    <p role='alert'>{}</p>\
                    <div class='relay-status-grid'>\
                      <div><small>配信中の版数</small><b>第{cur_ed}版</b></div>\
                      <div><small>選択号車の車番確認</small><b>{}</b></div>\
                      <div><small>全号車のチェック済み（積み込み・荷降ろし合計）</small><b>{} 件 / {} 件</b></div>\
                      <div><small>受信イベント総数</small><b>{} 件</b></div>\
                      <div><small>最終同期</small><b>{}</b></div>\
                    </div>\
                    {}\
                  </div>\
                </div>",
                if needs_update { "wizard-done" } else { "wizard-active" },
                self.distribution(),
                btn("relayCopy", line_lbl, if !needs_update && !self.relay.copied_line {"primary"}else{""}),
                b("relayCopyUrl", url_lbl),
                btn("relayCopyCode", code_lbl, if !needs_update && self.relay.copied_line && !self.relay.copied_code {"primary"}else{""}),
                b("relayIssuedModal", "配布ポップアップを再表示"),
                btn(
                    "relayPollNow",
                    if self.relay.busy {
                        "確認中…"
                    } else {
                        "🔄 最新の進捗を確認"
                    },
                    "tactile-sync-btn"
                ),
                b("relayStop", "監視を終了"),
                esc(&self.relay.share_url),
                esc(&self.relay.field_code),
                esc(&self.relay.share_url),
                esc(&self.relay.line_text),
                esc(&self.relay.status),
                esc(&verified_who),
                checked_set.len(),
                arr(&self.s["dispatches"]).iter().filter_map(|d| d["q"].as_object()).flat_map(|q|q.values()).map(n).sum::<i64>()*2,
                self.relay.revision,
                if self.relay.last_sync.is_empty() {
                    "待機中".into()
                } else {
                    esc(&readable_jst(&self.relay.last_sync))
                },
                if recent.is_empty() {
                    "<p class='hint-box'>まだ現場からのチェック記録はありません（必要な時に「最新の進捗を確認」を押してください）。</p>".into()
                } else {
                    format!("<ul class='relay-log'>{recent}</ul>")
                }
            );
        }
        out + "</div></section>"
    }
}

#[wasm_bindgen]
pub fn restore_master(payload: &str) -> Result<(), JsValue> {
    let data = parse(payload)?;
    let next = import_snapshot(data["case_snapshot"].clone())?;
    APP.with(|state| {
        let mut app = state.borrow_mut();
        let a = app.as_mut().unwrap();
        a.detach_session();
        a.viewer_only = data["role"] == "field";
        a.field_master = a.viewer_only;
        a.replace(next, 8, false);
        if !a.viewer_only {
            a.relay.token = txt(&data["token"]);
            a.relay.case_id = txt(&a.s["case_id"]);
            a.relay.key = txt(&data["monitor_key"]);
            a.relay.field_code = txt(&data["field_code"]);
            a.relay.valid_until = txt(&data["valid_until"]);
            a.relay.edition = n(&data["edition"]);
            a.relay.updated_at = txt(&data["updated_at"]);
            a.relay.published_sig = a.case_confirm_sig();
            let base = if is_master_app() {
                "https://atatakeisi.github.io/Loadform2/".to_string()
            } else {
                let loc = win().location();
                format!(
                    "{}{}",
                    loc.origin().unwrap_or_default(),
                    loc.pathname().unwrap_or_default()
                )
            };
            a.relay.share_url = format!("{base}?session={}", a.relay.token);
            a.relay.issued_caption = issued_caption(&a.s, a.relay.edition);
            a.relay.line_text = build_line_text(
                &a.s,
                &a.relay.share_url,
                &a.relay.valid_until,
                a.relay.edition,
            );
        }
        a.render();
    });
    Ok(())
}

#[wasm_bindgen]
pub fn unpublished() -> bool {
    APP.with(|state| {
        state.borrow().as_ref().is_some_and(|a| {
            a.dirty || a.modified || a.venue_edit.is_some() || a.relay_needs_update()
        })
    })
}
