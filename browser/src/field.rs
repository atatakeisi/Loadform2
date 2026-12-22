use super::*;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct FieldState {
    pub date_ok: String,
    pub staff: String,
    pub gate_id: String,
    pub photo_url: String,
    pub photo_meta: String,
    pub plate_verified: bool,
    pub plate_verified_at: String,
    pub plate_verified_with_photo: bool,
    pub checked: [HashSet<usize>; 2],
    pub checked_meta: [HashMap<usize, (String, String)>; 2],
    pub only_unchecked: bool,
    pub events: Vec<V>,
    pub missing_alert: Vec<String>,
    pub completed: [bool; 2],
}

impl FieldState {
    pub fn reset(&mut self) {
        #[cfg(target_arch = "wasm32")]
        if !self.photo_url.is_empty() {
            let _ = web_sys::Url::revoke_object_url(&self.photo_url);
        }
        *self = Self::default();
    }
}

#[cfg(target_arch = "wasm32")]
fn now_parts() -> (String, String, String) {
    let d = js_sys::Date::new_0();
    let ymd = format!(
        "{:04}-{:02}-{:02}",
        d.get_full_year(),
        d.get_month() + 1,
        d.get_date()
    );
    let hms = format!(
        "{:02}:{:02}:{:02}",
        d.get_hours(),
        d.get_minutes(),
        d.get_seconds()
    );
    let iso = String::from(d.to_iso_string());
    (ymd, hms, iso)
}

#[cfg(not(target_arch = "wasm32"))]
fn now_parts() -> (String, String, String) {
    (
        "2026-01-01".into(),
        "00:00:00".into(),
        "2026-01-01T00:00:00Z".into(),
    )
}

fn normalized_date(raw: &str) -> Option<String> {
    let digits: String = raw
        .chars()
        .map(|c| if c.is_ascii_digit() { c } else { '-' })
        .collect();
    let parts: Vec<_> = digits.split('-').filter(|s| !s.is_empty()).collect();
    if parts.len() >= 3 && parts[0].len() == 4 {
        let y: u32 = parts[0].parse().ok()?;
        let m: u32 = parts[1].parse().ok()?;
        let d: u32 = parts[2].parse().ok()?;
        if (1..=12).contains(&m) && (1..=31).contains(&d) {
            return Some(format!("{y:04}-{m:02}-{d:02}"));
        }
    }
    None
}

pub fn format_plate_html(raw: &str) -> String {
    if raw.is_empty() {
        return "車番未登録".into();
    }
    let (prefix, main) = plate_parts(raw);
    if prefix.is_empty() {
        format!("<span class='plate-main'>{}</span>", esc(main))
    } else {
        format!(
            "<span class='plate-prefix'>{}</span><span class='plate-main'>{}</span>",
            esc(prefix),
            esc(main)
        )
    }
}

impl App {
    pub fn field_photo(&mut self) -> R {
        let input: web_sys::HtmlInputElement = el("#platePhoto").unchecked_into();
        let Some(file) = input.files().and_then(|x| x.get(0)) else {
            return Ok(());
        };
        need(file.size() <= 20e6, "画像は 20 MB 以下にしてください")?;
        if !self.field.photo_url.is_empty() {
            let _ = web_sys::Url::revoke_object_url(&self.field.photo_url);
        }
        let url = web_sys::Url::create_object_url_with_blob(&file).map_err(js_error)?;
        let (_, hms, _) = now_parts();
        let kb = (file.size() / 1024.0).round() as i64;
        self.field.photo_url = url;
        self.field.photo_meta = format!("{}（{kb} KB・{hms} 撮影）", file.name());
        #[cfg(target_arch = "wasm32")]
        if is_master_app() && !self.viewer_only {
            let pname = format!(
                "{}_{}_{}.jpg",
                t(&self.s["date"]).chars().take(12).collect::<String>(),
                active_plate(&self.s).chars().take(20).collect::<String>(),
                hms.replace(':', "")
            )
            .replace(|c: char| c.is_control() || "\\/:*?\"<>|".contains(c), "_");
            wasm_bindgen_futures::spawn_local(async move {
                if let Ok(buf) = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await {
                    let bytes = js_sys::Uint8Array::new(&buf);
                    let args = js_sys::Array::of2(&pname.into(), &bytes.into());
                    match master_call("savePhoto", &args).await {
                        Ok(_) => toast("車番写真を Mac に保存しました"),
                        Err(e) => toast(&format!("写真の Mac 保存失敗：{e}")),
                    }
                } else {
                    toast("写真を保存できませんでした");
                }
            });
        }
        self.render();
        toast("ナンバープレート写真を読み込みました。車番と一致を確認してください");
        Ok(())
    }

    pub fn field_verify(&mut self, require_photo: bool) -> R {
        let staff = input("fieldStaff");
        need(!staff.is_empty(), "先に担当者名を入力してください")?;
        if require_photo {
            need(
                !self.field.photo_url.is_empty(),
                "先に「ナンバープレートを撮影」から写真を撮ってください",
            )?;
        }
        let (_, hms, iso) = now_parts();
        let full_plate = active_plate(&self.s).to_string();
        need(
            staff.chars().count() <= 80 && !full_plate.is_empty(),
            "登録された車番と担当者名（80文字以内）を確認してください",
        )?;
        self.field.gate_id = new_id();
        self.field.staff = staff.clone();
        self.field.plate_verified = true;
        self.field.plate_verified_at = hms;
        self.field.plate_verified_with_photo = !self.field.photo_url.is_empty();
        let ev = json!({
            "type": "plate_verified",
            "plate_full": full_plate,
            "with_photo": self.field.plate_verified_with_photo,
            "photo_meta": self.field.photo_meta,
            "staff_name": staff,
            "client_ts": iso
        });
        self.record_event(ev)?;
        self.render();
        toast("車番照合を完了しました。手順チェックを開始できます");
        Ok(())
    }

    pub fn field_reset_gate(&mut self) -> R {
        self.field.plate_verified = false;
        self.field.gate_id.clear();
        self.field.plate_verified_at.clear();
        self.field.missing_alert.clear();
        self.render();
        Ok(())
    }

    pub fn field_toggle(&mut self, item_idx: usize) -> R {
        need(
            self.field.plate_verified,
            "先に担当者名と車番照合を完了してください",
        )?;
        let staff = if self.field.staff.is_empty() {
            input("fieldStaff")
        } else {
            self.field.staff.clone()
        };
        need(!staff.is_empty(), "担当者名を入力してください")?;
        self.field.staff = staff.clone();
        let (_, hms, iso) = now_parts();
        let a = units(&self.s);
        let key = a.get(item_idx).map(|u| txt(&u["key"])).unwrap_or_default();
        let phase = self.phase;
        need(
            self.seq().iter().any(|k| id(k) == item_idx),
            "対象外の機材です",
        )?;
        let now_checked = if self.field.checked[phase].contains(&item_idx) {
            self.field.checked[phase].remove(&item_idx);
            self.field.checked_meta[phase].remove(&item_idx);
            false
        } else {
            self.field.checked[phase].insert(item_idx);
            self.field.checked_meta[phase].insert(item_idx, (staff.clone(), hms));
            true
        };
        self.field.completed[phase] = false;
        self.field.missing_alert.clear();
        let ev = json!({
            "type": "item_check",
            "phase": phase,
            "item_index": item_idx,
            "item_key": key,
            "checked": now_checked,
            "staff_name": staff,
            "client_ts": iso
        });
        self.record_event(ev)?;
        self.render();
        Ok(())
    }

    pub fn field_complete(&mut self) -> R {
        need(self.field.plate_verified, "先に車番照合を完了してください")?;
        let a = units(&self.s);
        let phase = self.phase;
        need(
            planning::full(self.current()) && !a.is_empty() && self.seq().len() == a.len(),
            "未積載または条件違反があるため全数完了できません",
        )?;
        let missing: Vec<String> = self
            .seq()
            .iter()
            .map(id)
            .filter(|i| !self.field.checked[phase].contains(i))
            .map(|i| format!("{}（{}）", t(&a[i]["key"]), t(&a[i]["name"])))
            .collect();
        if !missing.is_empty() {
            let count = missing.len();
            self.field.missing_alert = missing;
            self.field.completed[phase] = false;
            self.render();
            toast(&format!("載せ忘れ注意：未チェックが {count} 点あります"));
            return Ok(());
        }
        let (_, _, iso) = now_parts();
        self.field.missing_alert.clear();
        let remote = self.viewer_only && !self.relay.token.is_empty();
        self.field.completed[phase] = !remote;
        let ev = json!({
            "type": "phase_completed",
            "phase": phase,
            "total_items": self.seq().len(),
            "staff_name": self.field.staff,
            "client_ts": iso
        });
        self.record_event(ev)?;
        self.render();
        if remote {
            toast("完了確認を送信します。同期結果を確認してください")
        } else {
            toast(&format!("{}の全数チェックが完了しました", PHASE[phase]));
        }
        Ok(())
    }

    pub fn field_export(&self) -> R {
        let s = &self.s;
        let v = truck(s);
        let (_, _, iso) = now_parts();
        let payload = json!({
            "schema": "loadform-progress-v1",
            "exported_at": iso,
            "event": {
                "team": s["team"],
                "leader": s["leader"],
                "work_date": s["date"],
                "work_time": s["time"],
                "venue_address": s["address"],
                "venue_name": s["venue"],
                "event_name": s["name"],
                "version": s["version"]
            },
            "dispatch_id": dispatch_id(s),
            "vehicle": {
                "id": v["id"],
                "name": v["name"],
                "plate_full": active_plate(&self.s),
                "entry": s["entry"]
            },
            "verification": {
                "staff_name": self.field.staff,
                "plate_verified": self.field.plate_verified,
                "plate_verified_at": self.field.plate_verified_at,
                "with_photo": self.field.plate_verified_with_photo,
                "photo_meta": self.field.photo_meta
            },
            "summary": {
                "loading_checked": self.field.checked[0].len(),
                "unloading_checked": self.field.checked[1].len(),
                "total_items": self.seq().len(),
                "loading_completed": self.field.completed[0],
                "unloading_completed": self.field.completed[1]
            },
            "events": self.field.events,
            "notice": NOTICE
        });
        let fname = format!(
            "progress_{}_{}_{}.json",
            t(&s["date"]).chars().take(12).collect::<String>(),
            t(&s["name"]).chars().take(18).collect::<String>(),
            active_plate(&self.s).chars().take(20).collect::<String>()
        )
        .replace(|c: char| c.is_control() || "\\/:*?\"<>|".contains(c), "_");
        download(&fname, &serde_json::to_string_pretty(&payload).unwrap())
    }

    pub fn work_date(&self) -> String {
        if self.relay.server_date.is_empty() {
            now_parts().0
        } else {
            self.relay.server_date.clone()
        }
    }
    pub fn date_pending(&self) -> bool {
        let today = self.work_date();
        self.field.date_ok != today
            && normalized_date(t(&self.s["date"])).is_some_and(|d| d != today)
    }
    pub fn field_view(&self) -> String {
        let s = &self.s;
        let v = truck(s);
        let a = units(s);
        let seq = self.seq();
        let phase = self.phase;
        let checked_count = seq
            .iter()
            .filter(|k| self.field.checked[phase].contains(&id(k)))
            .count();
        let remaining = a.len().saturating_sub(checked_count);
        let ready = planning::full(self.current()) && !a.is_empty() && seq.len() == a.len();
        let (local_today, _, _) = now_parts();
        let today = if self.relay.server_date.is_empty() {
            local_today
        } else {
            self.relay.server_date.clone()
        };
        let date_source = if self.relay.server_date.is_empty() {
            "端末日付"
        } else {
            "サーバー時刻 JST"
        };
        let today = esc(&today);
        let date_str = t(&s["date"]);
        let date_warn = normalized_date(date_str)
            .filter(|d| *d != today)
            .map(|d| {
                if !self.date_pending(){return "<p class='date-ok'>✓ 日付の確認完了（指揮者に確認済み）</p>".into()}
                format!(
                    "<div class='field-alert' role='alert'><b>⚠ 操作日と予定日が異なります</b><br>予定日：{d} ／ 本日（{date_source}）：{today}。日付が違います。指揮者に確認してから進んでください。<br>{}</div>",btn("fieldDateConfirm","指揮者に確認しました","primary")
                )
            })
            .unwrap_or_default();

        let addr = t(&s["address"]);
        let venue = t(&s["venue"]);
        let place_text = match (addr.is_empty(), venue.is_empty()) {
            (true, true) => "未設定（案件・条件で入力）".to_string(),
            (false, true) => addr.to_string(),
            (true, false) => venue.to_string(),
            (false, false) => format!("{addr}（{venue}）"),
        };

        let team_str = t(&s["team"]);
        let leader_str = t(&s["leader"]);
        let team_label = match (team_str.is_empty(), leader_str.is_empty()) {
            (true, true) => "未設定".to_string(),
            (false, true) => team_str.to_string(),
            (true, false) => format!("作業指揮者：{leader_str}"),
            (false, false) => format!("{team_str}（指揮者：{leader_str}）"),
        };
        let time_str = t(&s["time"]);
        let datetime_label = match (date_str.is_empty(), time_str.is_empty()) {
            (true, true) => "未設定".to_string(),
            (false, true) => date_str.to_string(),
            (true, false) => time_str.to_string(),
            (false, false) => format!("{date_str}　{time_str}"),
        };
        let active_d = s["dispatches"].get(id(&s["active_dispatch"]));
        let d_label = active_d
            .map(|d| txt(&d["label"]))
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| format!("{}号車", id(&s["active_dispatch"]) + 1));
        let d_role = active_d.map(|d| txt(&d["role"])).unwrap_or_default();
        let d_assignee = active_d.map(|d| txt(&d["assignee"])).unwrap_or_default();
        let kind = vehicle_kind(v);
        let kind_badge = if kind == "未設定" {
            String::new()
        } else {
            format!(" <span class='pill'>{kind}</span>")
        };
        let entry_disp = entry_label(v, t(&s["entry"]));
        let load_mass: i64 = n(&s["extra"])
            + arr(&s["units"])
                .iter()
                .map(|u| n(&u["q"]) * n(&u["g"]))
                .sum::<i64>();
        let mut van_notes = vec![];
        if !t(&v["rear_door"]).trim().is_empty() {
            van_notes.push(format!("後部ドア：{}", t(&v["rear_door"])));
        }
        if n(&v["floor_h"]) > 0 {
            van_notes.push(format!("床面高：{} mm", v["floor_h"]));
        }
        let obs_list: Vec<String> = (0..arr(&v["blocks"]).len())
            .map(|bi| {
                let (nm, kd, bh, stackable, foldable) = obstacle_info(v, bi);
                let title = if nm.is_empty() { kd.clone() } else { format!("{nm}（{kd}）") };
                let h_txt = bh
                    .map(|hv| format!("高{hv}mm"))
                    .unwrap_or_else(|| "高さ不明・安全側判定".into());
                let st_txt = if stackable { "上載せ可" } else { "上載せ不可" };
                let fl_txt = if foldable { "・可倒" } else { "" };
                format!("{title}［{h_txt}・{st_txt}{fl_txt}］")
            })
            .collect();
        if !obs_list.is_empty() {
            van_notes.push(format!("荷室内障害物：{}", obs_list.join("、")));
        }
        if !t(&v["ceiling_note"]).trim().is_empty() {
            van_notes.push(format!("天井/壁の張り出し：{}", t(&v["ceiling_note"])));
        }
        if !t(&v["payload_note"]).trim().is_empty() {
            van_notes.push(format!("積載量注意：{}", t(&v["payload_note"])));
        }
        let van_caution_box = if van_notes.is_empty() {
            String::new()
        } else {
            format!(
                "<div class='van-caution-strip'><strong>車両・搬入の注意（{}から搬入出）：</strong>{}</div>",
                esc(&entry_disp),
                esc(&van_notes.join(" ／ "))
            )
        };
        let plate_changed = self.staff_session()
            && self
                .relay
                .changed_trucks
                .contains(&dispatch_id(&self.s).to_owned());
        let plate_changed_badge = if plate_changed {
            format!(" <span class='notice'>第{}版で変更</span>", self.relay.edition)
        } else {
            String::new()
        };
        let plate_raw = active_plate(&self.s);
        let plate_hero_html = if plate_raw.is_empty() {
            "<span class='plate-pending-tag'>車番未定（指揮者に確認してください）</span>".into()
        } else {
            format_plate_html(plate_raw)
        };
        let role_suffix = if d_role.is_empty() {
            String::new()
        } else {
            format!("（{}）", esc(&d_role))
        };
        let assignee_suffix = if d_assignee.is_empty() {
            String::new()
        } else {
            format!(" · 担当 {}", esc(&d_assignee))
        };
        let mut out = format!(
            "{date_warn}<section class='pad field-header'>\
            <div class='field-meta-grid'>\
              <div><small>日付と時刻（開催日）</small><b>{}</b></div>\
              <div><small>フェス名称</small><b>{}</b></div>\
              <div><small>会場名称・住所</small><b>{}</b></div>\
              <div><small>運搬チーム名（作業指揮者）</small><b>{}</b></div>\
              <div class='field-plate-box {}'><small>{}{role_suffix} 運搬用車両車番（フル表記）{plate_changed_badge}</small><div class='plate-hero'>{plate_hero_html}</div><small>{}{kind_badge} · <strong>{}から搬入出</strong> · {} 点 · 積載 {} / 最大 {} kg{assignee_suffix}</small></div>\
            </div>\
            {van_caution_box}\
            </section>",
            esc(&datetime_label),
            e(&s["name"]),
            esc(&place_text),
            esc(&team_label),
            if plate_changed { "changed-truck" } else { "" },
            esc(&d_label),
            e(&v["name"]),
            esc(&entry_disp),
            a.len(),
            kg(load_mass),
            kg(n(&v["max"]))
        );

        if self.field_master {
            out+="<p class='hint-box'>指揮者は画面上部でスタッフの進捗を確認できます。作業の記録にはスタッフ用の現場リンクを使ってください。</p>";
            return out;
        }
        out += &self.sync_status();
        if self.staff_session() {
            out+="<p class='hint-box'>チェックは1点ずつ自動送信されます。間違えたらもう一度押して取り消せます。最後に全数を確認し、漏れがあれば一覧を表示、揃っていれば完了を送信します。</p>";
        }
        // Step 1: Staff + Plate Photo Verification Gate
        out += "<section class='pad field-gate'>";
        if self.field.plate_verified {
            let thumb = if !self.field.photo_url.is_empty() {
                format!(
                    "<img class='plate-thumb' src='{}' alt='撮影したナンバープレート'>",
                    esc(&self.field.photo_url)
                )
            } else {
                String::new()
            };
            out += &format!(
                "<div class='bar'>\
                  <div><span class='pass'>✅ 車番照合済み</span>　<b>担当：{}</b>　<small style='display:inline'>確認時刻：{}</small></div>\
                  {}\
                </div>{thumb}",
                esc(&self.field.staff),
                esc(&self.field.plate_verified_at),
                b("fieldResetGate", "車番・担当者を再確認")
            );
        } else {
            let preview = if self.field.photo_url.is_empty() {
                "<p class='hint-box'>上の運搬用トラック車番（地域名＋4桁）と実車のナンバープレートが一致していることを目視確認してから開始してください。</p>".to_string()
            } else {
                format!(
                    "<div class='plate-preview'><img src='{}' alt='撮影したナンバープレート'><small>{}</small></div>",
                    esc(&self.field.photo_url),
                    esc(&self.field.photo_meta)
                )
            };
            out += &format!(
                "<h2>ステップ1：担当者名 ＆ 車番の一致確認</h2>\
                <div class='form'>\
                  <label>担当者名（必須）<input name='fieldStaff' type='text' placeholder='例：山田' value='{}'></label>\
                </div>\
                <input id='platePhoto' type='file' accept='image/*' capture='environment' hidden>\
                <div class='tools'>\
                  {}\
                  {}\
                </div>\
                {preview}",
                esc(&self.field.staff),
                btn("fieldVerifyVisual", "上記トラック車番との一致を確認して開始", "primary"),
                b("fieldCamera", "📷 参考：ナンバープレート撮影（任意）")
            );
        }
        out += "</section>";

        // Step 2: Execution Checklist
        out += &format!(
            "<section class='pad field-list {}'>\
            <div class='bar'>\
              <h2>ステップ2：{} 実行チェック</h2>\
              <div class='tools'>{}{}{}</div>\
            </div>\
            <div class='field-progress'>\
              <div class='bar'><b>{} / {} 点 完了</b><span class='{}'>{}</span></div>\
              <progress value='{checked_count}' max='{}'></progress>\
            </div>",
            if self.field.plate_verified {
                ""
            } else {
                "locked"
            },
            PHASE[phase],
            tabs("phase", phase, &PHASE),
            b(
                "fieldFilter",
                if self.field.only_unchecked {
                    "全件を表示"
                } else {
                    "未チェックのみ表示"
                }
            ),
            btn("page:0", "3D積載図を見る →", "link"),
            checked_count,
            a.len(),
            if remaining == 0 && ready {
                "pass"
            } else {
                "notice"
            },
            if remaining == 0 && ready {
                "全数チェック済み".into()
            } else if !ready {
                "未積載または条件違反あり・完了不可".into()
            } else {
                format!("残り未チェック {remaining} 点")
            },
            a.len().max(1)
        );

        if !self.field.missing_alert.is_empty() {
            out += &format!(
                "<div class='field-alert' role='alert'><b>⚠ 載せ忘れ警告：未チェックが {} 点あります</b><ul>{}</ul></div>",
                self.field.missing_alert.len(),
                self.field
                    .missing_alert
                    .iter()
                    .map(|m| format!("<li>{}</li>", esc(m)))
                    .collect::<String>()
            );
        } else if self.field.completed[phase] {
            out += &format!(
                "<div class='field-done'><b>✅ {}の全数（{} 点）チェック完了を記録しました</b>（担当：{}）</div>",
                PHASE[phase],
                seq.len(),
                self.field.events.iter().rev().find(|ev|ev["type"]=="phase_completed" && id(&ev["phase"])==phase).map(|ev|e(&ev["staff_name"])).unwrap_or_default()
            );
        }

        if !self.field.plate_verified {
            out += "<p class='hint-box'>上のステップ1（担当者名と車番照合）を完了するとチェック操作が有効になります。</p>";
        }

        out += "<div class='check-cards'>";
        for (pos, k) in seq.iter().enumerate() {
            let idx = id(k);
            let done = self.field.checked[phase].contains(&idx);
            if self.field.only_unchecked && done {
                continue;
            }
            let u = &a[idx];

            let meta = self.field.checked_meta[phase]
                .get(&idx)
                .map(|(st, tm)| format!("済（{st}・{}）", tm.get(11..16).unwrap_or(tm)))
                .unwrap_or_else(|| "未チェック".into());
            out +=
                &format!(
                "<button type='button' data-do='fieldToggle:{idx}' class='field-check-row {}' {}>\
                  <span class='check-mark'>{}</span>\
                  <span class='check-body'><b>{}. {}　{}</b><small>{} kg {}</small></span>\
                  <span class='check-state'>{}</span>\
                </button>",
                if done { "checked" } else { "" },
                if self.field.plate_verified { "" } else { "disabled" },
                if done { "☑" } else { "☐" },
                pos + 1,
                e(&u["key"]),
                e(&u["name"]),
                kg(n(&u["g"])),
                e(&u["notes"]),
                esc(&meta)
            );
        }
        out += "</div>";

        out += &format!(
            "<div class='apply-bar'>\
              {}\
              {}\
            </div>\
            </section>",
            btn(
                "fieldComplete",
                if self.staff_session() {
                    "全数を確認して完了を送信"
                } else {
                    "全数を確認する"
                },
                if self.field.plate_verified && remaining == 0 && !self.field.completed[phase] {
                    "primary"
                } else {
                    ""
                }
            ),
            if self.viewer_only {
                String::new()
            } else {
                b("fieldExport", "進捗を出力")
            }
        );

        out
    }
}
