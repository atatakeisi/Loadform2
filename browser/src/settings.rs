use super::*;
pub const AXES: &str = include_str!("axes.html");
fn truck_label(v: &V) -> String {
    format!("{} ｜ {} ｜ {}", plate(v), t(&v["name"]), t(&v["id"]))
}
pub fn plate(v: &V) -> &str {
    let p = registered(v).next().unwrap_or("");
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
    pub fn plate_fields(&self, v: &V) -> String {
        let s = &self.s;
        let active = id(&s["active_dispatch"]);
        let value = if v["id"] == s["vehicle"] {
            active_plate(s)
        } else {
            free_plate(s, v, active)
        };
        let mut choices = vec![(String::new(), "手入力・傭車".into())];
        choices.extend(registered(v).map(|p| (p.to_owned(), p.to_owned())));
        let count = 1 + arr(&s["dispatches"])
            .iter()
            .enumerate()
            .filter(|(i, d)| *i != active && d["vehicle"] == v["id"])
            .count();
        let fleet = id(&v["fleet_count"]);
        let warning = if count > fleet {
            format!("<small class='notice'>保管 {fleet} 台を超える配車（{count} 台）です。追加手配の車番を確認してください。</small>")
        } else {
            String::new()
        };
        format!("{}<label>当日車番（手入力可）<input name='dispatchPlate' maxlength='40' value='{}' placeholder='例：品川 100 あ 10-01'>{warning}</label>",
            label("登録車番から選択", options("plateChoice",value,choices)),esc(value))
    }
    pub fn picker(&self) -> String {
        let mut list = vec![];
        for v in arr(&self.s["trucks"]) {
            for d in entries(v) {
                list.push((
                    format!("{}:{d}", t(&v["id"])),
                    format!(
                        "{} · {} · {d}",
                        if v["id"] == self.s["vehicle"] {
                            active_plate(&self.s)
                        } else {
                            plate(v)
                        },
                        t(&v["name"])
                    ),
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
                    "<p>{} × {} × {} mm　{} kg</p><div class='form'>{}{}</div>",
                    v["w"],
                    v["d"],
                    v["h"],
                    kg(n(&v["max"])),
                    self.plate_fields(v),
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
            let mark = if idx == active_idx { "● " } else { "○ " };
            dispatch_tabs += &btn(
                &format!("selectDispatch:{idx}"),
                &format!("{mark}{}（{}）", esc(&lbl), esc(dispatch_plate(s, d))),
                if idx == active_idx {
                    "dispatch-btn on"
                } else {
                    "dispatch-btn"
                },
            );
        }
        let remove_btn = if dispatches.len() > 1 {
            b("removeDispatch", "この号車を削除")
        } else {
            String::new()
        };
        let mut out = format!(
            "<section class='pad'><div class='bar'><h2>配車（トラック号車の管理 · 全 {} 台）</h2><div class='tools'>{}{remove_btn}</div></div><div class='dispatch-buttons' style='margin-top:10px'>{dispatch_tabs}</div><div class='form' style='margin-top:10px'>{}</div></section><section class='pad'><div class='bar'><h2>案件・条件（{} を編集中）</h2><div class='tools'>{}{}{}{}</div></div><div class='form'>",
            dispatches.len(),
            b("addDispatch", "＋ 号車を追加"),
            label("この号車の表示名（例：1号車 PA）", field("dispatchLabel", &cur_label, "text")),
            esc(&cur_label),
            b("new", "新規"),
            b("duplicate", "案件複製"),
            b("returnTrip", "↩ 撤収便（帰り）を作成"),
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
        out += &label("車種", self.vehicle_select("vehicle", t(&s["vehicle"])));
        out += &format!(
            "<div id='plateFields' style='display:contents'>{}</div>",
            self.plate_fields(truck(s))
        );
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
        out += "<datalist id='zoneList'><option value='ステージ'><option value='FOH'><option value='モニター'><option value='電源・卓'><option value='共通'></datalist>";
        let mut head_cols = vec!["運搬単位".to_string(), "設置場所".to_string()];
        for (d, disp) in dispatches.iter().enumerate() {
            let lbl = if t(&disp["label"]).is_empty() {
                format!("{}号車", d + 1)
            } else {
                txt(&disp["label"])
            };
            let lbl = esc(&lbl).replace('|', "&#124;");
            head_cols.push(if d == active_idx {
                format!("{lbl}（編集中）")
            } else {
                lbl
            });
        }
        head_cols.extend([
            "全号車合計 / 保有総数（在庫）・残数".into(),
            "積込順位".into(),
            "積込条件".into(),
            "荷降順位".into(),
            "荷降条件".into(),
        ]);
        let mut rows = String::new();
        for (i, u) in arr(&s["units"]).iter().enumerate() {
            let uid = t(&u["id"]);
            let stock = n(&u["stock"]);
            let sum = used_total(s, u);
            rows += &format!(
                "<tr><td>{} <small>{}</small></td><td><input name='zone{i}' list='zoneList' value='{}' placeholder='例：ステージ' style='width:105px'></td>",
                e(&u["name"]),
                e(&u["id"]),
                e(&u["zone"])
            );
            for (d, disp) in dispatches.iter().enumerate() {
                let q_val = if d == active_idx {
                    n(&u["q"])
                } else {
                    disp["q"].get(uid).map(n).unwrap_or(0)
                };
                let fname = if d == active_idx {
                    format!("q{i}")
                } else {
                    format!("dq_{d}_{i}")
                };
                rows += &format!("<td><input type='number' min='0' max='{}' name='{fname}' value='{q_val}'></td>",(stock-sum+q_val).min(300));
            }
            let over = sum > stock;
            rows += &format!(
                "<td><span id='stockSum{i}' class='{}'>{sum} / {stock}　残 {}{}</span></td>",
                if over { "bad" } else { "pill" },
                stock - sum,
                if over { " 超過" } else { "" }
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
        out += &table(&head_cols.join("|"), rows);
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
        out += "<small>※ 配置に関わる変更を反映した号車は未計算に戻ります（自動配置は「反映して再計算」）</small></div>";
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
        let active_idx = id(&self.s["active_dispatch"]);
        let d_len = arr(&self.s["dispatches"]).len();
        let mut dims = vec![];
        for (i, u) in arr(&self.s["units"]).iter().enumerate() {
            let cur_q = int(&format!("q{i}")).unwrap_or(0).clamp(0, 300);
            let mut inputs = vec![];
            let mut sum = 0;
            for d in 0..d_len {
                let name = if d == active_idx {
                    format!("q{i}")
                } else {
                    format!("dq_{d}_{i}")
                };
                let input = el(&format!("[name={name}]"));
                let qty = prop(&input, "value").parse::<i64>().unwrap_or(0).max(0);
                sum = i64::saturating_add(sum, qty);
                inputs.push((input, qty));
            }
            let stock = n(&u["stock"]);
            for (input, qty) in inputs {
                let limit = (stock - (sum - qty)).clamp(0, 300);
                let _ = input.set_attribute("max", &limit.to_string());
                if limit == 0 && qty == 0 {
                    let _ = input.set_attribute("disabled", "");
                } else {
                    let _ = input.remove_attribute("disabled");
                }
            }
            if let Some(badge) = find(&format!("#stockSum{i}")) {
                let over = sum > stock;
                badge.set_class_name(if over { "bad" } else { "pill" });
                badge.set_text_content(Some(&format!(
                    "{sum} / {stock}　残 {}{}",
                    stock - sum,
                    if over { " 超過" } else { "" }
                )));
            }
            let [w, d, _] = size(u, 0);
            dims.extend(std::iter::repeat_n((w, d), cur_q as usize))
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
            slot["plate"] = json!(input("dispatchPlate"));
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
        let d_len = arr(&s["dispatches"]).len();
        let unit_ids: Vec<(String, String, i64)> = arr(&s["units"])
            .iter()
            .map(|u| (txt(&u["id"]), txt(&u["name"]), n(&u["stock"])))
            .collect();
        let mut other_updates: Vec<(usize, String, i64)> = vec![];
        for (i, (uid, uname, stock)) in unit_ids.iter().enumerate() {
            let cur_q = int(&format!("q{i}"))?;
            need(
                (0..=300).contains(&cur_q),
                "数量は 0〜300 で入力してください",
            )?;
            let mut sum = cur_q;
            for d in 0..d_len {
                if d != active_idx {
                    let oq = int(&format!("dq_{d}_{i}"))?;
                    need(
                        (0..=300).contains(&oq),
                        "他号車の数量は 0〜300 で入力してください",
                    )?;
                    sum += oq;
                    other_updates.push((d, uid.clone(), oq));
                }
            }
            need(
                sum <= *stock,
                &format!("{uname}（{uid}）の全号車合計 {sum} が倉庫在庫 {stock} を超えています"),
            )?;
        }
        for (i, u) in s["units"].as_array_mut().unwrap().iter_mut().enumerate() {
            u["zone"] = json!(input(&format!("zone{i}")));
            u["q"] = json!(int(&format!("q{i}"))?);
            for k in 0..2usize {
                u["rank"][k] = json!(int(&format!("rank{k}{i}"))?);
                u["mode"][k] = json!(input(&format!("mode{k}{i}")))
            }
        }
        for (d, uid, oq) in other_updates {
            if let Some(slot) = s["dispatches"].get_mut(d) {
                let prev = slot["q"].get(&uid).map(n).unwrap_or(0);
                if prev != oq {
                    if !slot["q"].is_object() {
                        slot["q"] = json!({});
                    }
                    slot["q"][&uid] = json!(oq);
                    slot["choices"] = json!([]);
                    slot["selected"] = json!(0);
                }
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
            // A label, zone, or another truck's quantities do not invalidate this layout.
            let mut old_job = job(&self.s);
            let mut next_job = job(&s);
            for j in [&mut old_job, &mut next_job] {
                for u in j["units"].as_array_mut().unwrap() {
                    u["zone"] = V::Null;
                }
            }
            if old_job != next_job {
                s["choices"] = json!([]);
                s["selected"] = json!(0);
            }
            reconcile_venue_from_dispatches(&mut s);
            let next = valid(s)?;
            self.replace(next, 1, true);
            if notify {
                toast("変更を反映しました。未計算の号車は再計算してください")
            }
        }
        self.modified = false;
        Ok(())
    }
}
