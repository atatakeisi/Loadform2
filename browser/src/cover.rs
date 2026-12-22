use super::*;
use field::format_plate_html;
use planning::full;

impl App {
    pub fn cover(&self) -> String {
        let s = &self.s;
        let active_idx = id(&s["active_dispatch"]);
        let dispatches = arr(&s["dispatches"]);

        let date_str = t(&s["date"]);
        let time_str = t(&s["time"]);
        let date_display = if date_str.is_empty() && time_str.is_empty() {
            "未設定".to_string()
        } else if time_str.is_empty() {
            date_str.to_string()
        } else if date_str.is_empty() {
            time_str.to_string()
        } else {
            format!("{date_str}　{time_str}")
        };

        let venue_display = if t(&s["venue"]).is_empty() {
            "未設定".into()
        } else {
            e(&s["venue"])
        };
        let address_display = if t(&s["address"]).is_empty() {
            "未設定".into()
        } else {
            e(&s["address"])
        };

        let team_str = t(&s["team"]);
        let leader_str = t(&s["leader"]);
        let team_display = if team_str.is_empty() {
            "未設定".into()
        } else {
            esc(team_str)
        };
        let leader_display = if leader_str.is_empty() {
            "未設定".into()
        } else {
            esc(leader_str)
        };

        let mut truck_cards = String::new();
        for (idx, d) in dispatches.iter().enumerate() {
            let v = truck_by_id(s, t(&d["vehicle"]));
            let label = if t(&d["label"]).is_empty() {
                format!("{}号車", idx + 1)
            } else {
                txt(&d["label"])
            };
            let mut count: i64 = 0;
            let mut mass: i64 = n(&d["extra"]);
            for u in arr(&s["units"]) {
                let q = d["q"].get(t(&u["id"])).map(n).unwrap_or(0);
                count += q;
                mass += q * n(&u["g"]);
            }
            let max_mass = n(&v["max"]);
            let sel = id(&d["selected"]);
            let choice = arr(&d["choices"]).get(sel).unwrap_or(&V::Null);
            let badge = if choice.is_null() {
                "<span class='notice'>未計算</span>"
            } else if choice["report"]["hard"] != true {
                "<span class='bad'>条件違反あり</span>"
            } else if !full(choice) {
                "<span class='bad'>未積載あり</span>"
            } else {
                "<span class='pass'>モデル内必須条件を通過</span>"
            };
            let current_mark = if idx == active_idx {
                "<span class='pill'>● 選択中</span>"
            } else {
                "○"
            };
            let zones = dispatch_zones(s, d);
            let zone_note = t(&d["zone_note"]).trim();
            let zone_combined = match (zone_note.is_empty(), zones.is_empty()) {
                (true, true) => String::new(),
                (false, true) => zone_note.to_owned(),
                (true, false) => zones.join("・"),
                (false, false) => format!("{zone_note}（{}）", zones.join("・")),
            };
            let zone_line = if zone_combined.is_empty() {
                String::new()
            } else {
                format!("<span>設置場所：{}</span>", esc(&zone_combined))
            };
            let role_tag = if t(&d["role"]).trim().is_empty() {
                String::new()
            } else {
                format!(" <span class='pass'>{}</span>", e(&d["role"]))
            };
            let kind = vehicle_kind(v);
            let kind_tag = if kind == "未設定" {
                String::new()
            } else {
                format!(" <span class='pill'>{kind}</span>")
            };
            let assignee_line = if t(&d["assignee"]).trim().is_empty() {
                String::new()
            } else {
                format!("<span>担当：{}</span>", e(&d["assignee"]))
            };
            let entry_txt = entry_label(v, t(&d["entry"]));
            let mut notes = vec![];
            if n(&v["floor_h"]) > 0 {
                notes.push(format!("床面高 {} mm", v["floor_h"]));
            }
            let obs_cnt = arr(&v["blocks"]).len();
            if obs_cnt > 0 {
                let obs_names: Vec<String> = (0..obs_cnt)
                    .map(|bi| {
                        let (nm, kd, _, _, _) = obstacle_info(v, bi);
                        if nm.is_empty() { kd } else { nm }
                    })
                    .take(3)
                    .collect();
                notes.push(format!("障害物：{obs_cnt}件（{}）", obs_names.join("・")));
            }
            if !t(&v["ceiling_note"]).trim().is_empty() {
                notes.push(format!("天井/壁：{}", t(&v["ceiling_note"])));
            }
            if !t(&v["payload_note"]).trim().is_empty() {
                notes.push(format!("積載注意：{}", t(&v["payload_note"])));
            }
            let van_note_line = if notes.is_empty() {
                String::new()
            } else {
                format!("<small class='truck-door-note'>{}</small>", esc(&notes.join("｜")))
            };
            let plate_raw = dispatch_plate(s, d);
            let plate_html = if plate_raw.is_empty() {
                "<span class='plate-pending-tag'>車番未定（指揮者に確認）</span>".into()
            } else {
                format_plate_html(plate_raw)
            };
            let (stroke, fill) = venue::truck_color(idx);
            let changed = self.staff_session()
                && self.relay.changed_trucks.contains(&txt(&d["id"]));
            let changed_tag = if changed {
                format!("<span class='notice'>第{}版で変更</span>", self.relay.edition)
            } else {
                String::new()
            };
            truck_cards += &format!(
                "<button type='button' data-do='openDispatch:{idx}' aria-pressed='{}' style='--truck:{stroke};--tint:{fill}' class='cover-tier tier-truck {}'>\
                  <div class='tier-truck-head'>\
                    <div class='tier-label'><span class='tier-no'>{}</span>{}{role_tag} {current_mark} {changed_tag}</div>\
                    <span class='truck-jump'>3D 積載画面を開く →</span>\
                  </div>\
                  <div class='tier-truck-body'>\
                    <div class='plate-super'>{plate_html}</div>\
                    <div class='tier-truck-meta'>\
                      <b>{}</b>{kind_tag}\
                      {zone_line}{assignee_line}\
                      <span><strong>{}から搬入出</strong> · {count} 点 · 積載 {} / 最大 {} kg</span>\
                      {van_note_line}\
                      <div>{badge}</div>\
                    </div>\
                  </div>\
                </button>",
                idx == active_idx,
                if changed { "changed-truck" } else { "" },
                idx + 1,
                esc(&label),
                e(&v["name"]),
                esc(&entry_txt),
                kg(mass),
                kg(max_mass)
            );
        }

        let staff_fresh = self.staff_freshness_strip();
        format!(
            "{staff_fresh}<section class='pad cover-board'>\
              <div class='bar cover-top-note'>\
                <div><h2>表紙（閲覧専用）</h2><small>取り違え防止のための共通表紙です。表紙上では変更できません。各トラック欄から 3D 積載画面へ移動できます。</small></div>\
                <span class='pill'>閲覧専用 · 全 {} 台</span>\
              </div>\
              <div class='cover-stack'>\
                <div class='cover-tier tier-date'>\
                  <div class='tier-label'><span class='tier-no'>1</span>日付と時刻（開催日）</div>\
                  <div class='tier-value tier-xl'>{}</div>\
                </div>\
                <div class='cover-tier tier-fest'>\
                  <div class='tier-label'><span class='tier-no'>2</span>フェス名称</div>\
                  <div class='tier-value tier-lg'>{}</div>\
                </div>\
                <div class='cover-venue-row'>\
                  <div class='cover-tier tier-venue'>\
                    <div class='tier-label'><span class='tier-no'>3</span>会場名称</div>\
                    <div class='tier-value tier-md'>{venue_display}</div>\
                  </div>\
                  <div class='cover-tier tier-address'>\
                    <div class='tier-label'><span class='tier-no'>4</span>会場住所</div>\
                    <div class='tier-value tier-md'>{address_display}</div>\
                  </div>\
                </div>\
                <div class='cover-trucks-group'>\
                  <div class='tier-label' style='color:#146346;margin-bottom:8px;'><span class='tier-no' style='background:#146346;'>5</span>運搬用車両（トラック・バン）車番（全 {} 台 · 各カードをタップして 3D 積載画面へ）</div>\
                  <div class='cover-trucks-list'>{truck_cards}</div>\
                </div>\
                <div class='cover-tier tier-team'>\
                  <div class='tier-label'><span class='tier-no'>6</span>運搬チーム名（作業指揮者・全号車統括）</div>\
                  <div class='tier-team-row'>\
                    <div><small>運搬チーム名</small><div class='tier-value tier-md'>{team_display}</div></div>\
                    <div><small>作業指揮者</small><div class='tier-value tier-md'>{leader_display}</div></div>\
                  </div>\
                </div>\
              </div>\
              <div class='cover-actions-bar'>\
                <div class='tools'>{}{}{}</div>\
                {}\
              </div>\
            </section>",
            dispatches.len(),
            esc(&date_display),
            e(&s["name"]),
            dispatches.len(),
            btn("page:9", "🗺 会場見取り図を見る", "tactile-sync-btn"),
            if self.staff_session(){format!("<span>内容を確認したら、現場チェックへ進んでください。</span>{}",btn("page:7","現場チェックへ →","primary"))}else{b("page:7","現場チェックを見る")},
            b("page:6", "作業手順書を見る"),
            if self.field_master {
                "車番変更と改訂版の発行は画面上部で行えます。".into()
            } else if self.viewer_only {
                format!(
                    "<div class='cover-master-links'><span>子機モード（閲覧・確認専用・変更不可）</span>{}</div>",
                    btn("fieldHelp", "？ かんたん操作方法を見る", "tactile-help-btn")
                )
            } else {
                format!(
                    "<div class='cover-master-links'><span>マスター操作：</span>{}{}{}{}</div>",
                    b("returnTrip", "↩ 撤収便（帰り）を作成"),
                    btn("page:1", "案件・条件（入力・号車管理）", "link"),
                    btn("page:3", "車両（トラック・バン）元表", "link"),
                    btn("page:5", "保存・履歴", "link")
                )
            }
        )
    }
}
