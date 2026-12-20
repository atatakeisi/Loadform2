use serde_json::{json, Value as V};
use std::collections::HashSet;
pub type R<T = ()> = Result<T, String>;
pub const NOTICE: &str = "試作・実運搬不可／参考シミュレーション";
pub const SAMPLE: &str = include_str!("../../docs/sample.json");
pub fn n(v: &V) -> i64 {
    v.as_i64().unwrap_or(0)
}
pub fn id(v: &V) -> usize {
    v.as_u64().unwrap_or(0) as usize
}
pub fn t(v: &V) -> &str {
    v.as_str().unwrap_or("")
}
pub fn arr(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
pub fn txt(v: &V) -> String {
    if v.is_null() {
        String::new()
    } else if v.is_string() {
        t(v).into()
    } else {
        v.to_string()
    }
}
pub fn need(ok: bool, msg: &str) -> R {
    if ok {
        Ok(())
    } else {
        Err(msg.into())
    }
}
pub fn grams(val: &str) -> R<i64> {
    let (whole, frac) = val.split_once('.').unwrap_or((val, ""));
    need(
        !whole.is_empty()
            && frac.len() <= 3
            && whole
                .bytes()
                .chain(frac.bytes())
                .all(|c| c.is_ascii_digit()),
        "重量は kg 単位で小数第3位までです",
    )?;
    format!("{whole}{frac:0<3}")
        .parse()
        .map_err(|_| "重量が範囲外です".into())
}
pub fn num(x: i64) -> String {
    let s = x.unsigned_abs().to_string();
    let mut out = if x < 0 { "-".into() } else { String::new() };
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',')
        }
        out.push(c)
    }
    out
}
pub fn kg(x: i64) -> String {
    let abs = x.unsigned_abs();
    let mut s = format!("{}{}", if x < 0 { "-" } else { "" }, num((abs / 1000) as i64));
    if !abs.is_multiple_of(1000) {
        s.push_str(format!(".{:03}", abs % 1000).trim_end_matches('0'))
    }
    s
}
pub fn truck(s: &V) -> &V {
    arr(&s["trucks"])
        .iter()
        .find(|v| v["id"] == s["vehicle"])
        .unwrap_or(&V::Null)
}
pub fn side<'a>(v: &'a V, entry: &str) -> Option<&'a V> {
    let key = match entry {
        "左側" => "L",
        "右側" => "R",
        _ => return None,
    };
    let mut rows = arr(&v["side"]).iter().filter(|a| a[0] == key);
    let a = rows.next()?;
    (rows.next().is_none()
        && range(&a[1], 0, n(&v["d"]))
        && range(&a[2], 1, n(&v["d"]) - n(&a[1]))
        && range(&a[3], 1, n(&v["h"])))
    .then_some(a)
}
pub fn units(s: &V) -> Vec<V> {
    let mut list = vec![];
    for (idx, u) in arr(&s["units"]).iter().enumerate() {
        for i in 1..=n(&u["q"]) {
            let mut v = u.clone();
            v["key"] = json!(format!("{}-{i}", t(&u["id"])));
            v["n"] = json!(idx);
            list.push(v)
        }
    }
    list
}
pub fn size(u: &V, r: i64) -> [i64; 3] {
    let mut a = [n(&u["w"]), n(&u["d"]), n(&u["h"])];
    if r % 2 != 0 {
        a.swap(0, 1)
    }
    a
}
pub fn job(s: &V) -> V {
    let mut j = json!({"truck":truck(s)});
    for k in [
        "units", "extra", "gap", "spacing", "entry", "edges", "seed", "budget",
    ] {
        j[k] = s[k].clone()
    }
    j
}
pub fn solve(j: &V) -> R<V> {
    let v: V = slo::evaluate(j).map_err(|e| e.to_string())?;
    if v["error"].is_string() {
        let mut msg = txt(&v["error"]);
        if let Some(i) = v["item"].as_u64() {
            if let Some(u) = units(j).get(i as usize) {
                msg = msg.replacen(t(&u["id"]), t(&u["key"]), 1)
            }
        }
        return Err(msg);
    }
    Ok(v)
}
pub fn audit(s: &V, c: &mut V) -> R {
    let mut j = job(s);
    j["plan"] = c["plan"].clone();
    let report = solve(&j)?;
    need(
        !arr(&report["issues"])
            .iter()
            .any(|e| matches!(t(&e[0]), "ID" | "SEQUENCE")),
        "個体または手順が不正",
    )?;
    c["proof"] = report["proof"].clone();
    c["report"] = report;
    Ok(())
}
fn safe(v: &V, d: usize) -> bool {
    d < 16
        && match v {
            V::String(x) => x.encode_utf16().count() <= 2000,
            V::Number(x) => x
                .as_i64()
                .is_some_and(|x| x.unsigned_abs() <= 9007199254740991),
            V::Array(a) => a.iter().all(|x| safe(x, d + 1)),
            V::Object(o) => o.iter().all(|(k, v)| {
                !matches!(k.as_str(), "__proto__" | "constructor" | "prototype") && safe(v, d + 1)
            }),
            _ => true,
        }
}
pub fn range(v: &V, l: i64, h: i64) -> bool {
    v.as_i64().is_some_and(|x| (l..=h).contains(&x))
}
pub fn master_ok(v: &V, is_truck: bool) -> R {
    let key = t(&v["id"]);
    need(
        (1..=40).contains(&key.len())
            && key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            && !t(&v["name"]).trim().is_empty()
            && range(&v["revision"], 1, 100000)
            && ["name", "type", "verified", "evidence", "notes"]
                .iter()
                .all(|k| v[*k].is_string()),
        "ID・名称・版を確認してください",
    )?;
    let msg = format!("{key} の寸法・重量・詳細値を確認");
    let dims = size(v, 0);
    let [w, d, h] = dims;
    need(
        dims.iter().all(|x| (1..=100000).contains(x))
            && range(&v[if is_truck { "max" } else { "g" }], 1, 1000000000),
        &msg,
    )?;
    if is_truck {
        need(
            v.get("plate")
                .is_none_or(|x| x.is_string() && t(x).encode_utf16().count() <= 40),
            "車番は40文字以内です",
        )?;
        return need(
            range(&v["left"], 0, w)
                && range(&v["door"], 1, w - n(&v["left"]))
                && range(&v["high"], 1, h)
                && v["side"].is_array()
                && v["blocks"].is_array()
                && arr(&v["blocks"]).len() <= 100
                && arr(&v["blocks"]).iter().all(|b| {
                    arr(b).len() == 4
                        && range(&b[0], 0, w)
                        && range(&b[1], 0, d)
                        && range(&b[2], 1, w - n(&b[0]))
                        && range(&b[3], 1, d - n(&b[1]))
                }),
            &msg,
        );
    }
    let point = |p: &V| arr(p).len() == 3 && (0..3).all(|i| range(&p[i], 0, dims[i]));
    let faces = ["L", "R", "F", "B", "U", "T"];
    need(
        ["maker", "model", "category", "method", "variant"]
            .iter()
            .all(|k| v[*k].is_string())
            && v.get("zone").is_none_or(|z| z.is_string())
            && range(&v["stock"], 0, 100000)
            && range(&v["q"], 0, 300.min(n(&v["stock"])))
            && range(&v["group"], 0, 100000)
            && (1..=4).contains(&arr(&v["rot"]).len())
            && arr(&v["rot"]).iter().all(|r| range(r, 0, 3))
            && arr(&v["rot"]).iter().map(n).collect::<HashSet<_>>().len() == arr(&v["rot"]).len()
            && arr(&v["rank"]).len() == 2
            && arr(&v["mode"]).len() == 2
            && (0..2).all(|i: usize| {
                range(&v["rank"][i], 0, 9999)
                    && matches!(t(&v["mode"][i]), "自由" | "厳守" | "優先")
            }),
        &msg,
    )?;
    need(
        ["ties", "fragile", "casters", "handles"]
            .iter()
            .all(|k| v[*k].is_array())
            && (v["com"].is_null() || point(&v["com"]))
            && arr(&v["ties"]).iter().all(point)
            && arr(&v["fragile"]).iter().all(|x| faces.contains(&t(x)))
            && arr(&v["casters"]).len() <= 16
            && arr(&v["casters"]).iter().all(|c| {
                point(&c["p"])
                    && c["p"][2] == 0
                    && range(&c["swivel"], 0, 100000)
                    && c["lock"].is_boolean()
            }),
        &msg,
    )?;
    need(
        arr(&v["handles"]).len() <= 16
            && arr(&v["handles"]).iter().all(|h| {
                faces
                    .iter()
                    .position(|f| *f == t(&h["face"]))
                    .is_some_and(|i| {
                        point(&h["p"])
                            && n(&h["p"][i / 2]) == if i % 2 == 0 { 0 } else { dims[i / 2] }
                            && range(&h["radius"], 1, 100000)
                            && range(&h["reach"], 1, 100000)
                            && matches!(t(&h["phase"]), "両方" | "積込" | "荷降")
                    })
            }),
        "取っ手を指定面に合わせてください",
    )
}
pub fn truck_by_id<'a>(s: &'a V, key: &str) -> &'a V {
    arr(&s["trucks"])
        .iter()
        .find(|v| t(&v["id"]) == key)
        .unwrap_or(&V::Null)
}
pub fn dispatch_from_top(s: &V, label: &str) -> V {
    let mut qs = serde_json::Map::new();
    for u in arr(&s["units"]) {
        qs.insert(txt(&u["id"]), u["q"].clone());
    }
    json!({
        "label": label,
        "vehicle": s["vehicle"],
        "entry": s["entry"],
        "extra": s["extra"],
        "q": qs,
        "edges": s["edges"],
        "choices": s["choices"],
        "selected": s["selected"]
    })
}
pub fn sync_active_dispatch(s: &mut V) {
    let idx = id(&s["active_dispatch"]);
    let label = s["dispatches"]
        .get(idx)
        .map(|d| txt(&d["label"]))
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| format!("{}号車", idx + 1));
    let snap = dispatch_from_top(s, &label);
    if let Some(list) = s["dispatches"].as_array_mut() {
        if let Some(slot) = list.get_mut(idx) {
            *slot = snap;
        }
    }
}
pub fn switch_dispatch(s: &mut V, target: usize) -> R {
    sync_active_dispatch(s);
    let d = s["dispatches"]
        .get(target)
        .cloned()
        .ok_or("指定の号車が見つかりません")?;
    s["active_dispatch"] = json!(target);
    s["vehicle"] = d["vehicle"].clone();
    s["entry"] = d["entry"].clone();
    s["extra"] = d["extra"].clone();
    s["edges"] = d["edges"].clone();
    s["choices"] = d["choices"].clone();
    s["selected"] = d["selected"].clone();
    if let Some(list) = s["units"].as_array_mut() {
        for u in list {
            let key = txt(&u["id"]);
            let q = d["q"].get(&key).map(n).unwrap_or(0);
            let stock = n(&u["stock"]);
            u["q"] = json!(q.clamp(0, 300.min(stock)));
        }
    }
    Ok(())
}
pub fn add_dispatch(s: &mut V) -> R<usize> {
    sync_active_dispatch(s);
    let len = arr(&s["dispatches"]).len();
    need(len < 10, "配車は最大10台までです")?;
    let used: HashSet<String> = arr(&s["dispatches"])
        .iter()
        .map(|d| txt(&d["vehicle"]))
        .collect();
    let vehicle = arr(&s["trucks"])
        .iter()
        .find(|tr| !used.contains(t(&tr["id"])))
        .or_else(|| arr(&s["trucks"]).first())
        .map(|tr| txt(&tr["id"]))
        .unwrap_or_else(|| txt(&s["vehicle"]));
    let label = format!("{}号車", len + 1);
    let new_d = json!({
        "label": label,
        "vehicle": vehicle,
        "entry": "後方",
        "extra": 0,
        "q": {},
        "edges": [[], []],
        "choices": [],
        "selected": 0
    });
    if let Some(list) = s["dispatches"].as_array_mut() {
        list.push(new_d);
    }
    switch_dispatch(s, len)?;
    Ok(len)
}
pub fn remove_dispatch(s: &mut V, target: usize) -> R {
    sync_active_dispatch(s);
    let len = arr(&s["dispatches"]).len();
    need(len > 1, "最後の1台は削除できません")?;
    need(target < len, "指定の号車が見つかりません")?;
    if let Some(list) = s["dispatches"].as_array_mut() {
        list.remove(target);
    }
    let next = target.min(len - 2);
    s["active_dispatch"] = json!(next);
    let d = s["dispatches"][next].clone();
    s["vehicle"] = d["vehicle"].clone();
    s["entry"] = d["entry"].clone();
    s["extra"] = d["extra"].clone();
    s["edges"] = d["edges"].clone();
    s["choices"] = d["choices"].clone();
    s["selected"] = d["selected"].clone();
    if let Some(list) = s["units"].as_array_mut() {
        for u in list {
            let key = txt(&u["id"]);
            let q = d["q"].get(&key).map(n).unwrap_or(0);
            let stock = n(&u["stock"]);
            u["q"] = json!(q.clamp(0, 300.min(stock)));
        }
    }
    Ok(())
}
pub fn dispatch_zones(s: &V, d: &V) -> Vec<String> {
    let mut zones = vec![];
    for u in arr(&s["units"]) {
        let q = d["q"].get(t(&u["id"])).map(n).unwrap_or(0);
        let z = t(&u["zone"]).trim();
        if q > 0 && !z.is_empty() && !zones.iter().any(|x| x == z) {
            zones.push(z.to_string());
        }
    }
    zones
}
pub fn move_overflow_to_next_dispatch(s: &mut V) -> R<usize> {
    sync_active_dispatch(s);
    let cur = id(&s["active_dispatch"]);
    let sel = id(&s["selected"]);
    let missing = arr(&s["choices"][sel]["report"]["missing"]).to_vec();
    need(!missing.is_empty(), "未積載の機材はありません")?;
    let a = units(s);
    let mut counts: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
    for m in &missing {
        if let Some(u) = a.get(id(m)) {
            *counts.entry(txt(&u["id"])).or_insert(0) += 1;
        }
    }
    need(!counts.is_empty(), "移せる未積載機材がありません")?;
    let total_moved: usize = counts.values().sum::<i64>() as usize;
    if let Some(list) = s["units"].as_array_mut() {
        for u in list {
            let key = txt(&u["id"]);
            if let Some(&sub) = counts.get(&key) {
                u["q"] = json!((n(&u["q"]) - sub).max(0));
            }
        }
    }
    s["choices"] = json!([]);
    s["selected"] = json!(0);
    sync_active_dispatch(s);
    let len = arr(&s["dispatches"]).len();
    let target = if cur + 1 < len {
        cur + 1
    } else {
        add_dispatch(s)?
    };
    if let Some(slot) = s["dispatches"].get_mut(target) {
        if !slot["q"].is_object() {
            slot["q"] = json!({});
        }
        for (key, add_q) in counts {
            let prev = slot["q"].get(&key).map(n).unwrap_or(0);
            slot["q"][key] = json!(prev + add_q);
        }
        slot["choices"] = json!([]);
        slot["selected"] = json!(0);
    }
    switch_dispatch(s, target)?;
    Ok(total_moved)
}
pub fn plate_parts(plate: &str) -> (&str, &str) {
    let trimmed = plate.trim();
    if let Some((head, tail)) = trimmed.rsplit_once(|c: char| c.is_whitespace() || c == '　') {
        if tail.chars().any(|c| c.is_ascii_digit()) {
            return (head.trim(), tail.trim());
        }
    }
    ("", trimmed)
}
pub fn valid(mut s: V) -> R<V> {
    need(
        safe(&s, 0) && s["schema"] == 1 && s["engine"] == "0.1.0",
        "非対応の形式・階層または数値です",
    )?;
    if s.get("spacing").is_none() {
        s["spacing"] = json!(0)
    }
    if s.get("address").is_none() {
        s["address"] = json!("")
    }
    if s.get("team").is_none() {
        s["team"] = json!("")
    }
    if s.get("leader").is_none() {
        s["leader"] = json!("")
    }
    if s.get("time").is_none() {
        s["time"] = json!("")
    }
    need(
        !t(&s["name"]).trim().is_empty()
            && s["venue"].is_string()
            && s["address"].is_string()
            && s["team"].is_string()
            && s["leader"].is_string()
            && s["time"].is_string()
            && s["date"].is_string()
            && range(&s["version"], 1, 100000)
            && range(&s["seed"], 0, u32::MAX as i64)
            && range(&s["budget"], 1, 60)
            && range(&s["extra"], 0, 1000000000)
            && range(&s["gap"], 0, 10000)
            && range(&s["spacing"], 0, 10000)
            && matches!(t(&s["entry"]), "後方" | "左側" | "右側" | "側面"),
        "案件・探索条件を確認してください",
    )?;
    if let Some(list) = s["units"].as_array_mut() {
        for u in list {
            if u.get("zone").is_none() {
                u["zone"] = json!("");
            }
        }
    }
    for k in ["units", "trucks"] {
        let list = arr(&s[k]);
        let mut ids = HashSet::new();
        need((1..=300).contains(&list.len()), "マスターは1〜300件")?;
        for u in list {
            master_ok(u, k == "trucks")?;
            need(ids.insert(t(&u["id"])), "ID 重複")?
        }
    }
    let count = arr(&s["units"]).iter().map(|u| n(&u["q"])).sum::<i64>();
    need(count <= 300 && !truck(&s).is_null(), "上限300点・車両必須")?;
    if matches!(t(&s["entry"]), "左側" | "右側") {
        need(
            side(truck(&s), t(&s["entry"])).is_some(),
            "ウイング開口を先に車両詳細で登録してください",
        )?
    }
    need(
        arr(&s["edges"]).len() == 2
            && arr(&s["edges"]).iter().all(|e| {
                e.is_array()
                    && arr(e).len() <= 100
                    && arr(e).iter().all(|p| {
                        arr(p).len() == 2
                            && arr(p)
                                .iter()
                                .all(|key| arr(&s["units"]).iter().any(|u| u["id"] == *key))
                    })
            }),
        "依存ID不正",
    )?;
    need(
        s["choices"].is_array() && arr(&s["choices"]).len() <= 6,
        "候補数超過",
    )?;
    let mut choices = s["choices"].take();
    for c in choices.as_array_mut().unwrap() {
        let p = &c["plan"];
        let boxes = arr(&p["boxes"]);
        let mut ids = HashSet::new();
        need(
            p["boxes"].is_array()
                && boxes.len() <= 300
                && boxes.iter().all(|b| {
                    range(&b["i"], 0, count - 1)
                        && ids.insert(id(&b["i"]))
                        && range(&b["x"], -100000, 100000)
                        && range(&b["y"], -100000, 100000)
                        && b["z"] == 0
                        && range(&b["r"], 0, 3)
                })
                && arr(&p["order"]).len() == 2
                && arr(&p["order"]).iter().all(|o| {
                    o.is_array()
                        && arr(o).len() == ids.len()
                        && arr(o)
                            .iter()
                            .all(|i| range(i, 0, count - 1) && ids.contains(&id(i)))
                        && arr(o).iter().map(id).collect::<HashSet<_>>().len() == ids.len()
                }),
            "配置データ不正",
        )?;
        let mut pins = HashSet::new();
        if let Some(x) = c.get("pins") {
            need(
                x.is_array()
                    && arr(x).iter().all(|i| {
                        range(i, 0, count - 1) && ids.contains(&id(i)) && pins.insert(id(i))
                    }),
                "先積み対象が不正です",
            )?
        }
        audit(&s, c)?;
        if !matches!(
            t(&c["state"]),
            "found"
                | "partial"
                | "cancelled"
                | "manual"
                | "provably_infeasible"
                | "not_found_within_budget"
        ) {
            c["state"] = json!("再検証")
        }
    }
    s["choices"] = choices;
    if id(&s["selected"]) >= arr(&s["choices"]).len() || !s["selected"].is_u64() {
        s["selected"] = json!(0)
    }
    if !s["dispatches"].is_array() || arr(&s["dispatches"]).is_empty() {
        s["dispatches"] = json!([dispatch_from_top(&s, "1号車")]);
        s["active_dispatch"] = json!(0);
    } else {
        let len = arr(&s["dispatches"]).len();
        if !s["active_dispatch"].is_u64() || id(&s["active_dispatch"]) >= len {
            s["active_dispatch"] = json!(0);
        }
        sync_active_dispatch(&mut s);
    }
    s["notice"] = json!(NOTICE);
    Ok(s)
}
pub fn rank(results: &mut Vec<V>, candidate: V, pinned: bool) {
    if results.iter().any(|c| c["plan"] == candidate["plan"]) {
        return;
    }
    results.push(candidate);
    results.sort_by_key(|c| {
        let r = &c["report"];
        (
            r["hard"] != true,
            arr(&r["missing"]).len(),
            if pinned { 0 } else { n(&r["extent"]) },
            n(&r["inversions"]),
            arr(&r["warnings"]).len(),
            n(&r["extent"]),
        )
    });
    if results[0]["report"]["hard"] == true {
        results.retain(|c| c["report"]["hard"] == true);
        results.truncate(5)
    } else {
        results.truncate(1)
    }
}
pub fn parse(s: &str) -> R<V> {
    serde_json::from_str(s).map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schema_and_audit() {
        let s = valid(parse(SAMPLE).unwrap()).unwrap();
        assert_eq!(valid(s.clone()).unwrap(), s);
        let mut bad = s.clone();
        bad["choices"][0]["report"]["hard"] = json!(false);
        assert_eq!(valid(bad).unwrap(), s);
        for (k, v) in [
            ("q", json!(-1)),
            ("handles", json!([{}])),
            ("id", json!("<script>")),
        ] {
            let mut bad = s.clone();
            bad["units"][0][k] = v;
            assert!(valid(bad).is_err())
        }
    }
    #[test]
    fn decimal() {
        assert_eq!(grams("32.125"), Ok(32125));
        assert!(grams("32.1234").is_err());
        assert_eq!(kg(-500), "-0.5");
        assert_eq!(kg(1250), "1.25");
        assert_eq!(plate_parts("品川 100 あ 12-34"), ("品川 100 あ", "12-34"));
        assert_eq!(plate_parts("例-01"), ("", "例-01"));
    }
    #[test]
    fn wing_rank_uses_extent_and_rot_rejects_duplicates() {
        let mut s = valid(parse(SAMPLE).unwrap()).unwrap();
        s["units"][0]["rot"] = json!([0, 0]);
        assert!(valid(s).is_err());
        let mut results = vec![];
        rank(
            &mut results,
            json!({"plan":{"boxes":[1]},"report":{"hard":true,"missing":[],"length":5920,"extent":1900,"inversions":33,"warnings":[1,2]}}),
            false,
        );
        rank(
            &mut results,
            json!({"plan":{"boxes":[2]},"report":{"hard":true,"missing":[],"length":6080,"extent":1560,"inversions":0,"warnings":[]}}),
            false,
        );
        assert_eq!(results[0]["report"]["extent"], 1560);
    }
}
