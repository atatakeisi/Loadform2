use super::*;
use field::format_plate_html;
use planning::full;
use settings::plate;

impl App {
    pub fn cover(&self) -> String {
        let s = &self.s;
        let v = truck(s);
        let a = units(s);
        let total_mass: i64 = a.iter().map(|u| n(&u["g"])).sum::<i64>() + n(&s["extra"]);
        let max_mass = n(&v["max"]);
        let has_plan = !self.current().is_null();
        let plan_badge = if !has_plan {
            "<span class='notice'>未計算</span>"
        } else if self.current()["report"]["hard"] != true {
            "<span class='bad'>条件違反あり</span>"
        } else if !full(self.current()) {
            "<span class='bad'>未積載あり</span>"
        } else {
            "<span class='pass'>モデル内必須条件を通過</span>"
        };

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

        format!(
            "<section class='pad cover-board'>\
              <div class='bar cover-top-note'>\
                <div><h2>表紙（確定情報・閲覧専用）</h2><small>取り違え防止のための共通表紙です。表紙上では変更できません。トラック欄のみ 3D 積載画面へ移動できます。</small></div>\
                <span class='pill'>閲覧専用 · 変更不可</span>\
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
                <button type='button' data-do='page:0' class='cover-tier tier-truck'>\
                  <div class='tier-truck-head'>\
                    <div class='tier-label'><span class='tier-no'>5</span>運搬用トラック車番（タップして 3D 積載画面へ）</div>\
                    <span class='truck-jump'>3D 積載画面を開く →</span>\
                  </div>\
                  <div class='tier-truck-body'>\
                    <div class='plate-super'>{}</div>\
                    <div class='tier-truck-meta'>\
                      <b>{}</b>\
                      <span>{}搬入出 · {} 点 · {} / {} kg</span>\
                      <div>{plan_badge}</div>\
                    </div>\
                  </div>\
                </button>\
                <div class='cover-tier tier-team'>\
                  <div class='tier-label'><span class='tier-no'>6</span>運搬チーム名（作業指揮者）</div>\
                  <div class='tier-team-row'>\
                    <div><small>運搬チーム名</small><div class='tier-value tier-md'>{team_display}</div></div>\
                    <div><small>作業指揮者</small><div class='tier-value tier-md'>{leader_display}</div></div>\
                  </div>\
                </div>\
              </div>\
              <div class='cover-actions-bar'>\
                <div class='tools'>{}{}</div>\
                <div class='cover-master-links'>\
                  <span>試作・入力画面から反映：</span>{}{}{}\
                </div>\
              </div>\
            </section>",
            esc(&date_display),
            e(&s["name"]),
            format_plate_html(plate(v)),
            e(&v["name"]),
            e(&s["entry"]),
            a.len(),
            kg(total_mass),
            kg(max_mass),
            btn("page:7", "現場チェック（車番確認・実行）へ →", "primary"),
            b("page:6", "作業手順書を見る"),
            btn("page:1", "案件・条件（入力）", "link"),
            btn("page:3", "車両マスター", "link"),
            btn("page:5", "保存・履歴", "link")
        )
    }
}
