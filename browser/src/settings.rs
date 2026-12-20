use super::*;
pub const AXES: &str = include_str!("axes.html");
fn truck_label(v: &V) -> String {
    format!("{} ｜ {} ｜ {}", plate(v), t(&v["name"]), t(&v["id"]))
}
pub fn plate(v: &V) -> &str {
    let p = t(&v["plate"]);
    if p.is_empty() {
        "車番未登録"
    } else {
        p
    }
}
fn entries(v: &V) -> Vec<&'static str> {
    ["後方", "左側", "右側"]
        .into_iter()
        .filter(|k| *k == "後方" || side(v, k).is_some())
        .collect()
}
impl App {
    fn vehicle_select(&self, name: &str, key: &str) -> String {
        options(
            name,
            key,
            arr(&self.s["trucks"])
                .iter()
                .map(|v| (txt(&v["id"]), truck_label(v))),
        )
    }
    pub fn picker(&self) -> String {
        let mut list = vec![];
        for v in arr(&self.s["trucks"]) {
            for d in entries(v) {
                list.push((
                    format!("{}:{d}", t(&v["id"])),
                    format!("{} · {} · {d}", plate(v), t(&v["name"])),
                ))
            }
        }
        format!(
            "<label class='vehicle-picker'><span>トラック・搬入口</span>{}</label>",
            options(
                "quickTruck",
                &format!("{}:{}", t(&self.s["vehicle"]), t(&self.s["entry"])),
                list
            )
        )
    }
    pub fn switch_dialog(&self) {
        let v = input("quickTruck");
        let Some((key, entry)) = v.split_once(':') else {
            return;
        };
        set_value(
            "[name=quickTruck]",
            &format!("{}:{}", t(&self.s["vehicle"]), t(&self.s["entry"])),
        );
        modal("トラックを選択",format!("{}<div id='truckPreview'></div><p>車両・搬入口の変更で先積みを解除し再計算します。</p>",label("車番・車両名・ID",self.vehicle_select("switchTruck",key))),btn("useTruck","この車両で再計算","primary"));
        self.switch_info(entry)
    }
    pub fn switch_info(&self, entry: &str) {
        let key = input("switchTruck");
        if let Some(v) = arr(&self.s["trucks"]).iter().find(|x| x["id"] == key) {
            html(
                "#truckPreview",
                &format!(
                    "<p>{} × {} × {} mm　{} kg</p>{}",
                    v["w"],
                    v["d"],
                    v["h"],
                    kg(n(&v["max"])),
                    label("搬入口", select("switchEntry", entry, &entries(v)))
                ),
            )
        }
    }
    pub fn rule(&self, p: &V) -> String {
        let options_for = |name: &str, i: usize| {
            options(
                name,
                t(&p[i]),
                std::iter::once(("".into(), "選択".into())).chain(
                    arr(&self.s["units"]).iter().map(|v| {
                        (
                            txt(&v["id"]),
                            format!("{} ({})", t(&v["name"]), t(&v["id"])),
                        )
                    }),
                ),
            )
        };
        format!(
            "<div class='order-rule'>{} → {}{}</div>",
            options_for("first", 0),
            options_for("second", 1),
            b("removeRule", "解除")
        )
    }
    pub fn settings(&self) -> String {
        let s = &self.s;
        let active_idx = id(&s["active_dispatch"]);
        let dispatches = arr(&s["dispatches"]);
        let cur_label = dispatches
            .get(active_idx)
            .map(|d| txt(&d["label"]))
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| format!("{}号車", active_idx + 1));
        let mut dispatch_tabs = String::new();
        for (idx, d) in dispatches.iter().enumerate() {
            let lbl = if t(&d["label"]).is_empty() {
                format!("{}号車", idx + 1)
            } else {
                txt(&d["label"])
            };
            let tr = truck_by_id(s, t(&d["vehicle"]));
            dispatch_tabs += &btn(
                &format!("selectDispatch:{idx}"),
                &format!("{lbl}（{}）", plate(tr)),
                if idx == active_idx { "on" } else { "" },
            );
        }
        let remove_btn = if dispatches.len() > 1 {
            b("removeDispatch", "この号車を削除")
        } else {
            String::new()
        };
        let mut out = format!(
            "<section class='pad'><div class='bar'><h2>配車（トラック号車の管理 · 全 {} 台）</h2><div class='tools'>{}{remove_btn}</div></div><div class='tabs' style='margin-top:10px;flex-wrap:wrap'>{dispatch_tabs}</div><div class='form' style='margin-top:10px'>{}</div></section><section class='pad'><div class='bar'><h2>案件・条件（{} を編集中）</h2><div class='tools'>{}{}{}</div></div><div class='form'>",
            dispatches.len(),
            b("addDispatch", "＋ 号車を追加"),
            label("この号車の表示名（例：1号車 PA）", field("dispatchLabel", &cur_label, "text")),
            esc(&cur_label),
            b("new", "新規"),
            b("duplicate", "案件複製"),
            btn("apply", "反映して再計算", "primary")
        );
        for (k, title) in [
            ("date", "開催日（例：2026-12-20）"),
            ("time", "時刻（例：09:00〜21:00）"),
            ("name", "フェス名称"),
            ("venue", "会場名称"),
            ("address", "会場住所"),
            ("team", "運搬チーム名"),
            ("leader", "作業指揮者"),
        ] {
            out += &label(title, field(k, t(&s[k]), "text"))
        }
        out += &label(
            "補助具など kg",
            field("extra", kg(n(&s["extra"])).replace(',', ""), "number"),
        );
        out += &label("車両", self.vehicle_select("vehicle", t(&s["vehicle"])));
        let mut opts = vec!["後方", "左側", "右側"];
        if s["entry"] == "側面" {
            opts.push("側面")
        }
        out += &label("積込・荷降の開口", select("entry", t(&s["entry"]), &opts));
        out+="</div><p id='entryInfo' class='hint-box'></p><div class='mode-guide'><div class='mode-free'><b>自由</b>順位を評価せず、配置しやすい順に入れます。</div><div class='mode-pref'><b>優先</b>小さい番号を先に狙います（必要なら逆転可）。</div><div class='mode-hard'><b>厳守</b>厳守同士は必ず小さい番号を先にします。</div></div></section>";
        let mut plan = include_str!("planning.html").replace("@axes@", AXES);
        for k in ["gap", "spacing", "seed", "budget"] {
            plan = plan.replace(&format!("@{k}@"), &txt(&s[k]))
        }
        out += &plan;
        let mut rows = String::new();
        for (i, u) in arr(&s["units"]).iter().enumerate() {
            rows += &format!(
                "<tr><td>{} <small>{}</small></td><td>{}</td><td>{}</td>",
                e(&u["name"]),
                e(&u["id"]),
                u["stock"],
                field(&format!("q{i}"), &u["q"], "number")
            );
            for k in 0..2usize {
                rows += &format!(
                    "<td>{}</td><td>{}</td>",
                    field(&format!("rank{k}{i}"), &u["rank"][k], "number"),
                    select(
                        &format!("mode{k}{i}"),
                        t(&u["mode"][k]),
                        &["自由", "優先", "厳守"]
                    )
                )
            }
            rows += "</tr>"
        }
        out += "<section>";
        out += &table(
            "運搬単位|在庫|数量|積込順位|積込条件|荷降順位|荷降条件",
            rows,
        );
        out += "<div class='pad'>";
        for k in 0..2usize {
            out += &format!(
                "<h3>{}順の指定</h3><div id='rules{k}'>{}</div>{}",
                PHASE[k],
                arr(&s["edges"][k])
                    .iter()
                    .map(|p| self.rule(p))
                    .collect::<String>(),
                b(&format!("addRule:{k}"), "順番を追加")
            )
        }
        out += "<div class='apply-bar'>";
        out += &b("applyOnly", "条件のみ反映");
        out += "<small>※ 現在の配置をクリアして条件だけ反映します（自動配置は「反映して再計算」）</small></div>";
        out + "</div></section>"
    }
    pub fn preview(&self) -> Option<i64> {
        let gap = int("gap").ok()?.clamp(0, 10000);
        let spacing = int("spacing").ok()?.clamp(0, 10000);
        let key = input("vehicle");
        let v = arr(&self.s["trucks"]).iter().find(|x| x["id"] == key)?;
        let entry = input("entry");
        text(
            "#entryInfo",
            if entry == "後方" {
                "後方開口から前方へ積みます"
            } else if side(v, &entry).is_some() {
                "ウイング開口の反対側へ積みます"
            } else {
                "選択した開口を先に登録してください"
            },
        );
        text(
            "#passWidth",
            &format!("例　幅980 ＋ {gap} × 2 ＝ {} mm", 980 + 2 * gap),
        );
        text("#spaceSize", &format!("隣り合う2点の間に {spacing} mm"));
        let budget = int("budget").unwrap_or(0);
        text(
            "#trialHint",
            &if budget < 5 {
                "5回未満では seed は使われません".into()
            } else {
                format!("{budget}回のうち {} 回で seed を使用", budget / 5)
            },
        );
        let mut dims = vec![];
        for (i, u) in arr(&self.s["units"]).iter().enumerate() {
            let [w, d, _] = size(u, 0);
            dims.extend(std::iter::repeat_n(
                (w, d),
                int(&format!("q{i}")).unwrap_or(0).clamp(0, 300) as usize,
            ))
        }
        dims.sort_by_key(|&(w, d)| w.min(d));
        let len = dims.len();
        if len == 0 {
            text("#floorHint", "数量を入力してください");
            text("#ratioPreview", "");
            return None;
        }
        let short = |i: usize| dims[i].0.min(dims[i].1);
        let median = (short(len / 2) + short((len - 1) / 2)) as f64 / 2.;
        let ratio = |g: i64| {
            dims.iter().map(|(w, d)| (w + g) * (d + g)).sum::<i64>() as f64 * 100.
                / ((n(&v["w"]) + g) * (n(&v["d"]) + g)) as f64
        };
        let req = ratio(spacing);
        text(
            "#floorHint",
            &format!(
                "床面積の比率（障害物未控除）　隙間なし {:.1}% → 隙間込み {req:.1}%　{}",
                ratio(0),
                if req > 100. {
                    "面積不足のため全数を配置できません"
                } else {
                    "100%以下でも開口や順序により積み残す場合があります"
                }
            ),
        );
        let mm = input("ratio")
            .parse::<f64>()
            .ok()
            .filter(|r| r.is_finite() && *r >= 0.)
            .map(|r| (r * median / 100.).ceil() as i64)
            .filter(|m| *m <= 10000);
        text(
            "#ratioPreview",
            &format!(
                "中央値 {median} mm {}",
                mm.map(|m| format!("→ {m} mm")).unwrap_or_default()
            ),
        );
        mm
    }
    pub fn apply(&mut self, notify: bool) -> R {
        let mut s = self.s.clone();
        let active_idx = id(&s["active_dispatch"]);
        let new_label = input("dispatchLabel");
        if let Some(slot) = s["dispatches"].get_mut(active_idx) {
            slot["label"] = json!(if new_label.is_empty() {
                format!("{}号車", active_idx + 1)
            } else {
                new_label
            });
        }
        for k in [
            "team", "leader", "name", "venue", "address", "date", "time", "vehicle", "entry",
        ] {
            s[k] = json!(input(k))
        }
        need(s["entry"] != "側面", "搬入口の左右を選択してください")?;
        for k in ["gap", "spacing", "seed", "budget"] {
            s[k] = json!(int(k)?)
        }
        s["extra"] = json!(grams(&input("extra"))?);
        for (i, u) in s["units"].as_array_mut().unwrap().iter_mut().enumerate() {
            u["q"] = json!(int(&format!("q{i}"))?);
            for k in 0..2usize {
                u["rank"][k] = json!(int(&format!("rank{k}{i}"))?);
                u["mode"][k] = json!(input(&format!("mode{k}{i}")))
            }
        }
        for k in 0..2usize {
            let mut rules = vec![];
            let items = el(&format!("#rules{k}"))
                .query_selector_all(".order-rule")
                .unwrap();
            for i in 0..items.length() {
                let item: Element = items.get(i).unwrap().unchecked_into();
                let read = |name: &str| {
                    prop(
                        &item
                            .query_selector(&format!("[name={name}]"))
                            .unwrap()
                            .unwrap(),
                        "value",
                    )
                };
                let (x, y) = (read("first"), read("second"));
                need(
                    x != y && !x.is_empty() && !y.is_empty(),
                    "異なる機材を選択してください",
                )?;
                let pair = json!([x, y]);
                if !rules.contains(&pair) {
                    rules.push(pair)
                }
            }
            s["edges"][k] = json!(rules)
        }
        let mut metadata = self.s.clone();
        for k in ["team", "leader", "name", "venue", "address", "date", "time"] {
            metadata[k] = s[k].clone()
        }
        if s == metadata {
            let next = valid(s)?;
            self.dirty |= next != self.s;
            self.s = next;
            for (prev, _) in &mut self.undo {
                for k in ["team", "leader", "name", "venue", "address", "date", "time"] {
                    prev[k] = self.s[k].clone()
                }
            }
        } else {
            s["choices"] = json!([]);
            s["selected"] = json!(0);
            let next = valid(s)?;
            if arr(&next["units"]).iter().any(|u| n(&u["q"]) > 0)
                && arr(&next["edges"]).iter().any(|a| !arr(a).is_empty())
            {
                let mut j = job(&next);
                j["plan"] = json!({"boxes":[],"order":[[],[]]});
                solve(&j)?;
            }
            self.replace(next, 1, true);
            if notify {
                toast("変更を反映しました。再計算してください")
            }
        }
        self.modified = false;
        Ok(())
    }
}
