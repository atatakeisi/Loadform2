use super::*;
use planning::{box_for, full};
use settings::AXES;
pub const PHASE: [&str; 2] = ["積み込み", "荷降ろし"];
pub const TABS: [&str; 10] = [
    "積載計画",
    "案件・条件",
    "機材マスター",
    "車両",
    "検証レポート",
    "保存・履歴",
    "作業手順書",
    "現場チェック",
    "表紙",
    "会場見取り図",
];
pub const VIEWS: [&str; 4] = ["3D", "上面", "側面", "後面"];
fn status(c: &V) -> &'static str {
    if c.is_null() {
        return "<span class='pill'>配置未計算</span>";
    }
    if c["report"]["hard"] != true {
        "<span class='bad'>条件違反・仮配置</span>"
    } else if !full(c) {
        "<span class='bad'>未積載あり</span>"
    } else {
        "<span class='pass'>モデル内必須条件を通過</span>"
    }
}
fn grips(r: &V) -> usize {
    arr(&r["warnings"])
        .iter()
        .map(|v| format!("{}:{}", v[1], v[3]))
        .collect::<std::collections::HashSet<_>>()
        .len()
}
pub fn issue(v: &V, a: &[V]) -> String {
    let key = |i: usize| a.get(id(&v[i])).map(|x| t(&x["key"])).unwrap_or("不明");
    let x = key(1);
    let y = key(2);
    let phase = |i: usize| if v[i] == 1 { "荷降" } else { "積込" };
    match t(&v[0]) {
        "OVERLAP" => {
            let overlap =
                |i: usize| n(&v[3][i + 3]).min(n(&v[4][i + 3])) - n(&v[3][i]).max(n(&v[4][i]));
            format!(
                "{x} と {y} が重なっています（幅 {} mm × 奥行き {} mm）",
                overlap(0),
                overlap(1)
            )
        }
        "SPACING" => format!("{x} と {y} の隙間 {} mm（必要 {} mm）", v[3], v[4]),
        "BLOCKED" => format!("{y} が {x} の{}経路を遮っています", phase(3)),
        "STRICT" => format!("厳守順に違反　{x} / {y}（{}）", phase(3)),
        "GRIP" => format!("取っ手の空間不足　{x}（{}）", phase(2)),
        "PATH_COLUMN" => format!("経路上に障害物　{x}（{}）", phase(2)),
        "MASS" => format!(
            "最大積載量を超えています：積載 {} kg ／ 最大積載量 {} kg（{} kg 超過）",
            kg(n(&v[1])),
            kg(n(&v[2])),
            kg((n(&v[1]) - n(&v[2])).max(0))
        ),
        code => format!(
            "{x}　{}",
            match code {
                "COLUMN" => "荷室内の障害物（タイヤハウス・座席・棚等）に当たります",
                "DOOR" =>
                    "搬入口（後部開口または側面スライドドア）を通過できません（幅・高さ不足）",
                "BOUNDS" => "荷室寸法（幅・奥行・高さ）を超えています",
                "ROT" => "許可されていない回転角度です",
                _ => code,
            }
        ),
    }
}
impl App {
    pub fn issues(&self, c: &V) -> String {
        let a = units(&self.s);
        let r = &c["report"];
        let mut messages = vec![];
        for v in arr(&r["issues"]).iter().chain(arr(&r["warnings"])) {
            let msg = issue(v, &a);
            if !messages.contains(&msg) {
                messages.push(msg)
            }
        }
        if messages.is_empty() {
            return String::new();
        }
        format!(
            "<ul>{}</ul>",
            messages
                .iter()
                .map(|msg| format!("<li>{}</li>", esc(msg)))
                .collect::<String>()
        )
    }
    pub fn wing(&self) -> bool {
        side(truck(&self.s), t(&self.s["entry"])).is_some()
    }
    pub fn axis(&self) -> &'static str {
        if self.wing() {
            "使用幅 X"
        } else {
            "使用長 Y"
        }
    }
    pub fn current(&self) -> &V {
        &self.s["choices"][id(&self.s["selected"])]
    }
    pub fn seq(&self) -> &[V] {
        arr(&self.current()["plan"]["order"][self.phase])
    }
    pub fn active(&self) -> Option<usize> {
        self.step
            .and_then(|p| self.seq().get(p))
            .map(id)
            .or(self.sel)
    }
    pub fn order_rows(&self) -> Vec<Vec<String>> {
        let a = units(&self.s);
        self.seq()
            .iter()
            .enumerate()
            .map(|(pos, k)| {
                let i = id(k);
                let u = &a[i];
                let bx = box_for(self.current(), i);
                vec![
                    (pos + 1).to_string(),
                    txt(&u["key"]),
                    txt(&u["name"]),
                    txt(&bx["x"]),
                    txt(&bx["y"]),
                    (90 * n(&bx["r"])).to_string(),
                    kg(n(&u["g"])).replace(',', ""),
                    txt(&u["notes"]),
                ]
            })
            .collect()
    }
    pub fn orders(&self, edit: bool) -> String {
        let mut rows = String::new();
        for (pos, row) in self.order_rows().into_iter().enumerate() {
            let i = id(&self.seq()[pos]);
            let mut cells = row.iter().map(|v| esc(v)).collect::<Vec<_>>();
            if edit {
                cells[1] = btn(&format!("move:{i}"), &cells[1], "link edit-row")
            }
            rows += &format!(
                "<tr data-index='{i}' class='{}'><td>{}</td></tr>",
                if self.active() == Some(i) {
                    "selected"
                } else {
                    ""
                },
                cells.join("</td><td>")
            )
        }
        table("順番|ID|機材|X mm|Y mm|回転 °|kg|注意", rows)
    }
    fn checks(&self) -> String {
        self.current()["report"]["checks"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| {
                format!(
                    "<div class='item'>{}<span class='{}'>{}</span></div>",
                    esc(k),
                    match t(v) {
                        "PASS" => "pass",
                        "FAIL" => "bad",
                        _ => "pill",
                    },
                    e(v)
                )
            })
            .collect()
    }
    fn problems(&self) -> String {
        let c = self.current();
        let r = &c["report"];
        let a = units(&self.s);
        let mut s = String::new();
        if !full(c) || !arr(&c["proof"]).is_empty() {
            s += &format!("<section class='pad'>{} ", status(c));
            if !arr(&r["missing"]).is_empty() {
                let m_len = arr(&r["missing"]).len();
                s += "未積載　";
                for x in arr(&r["missing"]) {
                    s += &e(&a[id(x)]["key"]);
                    s += " "
                }
                if !self.viewer_only {
                    s += &format!(
                        "<div style='margin:8px 0'>{}</div>",
                        btn(
                            "moveOverflow",
                            &format!("未積載 {m_len} 点を次の号車へ移す →"),
                            "primary"
                        )
                    );
                }
            }
            for proof in arr(&c["proof"]) {
                s += &e(proof);
                s += " "
            }
            if let Some(v) = arr(&r["issues"]).first() {
                if v[0] != "MASS" || arr(&c["proof"]).is_empty() {
                    s += &esc(&issue(v, &a))
                }
            }
            s+="<small>現在の条件と探索予算での結果です。最適解は保証されません。</small></section>"
        }
        s
    }
    fn heavy_notice(&self) -> String {
        let heavy: Vec<_> = arr(&self.s["units"])
            .iter()
            .filter(|u| n(&u["q"]) > 0 && n(&u["g"]) >= 100_000)
            .map(|u| format!("{}（{} kg）", t(&u["id"]), kg(n(&u["g"]))))
            .collect();
        if heavy.is_empty() {
            return String::new();
        }
        format!(
            "<div class='law-note' role='note'><b>法令参考（単体 100 kg 以上の機材）：</b>{}が含まれます。実車の積卸し作業では、労働安全衛生規則第151条の70等により積卸し作業指揮者の選任等が必要になる場合があります（本アプリは法令適合を判定しません）。</div>",
            esc(&heavy.join("、"))
        )
    }
    fn report(&self) -> String {
        let c = self.current();
        let r = &c["report"];
        let v = truck(&self.s);
        let issues = arr(&r["issues"]);
        let has = |codes: &[&str]| {
            issues
                .iter()
                .any(|x| codes.contains(&x[0].as_str().unwrap_or("")))
        };
        let entry_disp = entry_label(v, t(&self.s["entry"]));
        let obs_cnt = arr(&v["blocks"]).len();
        let mut unknown_h = 0usize;
        let mut stackable_list = vec![];
        for bi in 0..obs_cnt {
            let (nm, kd, bh, stackable, _) = obstacle_info(v, bi);
            let lbl = if nm.is_empty() {
                kd
            } else {
                format!("{nm}（{kd}）")
            };
            if bh.is_none() {
                unknown_h += 1;
            }
            if stackable {
                let ht = bh
                    .map(|hv| format!("高 {hv} mm"))
                    .unwrap_or_else(|| "高さ不明".into());
                stackable_list.push(format!("{lbl}・{ht}"));
            }
        }
        let fit_txt = if has(&["BOUNDS", "ROT", "FLOOR"]) {
            "NG：荷室寸法または許可回転の範囲外です"
        } else {
            "OK：荷室の有効寸法内に収まっています"
        };
        let door_txt = if has(&["DOOR"]) {
            format!("NG：{entry_disp}を通過できない機材があります（幅または高さ不足）")
        } else {
            format!("OK：{entry_disp}を通過できます")
        };
        let obs_txt = if has(&["COLUMN", "PATH_COLUMN"]) {
            format!("NG：障害物に当たる機材または経路干渉があります（登録障害物 {obs_cnt} 件）")
        } else if unknown_h > 0 {
            format!(
                "OK：障害物と干渉なし（高さ不明の障害物 {unknown_h} 件は安全側で天井まで干渉扱い）"
            )
        } else {
            format!("OK：障害物と干渉なし（登録障害物 {obs_cnt} 件）")
        };
        let stack_txt = if stackable_list.is_empty() {
            "床置き限定（上載せ可の障害物登録なし／自動配置では障害物の上に載せません）".into()
        } else {
            format!(
                "床置き自動計算では安全側回避（上載せ可の登録あり：{}。実車で上載せするか指揮者が判断してください）",
                stackable_list.join("、")
            )
        };
        let mass_txt = if has(&["MASS"]) {
            format!(
                "NG：最大積載量を超過しています（{} / {} kg）",
                kg(n(&r["mass"])),
                kg(n(&v["max"]))
            )
        } else {
            let extra_note = if !t(&v["payload_note"]).trim().is_empty() {
                format!("｜注意：{}", t(&v["payload_note"]))
            } else {
                String::new()
            };
            format!(
                "OK：最大積載量以内（{} / {} kg{extra_note}）",
                kg(n(&r["mass"])),
                kg(n(&v["max"]))
            )
        };
        let path_txt = if has(&["BLOCKED", "STRICT"]) {
            "NG：直進経路が塞がれているか、厳守順に違反しています"
        } else {
            "OK（床置き・直進経路のみ確認済。軸重・偏荷重・固縛・人体動作・法令適合は未評価）"
        };
        let matrix = format!(
            "<section class='pad verify-matrix'>\
              <h3>積載検証の 6 項目区分（理由付き判定）</h3><p>{}　{}</p>\
              <ul>\
                <li><b>① 荷室に入るか：</b>{}</li>\
                <li><b>② 開口を通るか：</b>{}</li>\
                <li><b>③ 障害物に当たらないか：</b>{}</li>\
                <li><b>④ 障害物の上に載せられるか：</b>{}</li>\
                <li><b>⑤ 最大積載量を超えていないか：</b>{}</li>\
                <li><b>⑥ 搬入経路が現実的か：</b>{}</li>\
              </ul>\
              <p class='prototype' style='margin:8px 0 0'>△ 床置き・直進限定シミュレーションです。バン・トラックとも軸重・偏荷重・固縛・人体動作・法令適合は判定しません。</p>\
            </section>",
            esc(&truck_display_name(v)), esc(&vehicle_notes(v).join(" ／ ")),
            esc(fit_txt),
            esc(&door_txt),
            esc(&obs_txt),
            esc(&stack_txt),
            esc(&mass_txt),
            esc(path_txt)
        );
        format!("{}{}<section><div class='head bar'><h2>独立検証　{}</h2>{}</div><div class='legend-bar'><b>判定の意味：</b><span><span class='pass'>PASS</span> モデル内OK</span><span><span class='bad'>FAIL</span> 違反・干渉あり</span><span><span class='pill'>UNKNOWN</span> 情報不足</span><span><span class='pill'>NOT_EVALUATED</span> 対象外・未評価</span><span><span class='pill'>UNSUPPORTED</span> 未対応</span></div>{}<p class='hint-box'>「取っ手空間」は警告扱いのため、FAIL でもモデル内必須条件の通過判定・連続再生には影響しません。</p></section>{matrix}<section class='pad'><h2>検証記録</h2>Engine 0.1.0　seed {}　予算 {}　試行 {}　{}<p>重量 {} / {} kg　片側余裕 {} mm　最小隙間 {} mm　逆転 {} 件</p>{}<details><summary>判定データ（工程 0＝積込、1＝荷降）</summary><pre>{}</pre></details></section>",self.problems(),self.heavy_notice(),status(c),b("print","印刷"),self.checks(),self.s["seed"],self.s["budget"],e(&c["trial"]),e(&c["state"]),kg(n(&r["mass"])),kg(n(&truck(&self.s)["max"])),self.s["gap"],self.s["spacing"],r["inversions"],self.issues(c),esc(&serde_json::to_string_pretty(&json!([r["issues"],r["warnings"]])).unwrap()))
    }
    pub fn staff_phases(&self) -> String {
        tabs(
            "phase",
            self.phase,
            &["積み込み", "荷降ろし（撤収・積み込みの逆順）"],
        )
    }

    fn staff_order(&self) -> String {
        let units = units(&self.s);
        let idx = id(&self.s["active_dispatch"]);
        let label = e(&self.s["dispatches"][idx]["label"]);
        let label = if label.is_empty() {
            format!("{}号車", idx + 1)
        } else {
            label
        };
        let mut out = format!("<section class='staff-order'>{}<ol>", self.staff_phases());
        // Each solver step refers to one physical item, even for repeated types.
        for (pos, k) in self.seq().iter().enumerate() {
            let u = &units[id(k)];
            let zone = if t(&u["zone"]).trim().is_empty() {
                "未指定".into()
            } else {
                e(&u["zone"])
            };
            let quantity = if n(&u["q"]) > 0 {
                "×1台"
            } else {
                "数量未登録"
            };
            let note = if t(&u["notes"]).trim().is_empty() {
                "注意なし".to_owned()
            } else {
                format!("注意：{}", e(&u["notes"]))
            };
            out += &format!(
                "<li><strong>{}</strong><div><b>{} <span class='step-qty'>{quantity}</span></b>　{}\
                 <small>{label} ｜ 設置場所：{zone}</small><span class='step-note'>{} kg ｜ {note}</span></div></li>",
                pos+1, e(&u["name"]), e(&u["key"]), kg(n(&u["g"]))
            );
        }
        out + "</ol></section>"
    }

    fn instructions(&self) -> String {
        format!("{}{}<section class='sheet'><div class='head bar'><h2>{}手順書　{} 点</h2>{}<div class='tools'>{}{}{}</div></div>{AXES}<div class='sheet-gaps'>通過時の片側余裕 {} mm　機材間の最小隙間 {} mm</div><div class='orders'>{}</div></section>",self.problems(),self.heavy_notice(),PHASE[self.phase],self.seq().len(),status(self.current()),if self.viewer_only {self.staff_phases()}else{tabs("phase",self.phase,&PHASE)},b("order","順序 CSV"),btn("print","印刷 / PDF保存","primary"),self.s["gap"],self.s["spacing"],self.orders(false))
    }
    pub fn compare(&self) {
        let mut rows = String::new();
        for (i, c) in arr(&self.s["choices"]).iter().enumerate() {
            let r = &c["report"];
            rows+=&format!("<tr><td>{}{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",i+1,if c["manual"]==true{" 手動"}else{""},status(c),arr(&r["missing"]).len(),r["inversions"],grips(r),r["extent"],b(&format!("choose:{i}"),"表示"))
        }
        modal(
            "配置候補",
            table(
                &format!("案|判定|未積載|逆転|取っ手干渉|{} mm|", self.axis()),
                rows,
            ),
            String::new(),
        )
    }
    fn controls(&self) -> String {
        if self.viewer_only {
            return self.viewer_sync_controls();
        }
        if self.worker.is_some() {
            return btn(
                "stop",
                &format!(
                    "<span id='progress'>探索中 0 / {}</span>　中断",
                    self.s["budget"]
                ),
                "primary",
            );
        }
        let mut out = "<div class='case-controls'>".to_string();
        if self.page == 0 {
            out += &self.picker();
            out += &b("page:1", "案件・条件を編集")
        }
        out += &b(
            "save",
            if self.saving {
                "保存中…"
            } else {
                "保存"
            },
        );
        for (i, s) in self.local_failures.iter().enumerate() {
            out += &btn(
                &format!("retryLocal:{i}"),
                &format!(
                    "Mac 保存失敗・再試行 {} 保存{}回目",
                    e(&s["name"]),
                    s["version"]
                ),
                "bad",
            );
        }
        out += "</div>";
        if self.page == 0 {
            out += "<div class='placement-tools'>";
            if !self.undo.is_empty() {
                out += &b("undo", "元に戻す")
            }
            if arr(&self.s["choices"]).len() > 1 {
                out += &b("compare", "候補を比較")
            }
            out += "<div class='placement-pair'>";
            if !self.current().is_null() {
                let pins = arr(&self.current()["pins"]).len();
                out+=&format!("<button data-do='repack' class='placement priority-action' {}><span><b>先積みを優先</b><small>{}</small></span></button>",if pins==0{"disabled"}else{""},if pins==0{"回転・移動で有効になります".into()}else{format!("{pins}点を寄せて残りを再配置")});
                out += &btn(
                    "compact",
                    "<span><b>並びを保って詰める</b><small>向きを固定して反対側へ</small></span>",
                    "placement compact-action",
                )
            }
            out += &btn(
                "run",
                "<span><b>全体を自動配置</b><small>位置・向きをすべて再計算</small></span>",
                "placement auto-action",
            );
            out += "</div></div>"
        }
        out
    }
    fn metrics(&self, a: &[V]) -> String {
        let r = &self.current()["report"];
        let v = truck(&self.s);
        let count = self.seq().len();
        if self.flow {
            return format!("<div class='flow-info {}'><b>{}　{} / {count}</b><progress value='{}' max='{count}'></progress></div>",if self.paused{"paused"}else{""},PHASE[self.phase],self.step.unwrap_or(0)+1,self.step.unwrap_or(0)+1);
        }
        let mass = n(&r["mass"]);
        let max = n(&v["max"]);
        let total = a.iter().map(|u| n(&u["g"])).sum::<i64>() + n(&self.s["extra"]);
        let missing = a.len() - count;
        let area = self
            .seq()
            .iter()
            .map(|i| {
                let u = &a[id(i)];
                n(&u["w"]) * n(&u["d"])
            })
            .sum::<i64>() as f64;
        let mut summary = format!(
            "<span class='{}'>{count} / {} 点{}</span>",
            if missing > 0 { "notice" } else { "load-count" },
            a.len(),
            if missing > 0 {
                format!("　未積載 {missing} 点")
            } else {
                String::new()
            }
        );
        summary += &format!(
            "<span class='load-weight'>{} / {} kg</span>",
            kg(mass),
            kg(max)
        );
        if total > max {
            summary += &format!(
                "<span class='bad'>{}重量超過 +{} kg</span>",
                if mass > max { "" } else { "全数で" },
                kg(if mass > max { mass - max } else { total - max })
            )
        }
        format!("<details class='metrics'><summary>{summary}<span class='more-load'>詳細を見る</span></summary><div class='load-details'>床面利用率 {:.1}%　{} {} / {} mm　補助具 {} kg</div></details>",100.*area/(n(&v["w"])*n(&v["d"]))as f64,self.axis(),num(n(&r["extent"])),num(n(&v[if self.wing(){"w"}else{"d"}])),kg(n(&self.s["extra"])))
    }
    fn overview(&self) -> String {
        let c = self.current();
        let r = &c["report"];
        let a = units(&self.s);
        let seq = self.seq();
        let active = self.active();
        let mut seen = std::collections::HashSet::new();
        let mut legend = String::new();
        for u in &a {
            let color = graphics::color(u);
            if seen.insert((color, t(&u["name"]))) {
                legend += &format!(
                    "<span><i class='dot' style='background:#{color:06x}'></i> {}</span>",
                    e(&u["name"])
                );
            }
        }
        let mut s=format!("<div class='layout'><section><div class='head bar load-head'><div class='row'><h2>積載図</h2><span class='pill prototype'>試作・実運搬不可</span></div>{}{}</div><div class='stage'><div id='scene' style='width:100%;height:100%'></div><div class='float tools'>{}{}{}",self.metrics(&a),tabs("view",self.view,&VIEWS),if self.flow{""}else{status(c)},btn("axes","XYZ 図解","compact"),btn("labels",if self.labels{"IDを隠す"}else{"IDを表示"},"compact"));
        if !self.viewer_only {
            if let Some(i) = active.filter(|_| self.step.is_none()) {
                let step =
                    planning::next_rotation(&a[i], n(&box_for(c, i)["r"])).map_or(1, |(s, _)| s);
                s += &btn(
                    &format!("turn:{i}"),
                    &format!("↻ {} を{}°回転", e(&a[i]["key"]), step * 90),
                    "turn-button",
                )
            }
        }
        s += "</div><div id='dragInfo' hidden></div>";
        if self.view == 0 {
            s += &format!(
                "<div class='zoom'>{}{}{}</div>",
                b("plus", "＋"),
                b("minus", "−"),
                b("reset", "初期")
            )
        }
        s += &format!(
            "</div><div class='bottom bar'>{}<div class='tools'>{}",
            if self.viewer_only {
                self.staff_phases()
            } else {
                tabs("phase", self.phase, &PHASE)
            },
            b("all", "全体")
        );
        if !self.flow && self.step.is_some() && self.view == 0 && full(c) && !self.finished {
            s += &b("play", "経路再生")
        }
        s += &format!(
            "{}<b>{} / {}</b>{}</div></div>",
            b("prev", "‹"),
            self.step.map_or("–".into(), |p| (p + 1).to_string()),
            seq.len(),
            b("next", "›")
        );
        if !self.viewer_only && !arr(&c["pins"]).is_empty() {
            s += "<div class='pad tools'>先積み";
            for x in arr(&c["pins"]) {
                s += &btn(
                    &format!("unpin:{x}"),
                    &format!("{} ×", e(&a[id(x)]["key"])),
                    "compact",
                )
            }
            s += "</div>"
        }
        if !self.last_action.is_empty() {
            s += &format!(
                "<div class='action-log' role='status' aria-live='polite'><b>直近の操作：</b>{}</div>",
                esc(&self.last_action)
            )
        }
        let v_cur = truck(&self.s);
        let obs_summary = format!(
            "<div class='diagram-key'><b>搬入口：</b>{}　{}　{}</div>",
            esc(&entry_label(v_cur, t(&self.s["entry"]))),
            esc(&truck_display_name(v_cur)),
            esc(&vehicle_notes(v_cur).join(" ／ "))
        );
        s += &format!(
            "<div class='diagram-key'>機材の色　{legend}</div>{obs_summary}<small class='pad'>"
        );
        s += if self.viewer_only {
            "閲覧専用。背景をドラッグして視点を回転"
        } else if self.step.is_none() {
            "選択・再クリックで詳細・ドラッグで移動・Rで回転・Escで取消。背景をドラッグして視点を回転"
        } else if self.flow {
            "経路再生中"
        } else if self.phase == 0 {
            "配置後"
        } else if self.finished {
            "取出し済"
        } else {
            "取出し前"
        };
        s += &format!(
            "</small></section><aside>{}<section><div class='head bar'><h2>{} · {}点</h2>{}</div>",
            self.palette(),
            if self.grouped {
                "機材リスト"
            } else {
                PHASE[self.phase]
            },
            seq.len(),
            btn(
                "listMode",
                if self.grouped {
                    "順番別に切替"
                } else {
                    "種類別に切替"
                },
                "link"
            )
        );
        if !self.grouped && self.view == 0 && full(c) && !seq.is_empty() {
            s += &format!(
                "<div class='flow-controls'>{}</div>",
                btn(
                    "flow",
                    if !self.flow {
                        "▶ 連続再生"
                    } else if self.paused {
                        "▶ 再開"
                    } else {
                        "Ⅱ 一時停止"
                    },
                    "primary"
                )
            )
        }
        if let Some(problem) = arr(&r["issues"]).first() {
            s += &format!("<div class='pad bad'>{}</div>", esc(&issue(problem, &a)));
        }
        if let Some(i) = active {
            let u = &a[i];
            let bx = box_for(c, i);
            let [w, d, _] = size(u, n(&bx["r"]));
            if !self.viewer_only && self.step.is_none() {
                s += &btn(
                    &format!("unload:{i}"),
                    "この1点を荷室から下ろす（パレットへ戻す）",
                    "unload",
                );
            }
            s+=&format!("<div class='pad'><h3>{}　{}</h3>{w} × {d} mm　{} kg<small>X {}　Y {} mm　{}　{}</small>{}</div>",e(&u["key"]),e(&u["name"]),kg(n(&u["g"])),bx["x"],bx["y"],e(&u["variant"]),e(&u["notes"]),if self.viewer_only {String::new()} else {btn(&format!("move:{i}"),"位置・向き・順番を修正","link")})
        }
        s += "<div class='list'>";
        if self.grouped {
            for (i, u) in arr(&self.s["units"]).iter().enumerate() {
                if n(&u["q"]) > 0 {
                    s += &format!(
                        "<div class='item'>{} × {}</div>",
                        if self.viewer_only {
                            e(&u["name"])
                        } else {
                            btn(&format!("unit:{i}"), &e(&u["name"]), "link")
                        },
                        u["q"]
                    )
                }
            }
        } else {
            for (pos, x) in seq.iter().enumerate() {
                let i = id(x);
                let u = &a[i];
                let done = self
                    .step
                    .is_some_and(|p| pos < p || pos == p && self.finished);
                let current = active == Some(i);
                s += &btn(
                    &format!("jump:{pos}"),
                    &format!(
                        "<span>{}</span><i class='dot' style='background:#{:06x}'></i><span><b>{}</b><small>{}</small></span><span>{}</span>",
                        pos + 1,
                        graphics::color(u),
                        e(&u["key"]),
                        e(&u["name"]),
                        if done {
                            "済".into()
                        } else if current {
                            "選択".into()
                        } else {
                            format!("{} kg", kg(n(&u["g"])))
                        }
                    ),
                    &format!(
                        "queue-row {} {}",
                        if current { "current" } else { "" },
                        if done { "done" } else { "" }
                    ),
                )
            }
        }
        if c.is_null() {
            return s + "</div><p class='pad'>パレットから仮置きするか、案件・条件で数量を入力して自動配置してください。</p></section></aside></div>";
        }
        let v = truck(&self.s);
        let volume = seq
            .iter()
            .map(|i| size(&a[id(i)], 0).iter().product::<i64>())
            .sum::<i64>();
        let edit_panel = if self.viewer_only {
            String::new()
        } else {
            format!(
                "<details class='position-editor' {}><summary>機材の位置・向きを数値で編集</summary><div class='orders'>{}</div></details>",
                if self.editor { "open" } else { "" },
                self.orders(true)
            )
        };
        s+=&format!("</div><div class='bottom bar'>取っ手干渉 {} 箇所 {}</div></section><section class='pad'>配置候補 {} 案　表示中 {}<small>希望順の逆転 {} 件　容積利用率 {:.1}%</small><small>{}の未使用{} {} mm</small></section></aside></div>{}{}{edit_panel}<div class='print'>{}</div>",grips(r),if self.viewer_only{String::new()}else{btn("page:4","検証レポート →","link")},arr(&self.s["choices"]).len(),id(&self.s["selected"])+1,r["inversions"],volume as f64*100./size(v,0).iter().product::<i64>()as f64,e(&self.s["entry"]),if self.wing(){"幅"}else{"長"},(n(&v[if self.wing(){"w"}else{"d"}])-n(&r["extent"])).max(0),self.problems(),self.heavy_notice(),self.checks());
        s
    }
    pub fn render(&mut self) {
        html("#freshness", &self.freshness_banner());
        if self.stale() {
            text("#freshResult", "");
        }
        if let Some(bar) = find("#roleBar") {
            let role = if self.viewer_only {
                if self.staff_session() {
                    "スタッフ用（閲覧・チェック専用）"
                } else {
                    "スタッフ用（見本・閲覧専用）"
                }
            } else if self.sample_mode {
                "事務所マスター（見本お試し）"
            } else {
                "事務所マスター（計画作成）"
            };
            let edition = if self.relay.edition > 0 {
                format!("第{}版", self.relay.edition)
            } else if self.sample_mode {
                "見本（自分の案件・元表に影響しません）".into()
            } else if self.s["case_id"] == self.demo_id {
                "見本・架空のデモ（未発行）".into()
            } else {
                "未発行".into()
            };
            let label = if !self.viewer_only && matches!(self.page, 2 | 3) {
                format!("{role}｜① 元表管理｜{}", self.catalog_status())
            } else {
                format!("{role}｜{}｜{edition}", t(&self.s["name"]))
            };
            let label = if !self.relay.blocked.is_empty() {
                "スタッフ用（閲覧・チェック専用）｜現場リンク".to_owned()
            } else if self.staff_session() {
                format!("{label}｜{}に確認済み", self.confirmed_time())
            } else {
                label
            };
            if self.viewer_only && !self.field_master && self.relay.blocked.is_empty() {
                let s = &self.s;
                let idx = id(&s["active_dispatch"]);
                let mut car = e(&s["dispatches"][idx]["label"]);
                if car.is_empty() {
                    car = format!("{}号車", idx + 1);
                }
                let stamp = if self.staff_session() {
                    format!(
                        "{}確認・第{}版{}",
                        self.confirmed_time(),
                        self.relay.edition,
                        if self.stale() { "（未確認）" } else { "" }
                    )
                } else {
                    "見本・未発行".into()
                };
                html("#roleBar",&format!("<div class='staff-id'><b>{} ｜ {}</b><span>{}　{stamp}</span><div>{car}　{}</div></div>",e(&s["name"]),e(&s["venue"]),e(&s["date"]),field::format_plate_html(active_plate(s))));
            } else {
                text("#roleBar", &label);
            }
            let _ = bar.set_attribute(
                "data-issued",
                if !self.viewer_only && self.relay.edition == 0 && !matches!(self.page, 2 | 3) {
                    "no"
                } else {
                    "yes"
                },
            );
            let _ = bar.set_attribute("data-case", t(&self.s["case_id"]));
            let _ = bar.set_attribute("data-session", &self.relay.token);
        }
        if let Some(editor) = find(".position-editor") {
            self.editor = editor.has_attribute("open")
        }
        if !self.relay.blocked.is_empty() {
            html("header", "<strong>Loadform 2 子機</strong>");
            let invalid =
                self.relay.blocked.contains("開けません") || self.relay.blocked.contains("空欄");
            let form = if self.relay.token.is_empty() || self.relay.busy {
                String::new()
            } else {
                format!("<label>確認コード<input type='password' autocomplete='off' name='sessionCode' aria-invalid='{invalid}'></label><button type='button' id='revealCode'>確認コードを表示</button>{}",btn("sessionOpen","現場データを開く","primary"))
            };
            html("main",&format!("<section class='pad'><h2>現場リンク</h2><p role='alert'>{}</p>{form}</section>",esc(&self.relay.blocked)));
            return;
        }
        let brand = if self.field_master {
            "現場マスター"
        } else if self.viewer_only {
            "Loadform 2 子機"
        } else if is_master_app() {
            "Loadform 2 Master"
        } else {
            "Loadform 2"
        };
        if self.viewer_only {
            let mut nav = format!("<strong>{brand}</strong><nav>");
            for i in [8, 9, 0, 6, 7] {
                nav += &btn(
                    &format!("page:{i}"),
                    if i == 7 && !self.field_master && !self.staff_checks() {
                        "車両情報"
                    } else if i == 9 && self.s["venue_layout"]["order_only"] == true {
                        if self.s["venue_layout"]["mode"] == "return" {
                            "撤収順"
                        } else {
                            "設置順"
                        }
                    } else {
                        TABS[i]
                    },
                    if i == self.page { "on" } else { "" },
                );
            }
            nav += &btn("fieldHelp", "？ 操作方法", "viewer-help-btn");
            html("header", &(nav + "</nav>"));
        } else {
            html("header", &self.master_nav(brand));
        }
        let s = &self.s;
        let v = truck(s);
        let body = {
            match self.page {
                8 => self.cover(),
                10 => self.selection(),
                11 => self.load_hub(),
                9 => self.setup_view(),
                1 => self.settings(),
                2 | 3 => self.master(),
                5 => self.history(),
                _ if self.worker.is_some() => {
                    "<section class='pad'>候補を独立検証しています…</section>".into()
                }
                0 if !self.viewer_only => self.overview(),
                _ if self.current().is_null() => format!(
                    "<section class='pad'>配置未計算　{}</section>",
                    if self.viewer_only {
                        "作業指揮者に確認してください".into()
                    } else {
                        b("page:1", "案件・条件を確認")
                    }
                ),
                4 => self.report(),
                6 => self.instructions(),
                7 => self.field_view(),
                _ => self.overview(),
            }
        };
        let body = if self.viewer_only && matches!(self.page, 0 | 6) && !self.current().is_null() {
            format!("{}{}", self.staff_order(), body)
        } else {
            body
        };
        let team_tag = if t(&s["team"]).is_empty() {
            String::new()
        } else {
            format!("<span class='pill'>{}</span>", e(&s["team"]))
        };
        let dispatch_tag = if arr(&s["dispatches"]).len() > 1 {
            let idx = id(&s["active_dispatch"]);
            let lbl = s["dispatches"]
                .get(idx)
                .map(|d| txt(&d["label"]))
                .filter(|l| !l.is_empty())
                .unwrap_or_else(|| format!("{}号車", idx + 1));
            format!("<span class='pass'>{}</span>", esc(&lbl))
        } else {
            String::new()
        };
        let addr_tag = if t(&s["address"]).is_empty() {
            String::new()
        } else {
            format!("　{}", e(&s["address"]))
        };
        let dispatch_bar = if arr(&s["dispatches"]).len() > 1
            && matches!(self.page, 0 | 1 | 4 | 6 | 7 | 9)
        {
            let active_idx = id(&s["active_dispatch"]);
            let dispatches_list = arr(&s["dispatches"]);
            let mut btns = String::new();
            let mut jump_opts = Vec::new();
            for (idx, d) in dispatches_list.iter().enumerate() {
                let lbl = if t(&d["label"]).is_empty() {
                    format!("{}号車", idx + 1)
                } else {
                    txt(&d["label"])
                };
                let p_raw = dispatch_plate(s, d);
                let main_no = if p_raw.is_empty() {
                    "車番未定"
                } else {
                    plate_parts(p_raw).1
                };
                let role_hint = if t(&d["role"]).is_empty() {
                    String::new()
                } else {
                    format!("・{}", t(&d["role"]))
                };
                let mark = if idx == active_idx { "● " } else { "○ " };
                let (stroke, fill) = venue::truck_color(idx);
                let selected = idx == active_idx;
                let on = if selected { "on" } else { "" };
                btns += &format!("<button data-do='selectDispatch:{idx}' aria-pressed='{selected}' class='dispatch-btn {on}' style='--truck:{stroke};--tint:{fill}'>{mark}{}{}（{}）</button>",esc(&lbl),esc(&role_hint),esc(main_no));
                jump_opts.push((
                    idx.to_string(),
                    format!("{lbl}{role_hint}（{}）", dispatch_plate_display(s, d)),
                ));
            }
            let jump_box =
                if dispatches_list.len() >= 6 || (self.viewer_only && matches!(self.page, 0 | 6)) {
                    format!(
                        "<label class='dispatch-jump'><span>担当号車へ切替</span>{}</label>",
                        options("jumpDispatch", &active_idx.to_string(), jump_opts)
                    )
                } else {
                    String::new()
                };
            format!("<div class='dispatch-switcher'><span>号車切替：</span>{jump_box}<div class='dispatch-buttons'>{btns}</div></div>")
        } else {
            String::new()
        };
        let saved = if self.viewer_only {
            String::new()
        } else {
            format!("<span class='pill'>保存{}回目</span>", s["version"])
        };
        let demo_badge = if self.sample_mode {
            "<span class='notice'>見本・架空のデモ（通常データに影響なし）</span>"
        } else if s["case_id"] == self.demo_id {
            "<span class='notice'>見本・架空のデモ</span>"
        } else {
            ""
        };
        let title=format!("<div class='case-bar'><div class='case-info'><div class='row title'>{team_tag}<h1>{}</h1>{dispatch_tag}<span class='truck-tag'>{} · {}</span>{saved}{demo_badge}{}</div><div class='muted'>{}{addr_tag}　{}　{}搬入出　{} × {} × {} mm</div>{dispatch_bar}</div><div class='case-actions'>{}</div></div>",e(&s["name"]),field::format_plate_html(active_plate(s)),e(&v["name"]),if self.dirty{"<span class='notice'>ブラウザ内に未保存</span>"}else{""},e(&s["date"]),e(&s["venue"]),if is_van_like(v){esc(&entry_label(v,t(&s["entry"])))}else{e(&s["entry"])},v["w"],v["d"],v["h"],self.controls());
        let (links, workflow) = if self.viewer_only {
            (String::new(), String::new())
        } else {
            (self.shortcuts(), self.workflow_panel())
        };
        let title = if !self.viewer_only && matches!(self.page, 2 | 3) {
            String::new()
        } else if !self.viewer_only
            && (matches!(self.page, 8 | 10 | 11 | 5) || (self.page == 9 && !self.venue.map_open))
        {
            format!("<div class='case-bar'><div class='title row'><h1>{}</h1><span class='pill'>保存{}回目</span>{demo_badge}{}{}</div>{}</div>",e(&s["name"]),s["version"],if self.dirty {"<span class='notice'>未保存</span>"}else{""},if self.relay_needs_update() {"<span class='notice'>子機へ未反映</span>"}else{""},if self.page==5 {format!("<div class='tools'>{}{}</div>",b("showHistory","保存履歴へ ↓"),self.controls())}else{self.controls()})
        } else {
            title
        };
        let title = if self.viewer_only && !self.field_master {
            let fresh = if self.page == 7 && self.staff_checks() {
                String::new()
            } else {
                self.staff_freshness_strip()
            };
            let lead = if self.page == 8 {
                format!(
                    "<div class='staff-start'>{} {}　{}{}</div>",
                    e(&s["time"]),
                    e(&s["address"]),
                    btn("page:0", "順番を見る", "primary"),
                    if self.staff_checks() {
                        b("page:7", "現場チェック")
                    } else {
                        String::new()
                    }
                )
            } else {
                String::new()
            };
            format!("{fresh}{lead}{dispatch_bar}")
        } else {
            title
        };
        self.drag = None;
        self.card_drag = None;
        self.venue.drag = None;
        self.venue.setup_drag = None;
        let scroll = find("#paletteCards").map(|cards| cards.scroll_top());
        let vscroll = find("#venuePaletteCards").map(|cards| cards.scroll_top());
        let banner = self.update_banner();
        let (shortcuts, more) = if matches!(self.page, 2 | 3 | 8 | 9 | 10 | 11 | 5) {
            ("", links.as_str())
        } else {
            (links.as_str(), "")
        };
        html("main",&format!("{shortcuts}{banner}{title}{workflow}<div id='body'>{body}</div>{more}<footer>△　{NOTICE}　床置き・直進限定。軸重・固定・人体動作は未評価。 <a href='guide.html#terms'>利用条件・免責事項</a></footer>"));
        if self.page == 7 && !self.field.plate_verified {
            if let Some(button) = find("[data-do=fieldComplete]") {
                let _ = button.set_attribute("disabled", "");
            }
        }
        if self.stale() || (self.page == 7 && self.date_pending()) {
            let nodes = el("main")
                .query_selector_all(
                    ".field-gate button,.field-gate input,.field-check-row,[data-do=fieldComplete]",
                )
                .unwrap();
            for i in 0..nodes.length() {
                let _ = nodes
                    .get(i)
                    .unwrap()
                    .unchecked_into::<Element>()
                    .set_attribute("disabled", "");
            }
        }
        if let (Some(scroll), Some(cards)) = (scroll, find("#paletteCards")) {
            cards.set_scroll_top(scroll);
        }
        if let (Some(vscroll), Some(cards)) = (vscroll, find("#venuePaletteCards")) {
            cards.set_scroll_top(vscroll);
        }
        if self.page == 10 {
            self.pick_preview();
        }
        if self.page == 1 {
            self.preview();
        }
        if find("#scene").is_some() {
            self.draw();
            if let Some(row) = find(".queue-row.current") {
                let list = el(".list");
                list.set_scroll_top(
                    (row.get_bounding_client_rect().top()
                        - list.get_bounding_client_rect().top()
                        - 45.) as i32,
                )
            }
        }
    }
}
