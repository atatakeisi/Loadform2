use super::*;
pub const AXES: &str = include_str!("axes.html");
fn truck_label(v: &V) -> String {
    format!(
        "{} ｜ {} ｜ {}",
        plate(v),
        truck_display_name(v),
        t(&v["id"])
    )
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
        let pending = s["dispatches"]
            .get(active)
            .is_some_and(|d| d["plate_pending"] == true);
        let value = if pending {
            ""
        } else if v["id"] == s["vehicle"] {
            active_plate(s)
        } else {
            free_plate(s, v, active)
        };
        let mut choices = vec![(String::new(), "手入力・レンタカー・車番未定".into())];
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
        let pending_checked = if pending { "checked" } else { "" };
        format!("{}<label>当日車番（手入力可・空欄は車番未定）<input name='dispatchPlate' maxlength='40' value='{}' placeholder='例：品川 400 あ 11-11'>{warning}</label><label class='inline-check'><input type='checkbox' name='dispatchPlatePending' {pending_checked}> 車番未定のまま計画する（後から割り当て可）</label>",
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
            "<label class='vehicle-picker'><span>車両・搬入口</span>{}</label>",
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
        modal("車両（トラック・バン）を選択",format!("{}<div id='truckPreview'></div><p>車両・搬入口の変更で先積みを解除し再計算します。</p>",label("車番・車両名・車種・ID",self.vehicle_select("switchTruck",key))),btn("useTruck","この車両で再計算","primary"));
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
        let cur_d = dispatches.get(active_idx);
        let cur_label = cur_d
            .map(|d| txt(&d["label"]))
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| format!("{}号車", active_idx + 1));
        let cur_role = cur_d.map(|d| txt(&d["role"])).unwrap_or_default();
        let cur_zone_note = cur_d.map(|d| txt(&d["zone_note"])).unwrap_or_default();
        let cur_assignee = cur_d.map(|d| txt(&d["assignee"])).unwrap_or_default();
        let mut dispatch_tabs = String::new();
        for (idx, d) in dispatches.iter().enumerate() {
            let lbl = if t(&d["label"]).is_empty() {
                format!("{}号車", idx + 1)
            } else {
                txt(&d["label"])
            };
            let mark = if idx == active_idx { "● " } else { "○ " };
            let (stroke, fill) = venue::truck_color(idx);
            dispatch_tabs += &format!(
                "<button type='button' data-do='selectDispatch:{idx}' aria-pressed='{}' class='dispatch-btn {}' style='--truck:{stroke};--tint:{fill}'>{mark}{}（{}）</button>",
                idx == active_idx,
                if idx == active_idx { "on" } else { "" },
                esc(&lbl),
                esc(dispatch_plate_display(s, d))
            );
        }
        let move_up_btn = if active_idx > 0 {
            b(&format!("dispatchUp:{active_idx}"), "← 号車順を前へ")
        } else {
            "<button type='button' disabled>← 号車順を前へ</button>".into()
        };
        let move_down_btn = if active_idx + 1 < dispatches.len() {
            b(&format!("dispatchDown:{active_idx}"), "号車順を後ろへ →")
        } else {
            "<button type='button' disabled>号車順を後ろへ →</button>".into()
        };
        let remove_btn = if dispatches.len() > 1 {
            b("removeDispatch", "この号車を削除")
        } else {
            "<small>最後の1台は削除できません</small>".into()
        };
        let promote_btn = if truck(s)["temp_vehicle"] == true
            && arr(&self.inventory["trucks"])
                .iter()
                .all(|t0| t0["id"] != truck(s)["id"])
        {
            b(&format!("promoteRental:{active_idx}"), "この一時車両を元表へ登録")
        } else {
            String::new()
        };
        let add_disabled = dispatches.len() >= MAX_DISPATCHES;
        let add_btn = if add_disabled {
            "<button type='button' disabled>上限10台に到達</button>".into()
        } else {
            b("addDispatch", "＋ 号車を追加")
        };
        let pending_btn = if add_disabled {
            String::new()
        } else {
            b("openPendingModal", "＋ 車番未定の号車")
        };
        let rental_btn = if add_disabled {
            String::new()
        } else {
            b("openRentalModal", "＋ レンタカー一時追加")
        };
        let issued_change_note = if !self.relay.token.is_empty() {
            "<p class='edition-draft-note' style='margin-top:8px'>発行済み案件です。車番未定の確定・車番変更・号車順変更は、改訂版としてスタッフへ届きます。</p>"
        } else {
            "<p class='hint-box' style='margin-top:8px'>号車順の入れ替え（前へ／後ろへ）では車番や積荷は変わりません。車番変更とは別操作です。1案件の上限は最大 10 台です。</p>"
        };
        let mut out = format!(
            "<section class='pad'><div class='bar'><h2>配車（案件で使う号車の管理 · 全 {} / 最大 10 台）</h2><div class='tools'>{add_btn}{pending_btn}{rental_btn}{move_up_btn}{move_down_btn}{promote_btn}{remove_btn}</div></div><div class='dispatch-buttons' style='margin-top:10px'>{dispatch_tabs}</div>{issued_change_note}<div class='form' style='margin-top:10px'>{}{}{}{}</div></section><section class='pad'><div class='bar'><h2>案件・条件（{} を編集中）</h2><div class='tools'>{}{}{}{}</div></div><div class='form'>",
            dispatches.len(),
            label("号車表示名（例：1号車）", field("dispatchLabel", &cur_label, "text")),
            label("役割（例：PA・メイン、照明）", field("dispatchRole", &cur_role, "text")),
            label("担当設置場所（例：ステージ下手）", field("dispatchZoneNote", &cur_zone_note, "text")),
            label("担当者（任意）", field("dispatchAssignee", &cur_assignee, "text")),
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
                "後方開口（バックドア）から前方へ積みます"
            } else if side(v, &entry).is_some() {
                if is_van_like(v) {
                    "側面スライドドアから反対側へ積みます"
                } else {
                    "ウイング／側面開口の反対側へ積みます"
                }
            } else {
                "選択した開口を先に車両詳細で登録してください"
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
        let new_plate = input("dispatchPlate");
        let pending_checked = find("[name=dispatchPlatePending]")
            .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
            .is_some_and(|el| el.checked());
        if let Some(slot) = s["dispatches"].get_mut(active_idx) {
            if pending_checked || new_plate.trim().is_empty() {
                slot["plate"] = json!("");
                slot["plate_pending"] = json!(true);
            } else {
                slot["plate"] = json!(new_plate.trim());
                if let Some(obj) = slot.as_object_mut() {
                    obj.remove("plate_pending");
                }
            }
            slot["label"] = json!(if new_label.is_empty() {
                format!("{}号車", active_idx + 1)
            } else {
                new_label
            });
            for (in_name, key) in [
                ("dispatchRole", "role"),
                ("dispatchZoneNote", "zone_note"),
                ("dispatchAssignee", "assignee"),
            ] {
                let val = input(in_name);
                if val.is_empty() {
                    if let Some(obj) = slot.as_object_mut() {
                        obj.remove(key);
                    }
                } else {
                    slot[key] = json!(val);
                }
            }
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

    pub fn open_pending_dispatch_modal(&self) -> R {
        self.require_editor()?;
        need(
            arr(&self.s["dispatches"]).len() < MAX_DISPATCHES,
            "1案件の上限（10台）に達しています",
        )?;
        let truck_opts = arr(&self.s["trucks"]).iter().map(|v| {
            (
                txt(&v["id"]),
                format!(
                    "{}（{}×{}×{} mm・最大 {} kg）",
                    truck_display_name(v),
                    v["w"],
                    v["d"],
                    v["h"],
                    kg(n(&v["max"]))
                ),
            )
        });
        let first_id = arr(&self.s["trucks"])
            .first()
            .map(|v| txt(&v["id"]))
            .unwrap_or_default();
        let body = format!(
            "<p>当日使う車番がまだ決まっていない号車を追加します。同じ車両の型を複数台追加でき、後から車番を割り当てられます。</p>\
             <div class='form'>\
               {}\
               <label>役割（任意・例：楽器、照明）<input name='pendRole' maxlength='60' placeholder='例：楽器搬入'></label>\
               <label>担当設置場所（任意）<input name='pendZone' maxlength='80' placeholder='例：ステージ下手'></label>\
               <label>担当者（任意）<input name='pendAssignee' maxlength='60' placeholder='例：佐藤'></label>\
             </div>\
             <p class='hint-box' style='margin-top:10px'>※ 発行済み案件で後から車番を確定・変更した場合は、改訂版としてスタッフへ届きます。</p>",
            label("車両の型", options("pendVehicle", &first_id, truck_opts))
        );
        modal(
            "車番未定の号車を追加",
            body,
            b("close", "キャンセル") + &btn("commitPendingDispatch", "車番未定で号車を追加", "primary"),
        );
        Ok(())
    }

    pub fn commit_pending_dispatch(&mut self) -> R {
        self.require_editor()?;
        let vid = input("pendVehicle");
        let role = input("pendRole");
        let zone = input("pendZone");
        let assignee = input("pendAssignee");
        let mut s = self.s.clone();
        let idx = add_pending_dispatch(&mut s, &vid, &role, &assignee, &zone)?;
        let next = valid(s)?;
        let keep_page = self.page;
        close();
        if keep_page == 10 {
            self.update_fleet(next)?;
        } else {
            self.show_dispatch(next, keep_page, true);
            self.render();
        }
        toast(&format!(
            "{}号車（車番未定）を追加しました。車番が決まったら後から割り当てできます",
            idx + 1
        ));
        Ok(())
    }

    pub fn open_rental_modal(&self, preset: Option<usize>) -> R {
        self.require_editor()?;
        need(
            arr(&self.s["dispatches"]).len() < MAX_DISPATCHES,
            "1案件の上限（10台）に達しています",
        )?;
        let base = preset.map(master::preset_truck).unwrap_or_else(|| {
            let mut b = master::preset_truck(0);
            b["name"] = json!("レンタカー ハイエース");
            b
        });
        let preset_btns: String = master::PRESET_LABELS
            .iter()
            .enumerate()
            .map(|(idx, lbl)| b(&format!("rentalPreset:{idx}"), lbl))
            .collect();
        let kind = vehicle_kind(&base);
        let rear_door = t(&base["rear_door"]);
        let body = format!(
            "<p>元表にないレンタカーや応援車両を、この案件だけに追加できます。会社の元表へ登録するかも選べます。</p>\
             <div class='preset-bar'><small>代表的な型から参考値を入れる：</small><div class='tools'>{preset_btns}</div></div>\
             <div class='edition-draft-note' role='alert'><strong>⚠ 実車寸法は年式・架装・座席・内張りで変わります。必ず実測して修正してください。</strong></div>\
             <div class='form' style='margin-top:10px'>\
               {}\
               <label>車両名<input name='rentName' maxlength='60' value='{}' placeholder='例：レンタカー ハイエース'></label>\
               <label>当日車番（空欄なら車番未定）<input name='rentPlate' maxlength='40' placeholder='例：練馬 400 わ 12-34'></label>\
               <label>荷室幅 mm<input name='rentW' type='number' value='{}'></label>\
               <label>荷室長（奥行）mm<input name='rentD' type='number' value='{}'></label>\
               <label>荷室高 mm<input name='rentH' type='number' value='{}'></label>\
               <label>後部開口幅 mm<input name='rentDoor' type='number' value='{}'></label>\
               <label>後部開口高 mm<input name='rentHigh' type='number' value='{}'></label>\
               <label>開口左端 mm<input name='rentLeft' type='number' value='{}'></label>\
               {}\
               <label>床面の高さ mm（任意）<input name='rentFloorH' type='number' value='{}'></label>\
               <label>最大積載量 kg<input name='rentMax' type='number' step='0.001' value='{}'></label>\
               <label>役割（任意）<input name='rentRole' maxlength='60' placeholder='例：楽器補助'></label>\
               <label>担当設置場所（任意）<input name='rentZone' maxlength='80' placeholder='例：ステージ'></label>\
               <label>担当者（任意）<input name='rentAssignee' maxlength='60' placeholder='例：田中'></label>\
             </div>\
             <label class='inline-check' style='margin-top:10px'><input type='checkbox' name='rentAddCatalog'> この車両を会社の元表（下書き）にも登録する（未チェックならこの案件だけで使用）</label>",
            label("車種区分", select("rentKind", kind, &VEHICLE_KINDS)),
            e(&base["name"]),
            base["w"],
            base["d"],
            base["h"],
            base["door"],
            base["high"],
            base["left"],
            label("後部ドアの開き方", select("rentRearDoor", rear_door, &REAR_DOORS)),
            n(&base["floor_h"]),
            kg(n(&base["max"])).replace(',', ""),
        );
        modal(
            "レンタカー等の一時車両を追加",
            body,
            b("close", "キャンセル") + &btn("commitRentalDispatch", "この車両を案件に追加", "primary"),
        );
        Ok(())
    }

    pub fn commit_rental_dispatch(&mut self) -> R {
        self.require_editor()?;
        let name = input("rentName");
        need(!name.trim().is_empty(), "車両名を入力してください")?;
        let kind = input("rentKind");
        let plate = input("rentPlate");
        let w = int("rentW")?;
        let d = int("rentD")?;
        let h = int("rentH")?;
        let door = int("rentDoor")?;
        let high = int("rentHigh")?;
        let left = int("rentLeft")?;
        let floor_h = input("rentFloorH").parse::<i64>().unwrap_or(0);
        let max_g = grams(&input("rentMax"))?;
        let rear_door = input("rentRearDoor");
        let role = input("rentRole");
        let zone = input("rentZone");
        let assignee = input("rentAssignee");
        let also_catalog = find("[name=rentAddCatalog]")
            .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
            .is_some_and(|el| el.checked());

        let tid = format!("R{}", new_id().chars().take(7).collect::<String>());
        let mut tr = json!({
            "id": tid,
            "name": name.trim(),
            "type": "RENT",
            "w": w,
            "d": d,
            "h": h,
            "left": left,
            "door": door,
            "high": high,
            "max": max_g,
            "blocks": [],
            "side": [],
            "notes": "一時追加（レンタカー等）",
            "revision": 1,
            "evidence": "案件一時登録・要実測",
            "verified": ""
        });
        if !kind.is_empty() && kind != "未設定" {
            tr["vehicle_kind"] = json!(kind);
        }
        if !rear_door.is_empty() {
            tr["rear_door"] = json!(rear_door);
        }
        if floor_h > 0 {
            tr["floor_h"] = json!(floor_h);
        }
        let mut s = self.s.clone();
        let idx = add_rental_dispatch(&mut s, tr.clone(), &plate, &role, &assignee, &zone)?;
        let next = valid(s)?;
        if also_catalog {
            self.append_truck_to_catalog(tr, &plate)?;
        }
        let keep_page = self.page;
        close();
        if keep_page == 10 {
            self.update_fleet(next)?;
        } else {
            self.show_dispatch(next, keep_page, true);
            self.render();
        }
        toast(&format!(
            "{}号車として「{}」を案件に追加しました{}",
            idx + 1,
            name.trim(),
            if also_catalog {
                "（元表の下書きにも追加しました。「① 元表管理」で確定保存してください）"
            } else {
                "（この案件のみ・元表には未登録）"
            }
        ));
        Ok(())
    }

    fn append_truck_to_catalog(&mut self, mut tr: V, plate: &str) -> R {
        need(
            arr(&self.inventory["trucks"]).len() < MAX_TRUCK_TYPES,
            "元表の車両は最大300種類までです",
        )?;
        if self.catalog_locked() {
            self.revising_catalog = true;
            self.inventory = self.confirmed_catalog.clone().unwrap();
        }
        tr.as_object_mut().unwrap().remove("temp_vehicle");
        tr["plate"] = json!(plate.trim());
        tr["plates"] = if plate.trim().is_empty() {
            json!([])
        } else {
            json!([plate.trim()])
        };
        tr["fleet_count"] = json!(1);
        if arr(&self.inventory["trucks"])
            .iter()
            .all(|x| x["id"] != tr["id"])
        {
            self.inventory["trucks"].as_array_mut().unwrap().push(tr);
            self.inventory_edited = true;
        }
        Ok(())
    }

    pub fn promote_rental_to_catalog(&mut self, dispatch_idx: usize) -> R {
        self.require_editor()?;
        let d = self.s["dispatches"]
            .get(dispatch_idx)
            .ok_or("号車が見つかりません")?;
        let tr = truck_by_id(&self.s, t(&d["vehicle"])).clone();
        need(!tr.is_null(), "車両が見つかりません")?;
        let plate = dispatch_plate(&self.s, d).to_owned();
        self.append_truck_to_catalog(tr.clone(), &plate)?;
        self.render();
        toast(&format!(
            "「{}」を元表の下書きに追加しました。「① 元表管理」から確定保存できます",
            t(&tr["name"])
        ));
        Ok(())
    }
}
