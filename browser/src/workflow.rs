use super::*;
use std::collections::HashMap;
use web_sys::HtmlInputElement;

const FIELDS: [(&str, &str); 7] = [
    ("name", "フェス名称"),
    ("date", "開催日"),
    ("time", "時刻"),
    ("venue", "会場名"),
    ("address", "会場住所"),
    ("team", "運搬チーム"),
    ("leader", "作業指揮者"),
];

fn blank(key: &str, value: &str) -> bool {
    value.trim().is_empty() || (key == "name" && value.trim() == "新規案件")
}

fn missing(s: &V) -> Vec<&'static str> {
    FIELDS
        .iter()
        .filter(|(k, _)| blank(k, t(&s[*k])))
        .map(|(_, l)| *l)
        .collect()
}

fn selected(s: &V, u: &V) -> i64 {
    if s["festival_needs"].is_object() {
        n(&s["festival_needs"][t(&u["id"])])
    } else {
        used_total(s, u)
    }
}

fn count(d: &V) -> i64 {
    d["q"]
        .as_object()
        .into_iter()
        .flat_map(|o| o.values())
        .map(n)
        .sum()
}

fn truck_status(s: &V, d: &V) -> Option<&'static str> {
    let c = &d["choices"][id(&d["selected"])];
    if count(d) == 0 {
        Some("積荷なし")
    } else if dispatch_plate(s, d).is_empty() {
        Some("車番未登録")
    } else if c.is_null() {
        Some("未計算")
    } else if !planning::full(c) || arr(&c["plan"]["boxes"]).len() != count(d) as usize {
        Some("要調整")
    } else {
        None
    }
}

fn quantity_errors(s: &V) -> Vec<String> {
    let mut assigned = HashMap::new();
    for it in arr(&s["venue_layout"]["items"]) {
        *assigned
            .entry((t(&it["dispatch_id"]), t(&it["unit_id"])))
            .or_insert(0i64) += n(&it["qty"]);
    }
    let mut errors = vec![];
    for u in arr(&s["units"]) {
        let key = t(&u["id"]);
        let want = selected(s, u);
        let actual = used_total(s, u);
        if actual != want {
            errors.push(format!(
                "{}（{}）必要 {want} 点・配車 {actual} 点",
                t(&u["name"]),
                key
            ));
        }
        for d in arr(&s["dispatches"]) {
            let map = assigned.get(&(t(&d["id"]), key)).copied().unwrap_or(0);
            let load = n(&d["q"][key]);
            if map != load {
                errors.push(format!(
                    "{}・{}　見取り図 {map} 点・配車 {load} 点",
                    t(&d["label"]),
                    key
                ));
            }
        }
    }
    errors
}

fn total(s: &V) -> i64 {
    arr(&s["units"]).iter().map(|u| selected(s, u)).sum()
}

pub fn next_issue(s: &V) -> Option<(usize, String)> {
    let m = missing(s);
    if !m.is_empty() {
        return Some((10, format!("未入力　{}", m.join("・"))));
    }
    if total(s) == 0 || s["select_trucks"] == true {
        return Some((10, "使用機材と車両を選んでください".into()));
    }
    if arr(&s["venue_layout"]["items"]).is_empty() {
        return Some((9, "配車から見取り図に機材を展開してください".into()));
    }
    if let Some(err) = quantity_errors(s).first() {
        return Some((10, err.clone()));
    }
    if s["venue_pending"] == true {
        return Some((9, "会場設置で順番と担当号車を確認してください".into()));
    }
    for d in arr(&s["dispatches"]) {
        if let Some(status) = truck_status(s, d) {
            return Some((11, format!("{}　{status}", t(&d["label"]))));
        }
    }
    None
}

// The case keeps its own copy of the catalog. Existing assignments (including rentals)
// come first, followed by registered plates not already attached to a dispatch.
fn fleet(s: &V) -> Vec<(String, String, Option<usize>)> {
    let mut rows = switches(s);
    rows.sort_by_key(|(_, _, idx)| idx.unwrap_or(usize::MAX));
    rows
}

// Switches stay in catalog order even as the dispatch order changes.
fn switches(s: &V) -> Vec<(String, String, Option<usize>)> {
    let mut rows = Vec::new();
    let mut slots = HashMap::new();
    for tr in arr(&s["trucks"]) {
        for plate in registered(tr) {
            let key = (txt(&tr["id"]), plate_key(plate));
            if let std::collections::hash_map::Entry::Vacant(slot) = slots.entry(key) {
                slot.insert(rows.len());
                rows.push((txt(&tr["id"]), plate.to_owned(), None));
            }
        }
    }
    if s["select_trucks"] != true {
        for (idx, d) in arr(&s["dispatches"]).iter().enumerate() {
            let vehicle = txt(&d["vehicle"]);
            let plate = dispatch_plate(s, d).to_owned();
            let key = (vehicle.clone(), plate_key(&plate));
            let row = (vehicle, plate, Some(idx));
            if let Some(slot) = slots.remove(&key) {
                rows[slot] = row;
            } else {
                rows.push(row);
            }
        }
    }
    rows
}

fn assign(s: &mut V, selected_cars: &[usize], quantities: &[i64]) -> R {
    let rows = fleet(s);
    let old = arr(&s["dispatches"]);
    need(
        (1..=10).contains(&selected_cars.len()),
        "車番を1〜10台選択してください",
    )?;
    let mut next = Vec::new();
    for &i in selected_cars {
        let (vehicle, plate, index) = rows.get(i).ok_or("登録車両を確認してください")?;
        if let Some(j) = index {
            next.push(old[*j].clone());
        } else {
            let label = (1..=20)
                .map(|k| format!("{k}号車"))
                .find(|name| next.iter().all(|d| d["label"] != *name))
                .ok_or("号車名を確認してください")?;
            next.push(json!({"id":new_id(),"label":label,"vehicle":vehicle,"plate":plate,"entry":"後方","extra":0,"q":{},"edges":[[],[]],"choices":[],"selected":0}));
        }
    }
    let old_active = dispatch_id(s).to_owned();
    let active = next.iter().position(|d| d["id"] == old_active).unwrap_or(0);
    let mut loads = vec![0i64; next.len()];
    let mut needs = json!({});
    let list = arr(&s["units"]);
    need(list.len() == quantities.len(), "機材一覧が変わりました")?;
    // Reserve unchanged assignments before adding any new items.
    let mut rest = quantities.to_vec();
    for (i, u) in list.iter().enumerate() {
        let uid = t(&u["id"]);
        let stock = n(&u["stock"]);
        need(
            (0..=stock).contains(&rest[i]),
            &format!("{} は在庫 {stock} 点以内で選んでください", t(&u["name"])),
        )?;
        if rest[i] > 0 {
            needs[uid] = json!(rest[i]);
        }
        for (j, d) in next.iter_mut().enumerate() {
            let prev = n(&d["q"][uid]);
            let keep = rest[i].min(prev);
            if prev != keep {
                d["q"][uid] = json!(keep);
            }
            rest[i] -= keep;
            loads[j] += keep;
        }
    }
    for (i, q) in rest.into_iter().enumerate() {
        let uid = t(&list[i]["id"]);
        for _ in 0..q {
            let (j, load) = loads
                .iter_mut()
                .enumerate()
                .min_by_key(|(_, l)| **l)
                .unwrap();
            need(*load < 300, "1台300点を超えます。車両を追加してください")?;
            *load += 1;
            next[j]["q"][uid] = json!(n(&next[j]["q"][uid]) + 1);
        }
    }
    for d in &mut next {
        if !old.iter().any(|o| o["id"] == d["id"] && o["q"] == d["q"]) {
            d["choices"] = json!([]);
            d["selected"] = json!(0);
        }
    }
    let removed: Vec<_> = old
        .iter()
        .filter(|o| !next.iter().any(|d| d["id"] == o["id"]))
        .map(|o| txt(&o["id"]))
        .collect();
    s["dispatches"] = json!(next);
    s["festival_needs"] = needs;
    s["select_trucks"] = json!(false);
    load_dispatch(s, active)?;
    let vl = &mut s["venue_layout"];
    if let Some(items) = vl["items"].as_array_mut() {
        items.retain(|it| !removed.iter().any(|did| it["dispatch_id"] == *did));
    }
    if let Some(zones) = vl["zones"].as_array_mut() {
        for z in zones {
            if removed.iter().any(|did| z["dispatch_id"] == *did) {
                z["dispatch_id"] = json!("");
            }
        }
    }
    if arr(&s["venue_layout"]["items"]).is_empty() && total(s) > 0 {
        populate_venue_from_dispatches(s)?;
        setup_order::initialize(s);
    } else {
        reconcile_venue_from_dispatches(s);
    }
    if !removed.is_empty() {
        s["venue_pending"] = json!(true);
    }
    Ok(())
}

fn check_input(name: &str) -> HtmlInputElement {
    el(&format!("[name='{name}']")).unchecked_into()
}
fn toggle(name: &str, label: &str, on: bool, disabled: bool) -> String {
    format!("<label class='pick-toggle'><input type='checkbox' role='switch' name='{name}' aria-label='{}' {} {}><span></span></label>",esc(label),if on {"checked"}else{""},if disabled {"disabled"}else{""})
}

impl App {
    pub fn inventory_dirty(&self) -> bool {
        match &self.confirmed_catalog {
            Some(c) => c != &self.inventory,
            None => self.inventory_edited,
        }
    }
    // Keep the historical snapshot intact. A newer edition may reduce the available stock.
    fn pick_stock(&self, unit: &V) -> i64 {
        let saved = n(&unit["stock"]);
        let Some(edition) = self.s["catalog_edition"].as_u64() else {
            return saved;
        };
        if edition >= u64::from(self.catalog_revision) {
            return saved;
        }
        self.confirmed_catalog
            .as_ref()
            .and_then(|c| arr(&c["units"]).iter().find(|u| u["id"] == unit["id"]))
            .map_or(0, |u| saved.min(n(&u["stock"])))
    }
    pub fn preparation_issue(&self) -> Option<(usize, String)> {
        for unit in arr(&self.s["units"]) {
            let available = self.pick_stock(unit);
            let required = selected(&self.s, unit).max(used_total(&self.s, unit));
            if required > available {
                return Some((10,format!("{} は選出・配車 {required} 点に対して現在の在庫が {available} 点です。必要数を減らしてください。",t(&unit["name"]))));
            }
        }
        next_issue(&self.s)
    }
    fn fleet_rows(&self) -> String {
        let s = &self.s;
        let mut cars = String::new();
        let dispatches_arr = arr(&s["dispatches"]);
        for (i, (vehicle, plate, idx)) in switches(s).iter().enumerate() {
            let tr = truck_by_id(s, vehicle);
            let kind = vehicle_kind(tr);
            let kind_badge = if kind == "未設定" {
                String::new()
            } else {
                format!(" <span class='pill'>{kind}</span>")
            };
            let d_info = idx.and_then(|di| dispatches_arr.get(di));
            let is_pending = plate.is_empty();
            let plate_label = if is_pending {
                "車番未定"
            } else {
                plate.as_str()
            };
            let car_num = d_info
                .map(|d| {
                    let lbl = e(&d["label"]);
                    let role = t(&d["role"]);
                    if role.is_empty() {
                        format!("<span class='pass'>{lbl}</span> ")
                    } else {
                        format!("<span class='pass'>{lbl}（{}）</span> ", esc(role))
                    }
                })
                .unwrap_or_default();
            let temp_tag = if tr["temp_vehicle"] == true || d_info.is_some_and(|d| d["temp_vehicle"] == true) {
                " <span class='notice'>レンタカー／一時追加</span>"
            } else {
                ""
            };
            let search_key = format!(
                "{} {} {} {} {}",
                t(&tr["name"]),
                kind,
                plate_label,
                t(&tr["id"]),
                d_info.map(|d| t(&d["role"])).unwrap_or("")
            )
            .to_lowercase();
            cars += &format!(
                "<div class='pick-car' data-car-search='{}' data-car-kind='{}'>{}<div><div>{car_num}<b>{}</b>{kind_badge}{temp_tag}</div><small>型：{}　{} × {} × {} mm　最大 {} kg</small></div></div>",
                esc(&search_key),
                esc(kind),
                toggle(
                    &format!("car{i}"),
                    &format!("{}（{}）", plate_label, t(&tr["name"])),
                    idx.is_some() && s["select_trucks"] != true,
                    false
                ),
                esc(plate_label),
                e(&tr["name"]),
                tr["w"],
                tr["d"],
                tr["h"],
                kg(n(&tr["max"]))
            );
        }
        let mut order_rows = String::new();
        if s["select_trucks"] != true && !dispatches_arr.is_empty() {
            for (di, d) in dispatches_arr.iter().enumerate() {
                let tr = truck_by_id(s, t(&d["vehicle"]));
                let p_disp = dispatch_plate_display(s, d);
                let role = t(&d["role"]);
                let role_part = if role.is_empty() {
                    String::new()
                } else {
                    format!("｜役割：{}", esc(role))
                };
                let up = if di > 0 {
                    b(&format!("dispatchUp:{di}"), "↑ 上げる")
                } else {
                    "<button type='button' disabled>↑</button>".into()
                };
                let down = if di + 1 < dispatches_arr.len() {
                    b(&format!("dispatchDown:{di}"), "↓ 下げる")
                } else {
                    "<button type='button' disabled>↓</button>".into()
                };
                let promote = if tr["temp_vehicle"] == true
                    && arr(&self.inventory["trucks"])
                        .iter()
                        .all(|t0| t0["id"] != tr["id"])
                {
                    b(&format!("promoteRental:{di}"), "元表へ登録")
                } else {
                    String::new()
                };
                order_rows += &format!(
                    "<div class='item dispatch-order-row'>\
                      <span><b>{}</b>　車番：<b>{}</b>　型：{}{role_part}</span>\
                      <span class='tools'>{up}{down}{}{promote}</span>\
                    </div>",
                    e(&d["label"]),
                    esc(p_disp),
                    esc(&truck_display_name(tr)),
                    b(&format!("truckSetup:{di}"), "車番・役割を編集")
                );
            }
        }
        let order_block = if order_rows.is_empty() {
            String::new()
        } else {
            format!(
                "<div class='dispatch-order-box'>\
                  <b>号車の順番と詳細（車番を変えずに号車順だけ入れ替えできます）</b>\
                  <small>※ 車番未定の確定・車番変更・号車順変更は、発行済み案件では改訂版としてスタッフへ届きます。</small>\
                  {order_rows}\
                </div>"
            )
        };
        format!("<div class='pick-cars'>{cars}</div>{order_block}")
    }

    // Replace only the fleet. The rest of this form can contain unfinished input.
    pub fn update_fleet(&mut self, next: V) -> R {
        self.show_dispatch(next, 10, true);
        self.modified = true;
        html("#fleetRows", &self.fleet_rows());
        self.selection_input(&el("[name=fleetFilter]"), "fleetFilter")?;
        self.pick_preview();
        Ok(())
    }
    fn toggle_car(&mut self, i: usize, on: bool) -> R {
        let mut s = self.s.clone();
        let rows = switches(&s);
        let (vehicle, plate, index) = rows.get(i).ok_or("車両を確認してください")?;
        if on {
            if index.is_some() {
                return Ok(());
            }
            let active = id(&s["active_dispatch"]);
            let first = s["select_trucks"] == true;
            let idx = add_pending_dispatch(&mut s, vehicle, "", "", "")?;
            s["dispatches"][idx]["plate"] = json!(plate);
            s["dispatches"][idx]["plate_pending"] = json!(false);
            load_dispatch(&mut s, if first { idx } else { active })?;
            return self.update_fleet(valid(s)?);
        }
        let Some(idx) = *index else { return Ok(()) };
        let d = &s["dispatches"][idx];
        let confirm = count(d) > 0
            || n(&d["extra"]) > 0
            || !arr(&d["choices"]).is_empty()
            || ["role", "assignee", "zone_note"]
                .iter()
                .any(|k| !t(&d[*k]).is_empty());
        if arr(&s["dispatches"]).len() == 1 {
            // Keep the same empty draft representation used for a new festival.
            s["select_trucks"] = json!(true);
            s["dispatches"][0] = json!({"id":new_id(),"vehicle":vehicle,"plate":"","label":"1号車","entry":"後方","extra":0,"q":{},"edges":[[],[]],"choices":[],"selected":0});
            load_dispatch(&mut s, 0)?;
            s["venue_layout"]["items"] = json!([]);
            if let Some(zones) = s["venue_layout"]["zones"].as_array_mut() {
                for z in zones {
                    z["dispatch_id"] = json!("");
                }
            }
            s["venue_pending"] = json!(true);
        } else {
            remove_dispatch(&mut s, idx)?;
        }
        let next = valid(s)?;
        if confirm {
            self.ask_in_app(
                "削除する号車の確認",
                &removal_message(&self.s, idx),
                "号車を外す",
                move |app| app.update_fleet(next),
            )
        } else {
            self.update_fleet(next)
        }
    }

    pub fn selection(&self) -> String {
        let s = &self.s;
        let mut form = String::new();
        for (k, title) in FIELDS {
            let value = if k == "name" && s[k] == "新規案件" {
                ""
            } else {
                t(&s[k])
            };
            form += &label(
                title,
                field(
                    k,
                    value,
                    if k == "date"
                        && (value.is_empty()
                            || (value.len() == 10
                                && value.as_bytes()[4] == b'-'
                                && value.as_bytes()[7] == b'-'))
                    {
                        "date"
                    } else {
                        "text"
                    },
                ),
            );
        }
        let mut rows = String::new();
        for (i, u) in arr(&s["units"]).iter().enumerate() {
            let q = selected(s, u);
            let stock = self.pick_stock(u);
            let name = t(&u["name"]);
            let diff = used_total(s, u);
            let notice = if diff != q {
                format!("<small class='bad'>配車中 {diff} 点</small>")
            } else {
                String::new()
            };
            rows+=&format!("<tr data-unit='{i}'><td>{}</td><td><b>{}</b><small>{}　{} × {} × {} mm</small></td><td>{stock} 点</td><td><input name='qty{i}' aria-label='{}の必要数' type='number' min='1' max='{stock}' value='{q}' {}>{notice}</td><td id='left{i}'>残 {} 点</td></tr>",
                toggle(&format!("unit{i}"),name,q>0,stock==0 && q==0),esc(name),e(&u["id"]),u["w"],u["d"],u["h"],esc(name),if q==0 {"disabled"}else{""},stock-q);
        }
        let kind_filter_opts = std::iter::once(("".to_owned(), "すべての車種区分".to_owned()))
            .chain(
                VEHICLE_KINDS
                    .iter()
                    .map(|k| ((*k).to_owned(), (*k).to_owned())),
            );
        let fleet_rows = self.fleet_rows();
        let updates = if self
            .confirmed_catalog
            .as_ref()
            .is_some_and(|c| s["catalog_edition"] != self.catalog_revision || catalog(s) != *c)
        {
            "<span class='notice'>元表と差があります。旧版の案件は、在庫が減った機材の選出数を最新の在庫までに制限します。</span>"
        } else {
            ""
        };
        let web_key_note = if !is_master_app() {
            "<div class='prep-key-note'><strong>発行前の準備（Web版 PC・iPad）：</strong>この端末から初めてスタッフへ指示を送る（発行する）には、管理者から受け取った「発行キーファイル」または発行キーの貼り付けが必要です。事前にこの端末へ用意しておいてください（LINE 等では送らないでください）。</div>"
        } else {
            ""
        };
        format!("<section class='pad'><div class='bar'><h2>フェスの基本情報 <small class='pick-required'>全項目必須</small></h2><div class='tools'>{}{}</div></div><div class='form pick-info'>{form}</div></section>
        <section class='pick-stock'><details class='pick-list'><summary>在庫から機材を選ぶ <span id='pickCount'></span></summary><div class='bar pad'><p>使う機材をオンにして、在庫内で必要数を指定します。</p><input name='pickFilter' type='search' placeholder='機材名・ID で絞り込み' aria-label='機材を絞り込む'></div>
        {}</details><div class='pick-chosen' id='chosenGear'></div></section>
        <section class='pick-stock'><details class='pick-fleet'><summary>車両（トラック・バン）を選ぶ <span id='pickTruckCount'></span></summary><div class='pad'><div class='bar'><p>実車の車番を選びます（1案件 <strong>最大 10 台</strong>まで・同じ型を複数台選択可）。追加の機材は点数の少ない号車から仮配分します。</p><div class='tools'>{}{}</div></div><div class='tools' style='margin:8px 0'><input name='fleetFilter' type='search' placeholder='車両名・車種区分・車番で検索' aria-label='車両を絞り込む'>{}</div><div id='fleetLimitNote'></div><div id='fleetRows'>{fleet_rows}</div></div></details><div class='pick-chosen' id='chosenCars'></div></section>
        <div class='bar pick-source'><span>{}　{updates}</span>{}</div>
        <div class='pick-action'><div aria-live='polite'><strong id='pickTotal'></strong><div id='pickHint'></div></div>{}</div>{web_key_note}",
        b("festival","新しいフェス"),b("duplicate","複製"),table("使用|機材名・登録寸法|保有在庫|必要数|在庫残",rows),
        b("openPendingModal","＋ 車番未定の号車を追加"),b("openRentalModal","＋ レンタカー等の一時車両を追加"),
        options("fleetKindFilter","",kind_filter_opts),
        if let Some(v)=s["catalog_edition"].as_u64(){format!("案件で使用中の元表　第{v}版")}else{"案件に保存された元表".into()},
        if self.confirmed_catalog.is_some() && !updates.is_empty(){b("catalogImport","確定済みの元表を取り込む")}else{String::new()},btn("stageSelection","選出を確定して会場設置へ →","primary"))
    }
    // Use the live form for both the prompt and its destination, even before a draft is saved.
    fn pick_gap() -> Option<(String, String)> {
        if let Some(q) = find(".pick-list input[aria-invalid=true]") {
            return Some((
                format!("[name={}]", prop(&q, "name")),
                "必要数を在庫内に修正".into(),
            ));
        }
        let missing: Vec<_> = FIELDS.iter().filter(|(k, _)| blank(k, &input(k))).collect();
        if let Some((k, title)) = missing.first() {
            return Some((
                format!("[name={k}]"),
                format!("{title}を入力（残り{}項目）", missing.len()),
            ));
        }
        if find(".pick-list input:checked").is_none() {
            return Some((
                ".pick-list input[type=checkbox]:enabled".into(),
                "使用する機材を選択".into(),
            ));
        }
        let cars = doc()
            .query_selector_all(".pick-car input:checked")
            .unwrap()
            .length();
        if !(1..=10).contains(&cars) {
            return Some((
                ".pick-car input".into(),
                "車両（トラック・バン等）を1〜10台選択".into(),
            ));
        }
        None
    }
    pub fn guide_selection(&mut self) -> R {
        if let Some((selector, _)) = Self::pick_gap() {
            if selector.contains("qty") || selector.starts_with(".pick-list") {
                let _ = el(".pick-list").set_attribute("open", "");
                let filter = el("[name=pickFilter]");
                set_value("[name=pickFilter]", "");
                self.selection_input(&filter, "pickFilter")?;
            }
            if selector.starts_with(".pick-car") {
                let _ = el(".pick-fleet").set_attribute("open", "");
            }
            if let Some(field) = find(&selector) {
                let _ = field.unchecked_ref::<web_sys::HtmlElement>().focus();
                field.scroll_into_view();
                if selector.contains("qty") {
                    return self.apply_selection(true);
                }
                return Ok(());
            }
            return Err(
                "手順1で機材の在庫と車番を登録し、確定済みの元表を取り込んでください".into(),
            );
        }
        self.apply_selection(true)
    }
    pub fn pick_preview(&self) {
        let mut all = 0;
        let mut kinds = 0;
        let mut invalid = 0;
        let mut chosen = Vec::new();
        for (i, u) in arr(&self.s["units"]).iter().enumerate() {
            let q = check_input(&format!("qty{i}"));
            let on = check_input(&format!("unit{i}")).checked();
            let qty = q.value().parse::<i64>().unwrap_or(0);
            let stock = self.pick_stock(u);
            if on {
                chosen.push(format!(
                    "{} × {}",
                    t(&u["name"]),
                    if (1..=stock).contains(&qty) {
                        qty.to_string()
                    } else {
                        "要修正".into()
                    }
                ));
            }
            let status = if !on {
                format!("残 {stock} 点")
            } else if !(1..=stock).contains(&qty) {
                invalid += 1;
                if stock == 0 {
                    "在庫なし・選出を解除".into()
                } else {
                    format!("1〜{stock} 点で指定")
                }
            } else {
                all += qty;
                kinds += 1;
                format!("残 {} 点", stock - qty)
            };
            text(&format!("#left{i}"), &status);
            let _ = q.set_attribute(
                "aria-invalid",
                if on && !(1..=stock).contains(&qty) {
                    "true"
                } else {
                    "false"
                },
            );
        }
        let vehicles = selected_dispatches(&self.s);
        let cars = vehicles.len() as u32;
        // Enforce 10-vehicle limit cleanly at input time so users cannot exceed it.
        let all_cars = doc().query_selector_all(".pick-car input[type=checkbox]").unwrap();
        for i in 0..all_cars.length() {
            if let Some(node) = all_cars.get(i).and_then(|n| n.dyn_into::<HtmlInputElement>().ok()) {
                node.set_disabled(cars >= MAX_DISPATCHES as u32 && !node.checked());
            }
        }
        html(
            "#fleetLimitNote",
            if cars >= MAX_DISPATCHES as u32 {
                "<p class='edition-draft-note' role='status'><strong>上限（10台）に達しました。</strong>別の車両を選ぶには、選択中の車両を1台オフにしてください。</p>"
            } else if cars >= 7 {
                "<p class='hint-box'>7〜10台の運用です。スタッフ画面での取り違えを防ぐため、号車ごとの役割と担当者の記入をおすすめします。</p>"
            } else {
                ""
            },
        );
        let plates: Vec<_> = vehicles
            .iter()
            .map(|d| format!("{}　{}", t(&d["label"]), dispatch_plate_display(&self.s, d)))
            .collect();
        text("#pickCount", &format!("{kinds} 種類・{all} 点"));
        text("#pickTruckCount", &format!("{cars} / 10 台"));
        text(
            "#chosenGear",
            &if chosen.is_empty() {
                "未選択".into()
            } else {
                chosen.join("　／　")
            },
        );
        text(
            "#chosenCars",
            &if plates.is_empty() {
                "未選択".into()
            } else {
                plates.join("　／　")
            },
        );
        let warn = if invalid > 0 {
            format!("　数量エラー {invalid} 件")
        } else {
            String::new()
        };
        let gap = Self::pick_gap();
        text(
            "#pickHint",
            if gap.is_some() {
                "基本情報 → 機材と必要数 → トラック"
            } else {
                "選出内容を確認し、会場での設置順を決めます"
            },
        );
        text(
            "[data-do=stageSelection]",
            &gap.map(|(_, hint)| format!("次は{hint} →"))
                .unwrap_or_else(|| "選出を確定して会場設置へ →".into()),
        );
        text(
            "#pickTotal",
            &format!("選出中　{kinds} 種類・{all} 点　／　{cars} 台{warn}"),
        );
    }
    pub fn selection_input(&mut self, target: &Element, name: &str) -> R {
        if let Some(i) = name
            .strip_prefix("car")
            .and_then(|v| v.parse::<usize>().ok())
        {
            let checkbox = target.unchecked_ref::<HtmlInputElement>();
            let on = checkbox.checked();
            checkbox.set_checked(!on);
            return self.toggle_car(i, on);
        }
        if name == "fleetFilter" || name == "fleetKindFilter" {
            let q = input("fleetFilter").to_lowercase();
            let kf = input("fleetKindFilter");
            let nodes = doc().query_selector_all(".pick-car").unwrap();
            for i in 0..nodes.length() {
                if let Some(row) = nodes.get(i).and_then(|n| n.dyn_into::<Element>().ok()) {
                    let hay = row.get_attribute("data-car-search").unwrap_or_default();
                    let kind = row.get_attribute("data-car-kind").unwrap_or_default();
                    let ok = (q.is_empty() || hay.contains(&q)) && (kf.is_empty() || kind == kf);
                    if ok {
                        let _ = row.remove_attribute("hidden");
                    } else {
                        let _ = row.set_attribute("hidden", "");
                    }
                }
            }
            return Ok(());
        }
        if name == "pickFilter" {
            let q = input("pickFilter").to_lowercase();
            for (i, u) in arr(&self.s["units"]).iter().enumerate() {
                let row = el(&format!("[data-unit='{i}']"));
                if format!("{} {}", t(&u["name"]), t(&u["id"]))
                    .to_lowercase()
                    .contains(&q)
                {
                    let _ = row.remove_attribute("hidden");
                } else {
                    let _ = row.set_attribute("hidden", "");
                }
            }
            return Ok(());
        }
        if let Some(u) = name
            .strip_prefix("qty")
            .and_then(|s| s.parse::<usize>().ok())
            .and_then(|i| arr(&self.s["units"]).get(i))
        {
            let q = target.unchecked_ref::<HtmlInputElement>();
            let stock = self.pick_stock(u);
            if !q.value().is_empty()
                && !q
                    .value()
                    .parse::<i64>()
                    .is_ok_and(|v| (1..=stock).contains(&v))
            {
                q.set_value("");
                toast(&format!(
                    "{} は在庫内の1〜{stock} 点で指定してください",
                    t(&u["name"])
                ));
            }
        }
        if let Some(i) = name
            .strip_prefix("unit")
            .and_then(|s| s.parse::<usize>().ok())
        {
            let on = target.unchecked_ref::<HtmlInputElement>().checked();
            let field = check_input(&format!("qty{i}"));
            field.set_disabled(!on);
            if !on {
                if field.max() == "0" {
                    target
                        .unchecked_ref::<HtmlInputElement>()
                        .set_disabled(true);
                }
                field.set_value("0");
            } else if field.value() == "0" {
                field.set_value("1");
            }
        }
        self.modified = true;
        self.pick_preview();
        Ok(())
    }
    fn apply_selection(&mut self, advance: bool) -> R {
        self.apply_selection_then(advance, |_| Ok(()))
    }
    pub fn apply_selection_then(
        &mut self,
        advance: bool,
        after: impl FnOnce(&mut App) -> R + 'static,
    ) -> R {
        let next = self.selection_snapshot(advance)?;
        let moved = self.s["venue_layout"]["items"] != next["venue_layout"]["items"]
            && !arr(&self.s["venue_layout"]["items"]).is_empty();
        let apply = move |app: &mut App| {
            let changed = next != app.s;
            app.replace(next, if advance { 9 } else { 10 }, app.dirty || changed);
            app.render();
            if advance {
                win().scroll_to_with_x_and_y(0., 0.);
            }
            after(app)
        };
        if moved {
            self.ask("選出した必要数と車両に合わせて配車と見取り図を更新します。減らした分のマーカーは外れます。続けますか？","更新する",apply)
        } else {
            apply(self)
        }
    }
    pub fn selection_snapshot(&self, advance: bool) -> R<V> {
        self.require_editor()?;
        need(self.page == 10, "選出画面を開いてください")?;
        let mut s = self.s.clone();
        for (k, _) in FIELDS {
            s[k] = json!(input(k));
        }
        if t(&s["name"]).is_empty() {
            s["name"] = json!("新規案件");
        }
        let mut qty = vec![];
        for (i, u) in arr(&s["units"]).iter().enumerate() {
            let on = check_input(&format!("unit{i}")).checked();
            let q = if on {
                int(&format!("qty{i}")).unwrap_or(0)
            } else {
                0
            };
            need(
                !on || self.pick_stock(u) > 0,
                &format!(
                    "{} は在庫がありません。選出を解除してください",
                    t(&u["name"])
                ),
            )?;
            need(
                !on || (1..=self.pick_stock(u)).contains(&q),
                &format!(
                    "{} は1〜{} 点で指定してください",
                    t(&u["name"]),
                    self.pick_stock(u)
                ),
            )?;
            qty.push(q);
        }
        let cars: Vec<_> = (0..selected_dispatches(&s).len()).collect();
        if advance {
            let fields = missing(&s);
            need(
                fields.is_empty(),
                &format!("入力してください　{}", fields.join("・")),
            )?;
            need(qty.iter().sum::<i64>() > 0, "使用する機材を選んでください")?;
        }
        if cars.is_empty() && !advance && s["select_trucks"] == true {
            s["festival_needs"] = json!({});
            for (u, q) in arr(&self.s["units"]).iter().zip(qty) {
                if q > 0 {
                    s["festival_needs"][t(&u["id"])] = json!(q);
                }
            }
        } else {
            assign(&mut s, &cars, &qty)?;
        }
        valid(s)
    }
    pub fn confirm_map(&mut self) -> R {
        self.require_editor()?;
        need(
            self.page == 9
                && total(&self.s) > 0
                && !arr(&self.s["venue_layout"]["items"]).is_empty(),
            "先に機材を選び、見取り図に展開してください",
        )?;
        let diffs = quantity_errors(&self.s);
        need(
            diffs.is_empty(),
            diffs.first().map(String::as_str).unwrap_or(""),
        )?;
        let mut s = self.s.clone();
        sync_venue_to_dispatches(&mut s)?;
        s["venue_pending"] = json!(false);
        let next = valid(s)?;
        let dirty = self.dirty || self.s != next;
        self.replace(next, 11, dirty);
        self.render();
        win().scroll_to_with_x_and_y(0., 0.);
        Ok(())
    }

    pub fn initial_demo(&self) -> bool {
        self.s["case_id"] == self.demo_id
            && !self.dirty
            && self.s["version"] == 1
            && self.relay.token.is_empty()
    }

    pub fn master_nav(&self, brand: &str) -> String {
        let home = format!("<button class='flow-brand' data-do='page:8' title='案件の表紙を開く'><svg aria-hidden='true' width='18' height='18' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linejoin='round'><path d='M3 10L12 3L21 10V21H15V14H9V21H3Z'/></svg>{brand}<span>表紙へ</span></button>");
        if matches!(self.page, 2 | 3) {
            let tabs = [(2, "機材・保有総数"), (3, "車両（トラック・バン）・車番")]
                .into_iter()
                .map(|(page, title)| {
                    let state = if self.page == page {
                        "aria-current='page'"
                    } else {
                        ""
                    };
                    format!("<button data-do='page:{page}' {state}>{title}</button>")
                })
                .collect::<String>();
            return format!("{home}<strong>① 元表管理</strong><nav class='catalog-nav' aria-label='元表の切り替え'>{tabs}</nav><a class='help-link' href='manual.html#catalog-guide' target='_blank' rel='noopener'>元表の使い方 ↗</a>");
        }
        let current = match self.page {
            10 => 2,
            9 => 3,
            0 | 1 | 4 | 11 => 4,
            5..=7 => 5,
            _ => 0,
        };
        let mut nav = format!("{home}<nav class='flow-nav' aria-label='作成手順'>");
        for (step, (p, title)) in [
            (
                2,
                if self.inventory_dirty() {
                    "元表管理・未保存"
                } else {
                    "元表管理"
                },
            ),
            (10, "フェス・機材選出"),
            (9, "会場設置"),
            (11, "積載検証"),
            (5, "保存・子機URL"),
        ]
        .iter()
        .enumerate()
        {
            let k = step + 1;
            nav += &format!(
                "<button data-do='page:{p}' {}><span>{k}</span>{title}</button>",
                if k == current {
                    "class='on' aria-current='step'"
                } else {
                    ""
                }
            );
        }
        nav+"</nav><a class='help-link' href='guide.html' target='_blank' rel='noopener'>ガイド ↗</a>"
    }
    pub fn shortcuts(&self) -> String {
        if matches!(self.page, 2 | 3) {
            return "<div class='catalog-back'><button data-do='backToGuide'>↑ 元表の先頭へ</button></div>".into();
        }
        let mut s = String::from("<div class='workflow-links'>");
        if self.page == 9 {
            s += &b("backToGuide", "↑ 次の操作を確認");
        }
        for i in [8, 3, 1, 0, 4, 6, 7] {
            if i == 7 && !self.master_checks_enabled() {
                continue;
            }
            let title = match i {
                8 => "表紙",
                3 => "車両元表",
                0 => "3D 積載計画",
                _ => TABS[i],
            };
            s += &btn(
                &format!("page:{i}"),
                title,
                if i == self.page { "current" } else { "" },
            );
        }
        s + "</div>"
    }
    fn issue_panel(&self) -> String {
        if let Some((page, issue)) = self.preparation_issue() {
            let label = match page {
                10 => "2　機材選出へ",
                9 => "3　会場設置へ",
                _ => "4　積載検証へ",
            };
            format!("<section class='flow-warning bar'><div><b>子機への反映前に確認が必要です</b><div>{}</div></div>{}</section>",esc(&issue),b(&format!("page:{page}"),label))
        } else {
            String::new()
        }
    }
    fn load_next(&self) -> String {
        if self.worker.is_some() {
            return "<strong role='status'>積載を計算中…</strong>".into();
        }
        let Some((page, issue)) = self.preparation_issue() else {
            return btn("page:5", "次は保存・子機URLへ →", "primary");
        };
        if page != 11 {
            let label = if page == 10 {
                "機材選出に戻る"
            } else {
                "会場設置を確認"
            };
            return format!(
                "<span class='notice'>{}</span>{}",
                esc(&issue),
                btn(&format!("page:{page}"), label, "primary")
            );
        }
        for (i, d) in arr(&self.s["dispatches"]).iter().enumerate() {
            if let Some(status) = truck_status(&self.s, d) {
                let label = e(&d["label"]);
                return if status == "未計算" {
                    btn(
                        &format!("venueAutoPlan:{i}"),
                        &format!("次は{label}を自動計算 →"),
                        "primary",
                    )
                } else {
                    format!(
                        "<span class='notice'>{status}</span>{}",
                        btn(
                            &format!("truckSetup:{i}"),
                            &format!("{label}の配車・条件を修正 →"),
                            "primary"
                        )
                    )
                };
            }
        }
        String::new()
    }

    pub fn workflow_panel(&self) -> String {
        if matches!(self.page, 2 | 3) {
            return self.catalog_intro();
        }
        let s = &self.s;
        let dispatches = selected_dispatches(s);
        let verified = dispatches
            .iter()
            .filter(|d| truck_status(s, d).is_none())
            .count();
        let cars = dispatches.len();
        let selected_total = total(s);
        let needed = if s["festival_needs"].is_object() {
            "必要数"
        } else {
            "配車合計"
        };
        let saved = if self.relay.token.is_empty() {
            if self.dirty {
                "下書き・未保存".into()
            } else {
                "URL 未発行".into()
            }
        } else if self.relay_needs_update() {
            "子機へ未反映".into()
        } else {
            format!("第{}版を配信中", self.relay.edition)
        };
        match self.page {
            8=>{
                let mut rows=String::new();
                let (first,hint,label) = if self.initial_demo() {
                    if self.confirmed_catalog.is_none() || self.inventory_dirty() {
                        (2,"下の表紙は架空のデモです。まず機材の在庫と車両の車番を登録します。","① 元表で保有数を登録する →")
                    } else {
                        (10,"元表は確定済みです。新しいフェスで使用する機材とトラックを選びます。","② 新しいフェスを作る →")
                    }
                } else {
                    match self.preparation_issue() {
                        Some((10,_)) => (10,"基本情報と機材の必要数、トラックを確認します。","② 選出を続ける →"),
                        Some((9,_)) => (9,"機材の順番と担当号車を確認します。","③ 会場設置を確認する →"),
                        Some(_) => (11,"号車ごとに積荷と計算結果を確認します。","④ 積載を検証する →"),
                        None => (5,"全号車の積載検証が済みました。保存と子機への反映状況を確認します。","⑤ 保存・子機URLへ →")
                    }
                };
                let detail=if s["venue_pending"]==true {"要確認"}else if arr(&s["venue_layout"]["items"]).is_empty() {"未配置"}else{"配置あり"};
                for (i,(p,name,state)) in [
                    (2,"保有総数・車両の元表",format!("機材 {} 種類・車両 {} 種類",arr(&self.inventory["units"]).len(),arr(&self.inventory["trucks"]).len())),
                    (10,"フェス・機材選出",format!("{needed} {selected_total} 点")),
                    (9,"会場設置",if s["venue_layout"]["order_only"]==true {if s["venue_pending"]==true {"順番の確認待ち".into()}else{"順番を確定済み".into()}}else{format!("{} ゾーン・{detail}",arr(&s["venue_layout"]["zones"]).len())}),
                    (11,"積載検証",format!("{verified} / {cars} 台 検証済み")),
                    (5,"保存・子機URL",saved)
                ].iter().enumerate(){
                    let state = if self.initial_demo() { match *p {
                        10 => "基本情報と必要数を入力",
                        9 => "デモの配置を見る",
                        11 => "デモの計算結果を見る",
                        5 => "保存履歴・配布の確認",
                        _ => state,
                    }} else {state};
                    rows+=&format!("<button data-do='page:{p}' class='flow-card {}'><span>0{}　→</span><b>{name}</b><small>{state}</small></button>",if *p==first{"next"}else{""},i+1);
                }
                format!("<section class='pad flow-home'><div class='bar'><div><h2>フェスの準備</h2><p>{hint}</p></div><div class='tools'>{}{}</div></div><div class='flow-cards'>{rows}</div></section>",
                    b("showHistory","履歴から開く"),btn(&format!("page:{first}"),label,"primary"))
            }
            9=>{
                let errors=quantity_errors(s);
                let title = if s["venue_layout"]["mode"]=="return" {"撤収順"}else{"設置順"};
                let status = if selected_total==0 || !errors.is_empty() || s["venue_pending"]==true {"確認待ち"}else{"確定済み"};
                let (msg,action)= if !missing(s).is_empty() || selected_total==0 || s["select_trucks"]==true {
                    ("基本情報・使用機材・トラックの選出を完了してください。".into(),btn("page:10","② 選出に戻る","primary"))
                } else if arr(&s["venue_layout"]["items"]).is_empty() {
                    ("見取り図に機材がありません。配車した機材を配置してください。".into(),btn("venuePopulate","配車から見取り図に配置 →","primary"))
                } else if !errors.is_empty() {
                    (errors.iter().map(|m|esc(m)).collect::<Vec<_>>().join("<br>"),btn("page:10","必要数を確認する","primary"))
                } else {
                    let what = if self.venue.map_open {"配置と順番"}else{title};
                    let label = if s["venue_pending"]==true { format!("{what}を確定して積載検証へ →") }else{"積載検証へ →".into()};
                    (format!("{needed} {selected_total} 点・{cars} 台　配車と数量が一致しています。"),btn("checkMap",&label,"primary"))
                };
                format!("<section class='pad flow-map'><div class='bar'><div><b>会場での{title}　{status}</b><div>{msg}</div></div>{action}</div><div id='venueEditStatus' role='status'></div></section>")
            }
            0|4=>format!("<div class='load-back'>{} <span>{verified} / {cars} 台 検証済み</span><div class='tools'>{}</div></div>",b("page:11","← 全号車の積載検証"),self.load_next()),
            1=>format!("<div class='load-back'>{} <span>変更後は「反映して再計算」で積載を検証します。</span></div>",b("page:11","← 全号車の積載検証")),
            5=>self.issue_panel(),
            _=>String::new()
        }
    }
    pub fn load_hub(&self) -> String {
        let s = &self.s;
        let mut rows = String::new();
        for (i, d) in selected_dispatches(s).iter().enumerate() {
            let vehicle = truck_by_id(s, t(&d["vehicle"]));
            let status = truck_status(s, d);
            let state = status.unwrap_or("検証済み");
            let plan = if count(d) > 0 {
                btn(
                    &format!("venueAutoPlan:{i}"),
                    if status.is_none() {
                        "再計算"
                    } else {
                        "自動計算"
                    },
                    "",
                )
            } else {
                String::new()
            };
            rows+=&format!("<section class='pad flow-load'><div><h2>{}</h2><b>{}</b><small>{}　{} × {} × {} mm　{}搬入出</small><small>{}</small></div><div><strong>{} 点</strong> <span class='{}'>{state}</span></div><div class='tools'>{}{plan}{}</div></section>",
                e(&d["label"]),esc(dispatch_plate(s,d)),esc(&truck_display_name(vehicle)),vehicle["w"],vehicle["d"],vehicle["h"],esc(&entry_label(vehicle,t(&d["entry"]))),esc(&vehicle_notes(vehicle).join(" ／ ")),count(d),if status.is_some(){"notice"}else{"pass"},b(&format!("truckSetup:{i}"),"配車・条件"),b(&format!("openDispatch:{i}"),"3D で確認"));
        }
        let next = format!("<div class='tools'>{}</div>", self.load_next());
        format!("<section class='pad'><div class='bar'><h2>号車ごとの積載検証</h2>{next}</div><p>仮配分と車番を確認し、未計算の号車を自動計算します。積み切れない場合は「配車・条件」で号車間の数量を調整してください。</p></section>{rows}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggled_cars_keep_existing_ids_and_only_invalidate_changed_loads() {
        let mut s = valid(parse(SAMPLE).unwrap()).unwrap();
        let mut qty: Vec<_> = arr(&s["units"]).iter().map(|u| used_total(&s, u)).collect();
        let before = s.clone();
        assign(&mut s, &[0, 1], &qty).unwrap();
        assert_eq!(s["dispatches"], before["dispatches"]);
        assert!(quantity_errors(&s).is_empty());
        qty[0] += 1;
        assign(&mut s, &[0, 1], &qty).unwrap();
        let s = valid(s).unwrap();
        assert_eq!(s["dispatches"][0], before["dispatches"][0]);
        assert!(arr(&s["dispatches"][1]["choices"]).is_empty());
        assert!(quantity_errors(&s).is_empty());
        assert_eq!(next_issue(&s).unwrap().0, 9);
    }

    #[test]
    fn selection_tracks_each_item_even_when_totals_match() {
        let mut s = valid(parse(SAMPLE).unwrap()).unwrap();
        let qty: Vec<_> = arr(&s["units"]).iter().map(|u| used_total(&s, u)).collect();
        assign(&mut s, &[0, 1], &qty).unwrap();
        let first = txt(&s["units"][0]["id"]);
        let second = txt(&s["units"][1]["id"]);
        s["festival_needs"][&first] = json!(qty[0] - 1);
        s["festival_needs"][&second] = json!(qty[1] + 1);
        assert_eq!(total(&s), qty.iter().sum::<i64>());
        assert_eq!(quantity_errors(&s).len(), 2);
        assert_eq!(next_issue(&s).unwrap().0, 10);
        s["festival_needs"][&first] = json!(100001);
        assert!(valid(s).is_err());
    }

    #[test]
    fn new_plate_drops_previous_load_proof_and_preserves_quantities() {
        let mut s = valid(parse(SAMPLE).unwrap()).unwrap();
        let qty: Vec<_> = arr(&s["units"]).iter().map(|u| used_total(&s, u)).collect();
        let original = dispatch_id(&s).to_owned();
        let other = fleet(&s)
            .iter()
            .position(|(_, plate, i)| i.is_none() && plate.ends_with("10-02"))
            .unwrap();
        assign(&mut s, &[other], &qty).unwrap();
        let s = valid(s).unwrap();
        assert_ne!(dispatch_id(&s), original);
        assert!(active_plate(&s).ends_with("10-02"));
        assert!(arr(&s["choices"]).is_empty());
        assert_eq!(count(&s["dispatches"][0]), total(&s));
        assert!(quantity_errors(&s).is_empty());
    }
}
