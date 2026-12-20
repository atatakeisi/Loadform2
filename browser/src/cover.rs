use super::*;
use field::format_plate_html;
use planning::full;
use settings::plate;

impl App {
    pub fn cover_apply(&mut self) -> R {
        let mut s = self.s.clone();
        s["team"] = json!(input("coverTeam"));
        s["name"] = json!(input("coverName"));
        s["date"] = json!(input("coverDate"));
        s["address"] = json!(input("coverAddress"));
        s["venue"] = json!(input("coverVenue"));
        let next_vehicle = input("coverVehicle");
        let vehicle_changed = next_vehicle != t(&s["vehicle"]);
        s["vehicle"] = json!(next_vehicle);
        if vehicle_changed {
            if matches!(t(&s["entry"]), "左側" | "右側") && side(truck(&s), t(&s["entry"])).is_none()
            {
                s["entry"] = json!("後方");
            }
            s["choices"] = json!([]);
            s["selected"] = json!(0);
            let next = valid(s)?;
            self.replace(next, 8, true);
            self.render();
            toast("表紙と車両を更新しました。STEP 2 で自動配置を実行してください");
            return Ok(());
        }
        let next = valid(s)?;
        self.dirty |= next != self.s;
        self.s = next;
        for (prev, _) in &mut self.undo {
            for k in ["team", "name", "date", "address", "venue"] {
                prev[k] = self.s[k].clone();
            }
        }
        self.render();
        toast("表紙の内容を反映しました");
        Ok(())
    }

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
            "<span class='pass'>配置OK</span>"
        };
        let checked = self.field.checked[self.phase].len();
        let seq_len = if has_plan { self.seq().len() } else { a.len() };
        let field_badge = if self.field.completed[self.phase] {
            "<span class='pass'>全数チェック済</span>".to_string()
        } else if self.field.plate_verified {
            format!("<span class='notice'>車番照合済・{checked} / {seq_len} 点</span>")
        } else {
            "<span class='pill'>未開始（車番撮影待ち）</span>".to_string()
        };

        let vehicle_select = options(
            "coverVehicle",
            t(&s["vehicle"]),
            arr(&s["trucks"]).iter().map(|tr| {
                (
                    txt(&tr["id"]),
                    format!("{} ｜ {} ｜ {}", plate(tr), t(&tr["name"]), t(&tr["id"])),
                )
            }),
        );

        format!(
            "<section class='pad cover-card'>\
              <div class='bar'>\
                <div><h2>案件の表紙</h2><small>まずここで 5 項目（担当チーム・フェス名・日付・場所・トラック車番）を確認・入力し、下の STEP 1 から順に進みます。</small></div>\
                <div class='tools'>{}{}</div>\
              </div>\
              <div class='cover-plate-banner'>\
                <div><small>選択中のトラック車番（フル表記）</small><div class='plate-hero'>{}</div></div>\
                <div class='cover-plate-sub'><span>{}</span><span>{}搬入出 · {} × {} × {} mm · 最大 {} kg</span>{}</div>\
              </div>\
              <div class='form'>\
                {}\
                {}\
                {}\
                {}\
                {}\
                {}\
              </div>\
              <div class='apply-bar'>\
                {}\
                <small>※ 車両を変えた場合は配置がリセットされます。下の STEP 2 から自動配置できます。</small>\
              </div>\
            </section>\
            <section class='pad'>\
              <h2>順番に進める（操作ステップ）</h2>\
              <div class='step-flow'>\
                <div class='step-card step-1'>\
                  <div class='bar'><span class='step-num'>STEP 1</span><span class='pill'>{} 点 · {} / {} kg</span></div>\
                  <h3>機材と条件を選ぶ</h3>\
                  <p>積む機材の数量・積込／荷降の順番・隙間を設定して自動配置を実行します。</p>\
                  {}\
                </div>\
                <div class='step-card step-2'>\
                  <div class='bar'><span class='step-num'>STEP 2</span>{plan_badge}</div>\
                  <h3>3D で配置を確認・調整</h3>\
                  <p>積載図を 3D で確認し、必要ならドラッグ移動・回転・連続再生で手順を確かめます。</p>\
                  {}\
                </div>\
                <div class='step-card step-3'>\
                  <div class='bar'><span class='step-num'>STEP 3</span>{field_badge}</div>\
                  <h3>現場チェック（車番撮影）</h3>\
                  <p>担当者名とナンバープレート撮影で車番を照合し、機材の載せ忘れをチェックします。</p>\
                  {}\
                </div>\
                <div class='step-card step-4'>\
                  <div class='bar'><span class='step-num'>STEP 4</span><span class='pill'>v{}</span></div>\
                  <h3>手順書の出力・保存</h3>\
                  <p>積込・荷降の手順書を印刷／PDF保存し、完全 JSON で別端末へ渡せます。</p>\
                  <div class='tools'>{}{}</div>\
                </div>\
              </div>\
              <div class='cover-sub-links'>\
                <span>マスター・確認メニュー：</span>{}{}{}\
                <a class='link' href='guide.html' target='_blank' rel='noopener'>使い方ガイド ↗</a>\
              </div>\
            </section>",
            b("new", "新規案件"),
            b("page:5", "保存履歴を開く"),
            format_plate_html(plate(v)),
            e(&v["name"]),
            e(&s["entry"]),
            v["w"],
            v["d"],
            v["h"],
            kg(max_mass),
            btn("page:3", "車両マスターで車番を編集 →", "link"),
            label("① 担当チーム", field("coverTeam", t(&s["team"]), "text")),
            label("② フェス名・案件名", field("coverName", t(&s["name"]), "text")),
            label("③ 日付（例：2026-12-20）", field("coverDate", t(&s["date"]), "text")),
            label("④ 場所（会場住所）", field("coverAddress", t(&s["address"]), "text")),
            label("会場名", field("coverVenue", t(&s["venue"]), "text")),
            label("⑤ トラック車番を選択", vehicle_select),
            btn("coverApply", "表紙の内容を反映", "primary"),
            a.len(),
            kg(total_mass),
            kg(max_mass),
            btn("page:1", "案件・条件へ進む →", "primary"),
            btn("page:0", "3D 積載計画へ進む →", "primary"),
            btn("page:7", "現場チェックへ進む →", "primary"),
            s["version"],
            b("page:6", "作業手順書へ"),
            b("page:5", "保存・履歴へ"),
            btn("page:2", "機材マスター", "link"),
            btn("page:3", "車両マスター", "link"),
            btn("page:4", "検証レポート", "link")
        )
    }
}
