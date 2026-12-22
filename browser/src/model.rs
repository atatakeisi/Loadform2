use serde_json::{json, Value as V};
use std::collections::HashSet;
pub type R<T = ()> = Result<T, String>;
pub const NOTICE: &str = "試作・実運搬不可／参考シミュレーション";
pub const SAMPLE: &str = include_str!("../../docs/sample.json");
pub const MAX_DISPATCHES: usize = 10;
pub const MAX_TRUCK_TYPES: usize = 300;
pub const MAX_PLATES_PER_TYPE: usize = 100;
pub const VEHICLE_KINDS: [&str; 8] = [
    "未設定",
    "バン",
    "ワゴン",
    "軽バン",
    "ボックス車",
    "ウイング車",
    "平ボディ",
    "その他",
];
pub const REAR_DOORS: [&str; 5] = ["", "跳ね上げ", "観音開き", "スライド", "その他"];
pub const OBSTACLE_KINDS: [&str; 5] = ["タイヤハウス", "座席", "棚", "仕切り", "その他"];
pub const OWNERSHIPS: [&str; 3] = ["自社", "レンタル", "その他"];

pub fn vehicle_kind(tr: &V) -> &str {
    let k = t(&tr["vehicle_kind"]).trim();
    if k.is_empty() {
        "未設定"
    } else {
        k
    }
}
pub fn is_van_like(tr: &V) -> bool {
    matches!(vehicle_kind(tr), "バン" | "ワゴン" | "軽バン")
}
pub fn entry_label(tr: &V, entry: &str) -> String {
    match entry {
        "後方" => {
            let rd = t(&tr["rear_door"]).trim();
            if rd.is_empty() {
                "後方".into()
            } else {
                format!("後方（{rd}）")
            }
        }
        "左側" => {
            if is_van_like(tr) {
                "左側スライドドア".into()
            } else {
                "左側（ウイング／側面）".into()
            }
        }
        "右側" => {
            if is_van_like(tr) {
                "右側スライドドア".into()
            } else {
                "右側（ウイング／側面）".into()
            }
        }
        other => other.into(),
    }
}
pub fn obstacle_info(tr: &V, idx: usize) -> (String, String, Option<i64>, bool, bool) {
    let m = arr(&tr["obstacle_meta"]).get(idx);
    let name = m.map(|x| t(&x["name"]).trim()).unwrap_or("").to_owned();
    let kind = m
        .map(|x| t(&x["kind"]).trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("その他")
        .to_owned();
    let h = m
        .and_then(|x| x.get("h"))
        .and_then(V::as_i64)
        .filter(|&v| v > 0);
    let stackable = m.is_some_and(|x| x["stackable"] == true);
    let foldable = m.is_some_and(|x| x["foldable"] == true);
    (name, kind, h, stackable, foldable)
}
// Keep the original side opening tuples unchanged for the loading engine.
pub fn vehicle_notes(v: &V) -> Vec<String> {
    let mut notes = Vec::new();
    if !t(&v["rear_door"]).is_empty() {
        notes.push(format!(
            "後部ドア：{}（開口 {}×{} mm）",
            t(&v["rear_door"]),
            v["door"],
            v["high"]
        ));
    }
    for (key, dir, entry) in [("step_l", "左", "左側"), ("step_r", "右", "右側")] {
        let door = if is_van_like(v) {
            "スライドドア"
        } else {
            "側開口"
        };
        if let Some(a) = side(v, entry) {
            let step = v[key]
                .as_i64()
                .map(|h| format!("{h} mm"))
                .unwrap_or_else(|| "未登録".into());
            notes.push(format!(
                "{dir}{door}あり（前端から {} mm、幅 {} mm、高さ {} mm、段差 {step}）",
                a[1], a[2], a[3]
            ));
        } else if is_van_like(v) {
            notes.push(format!("{dir}{door}なし（登録上）"));
        }
    }
    if n(&v["floor_h"]) > 0 {
        notes.push(format!("床面高：{} mm", v["floor_h"]));
    }
    let blocks = arr(&v["blocks"]);
    if !blocks.is_empty() {
        notes.push(format!(
            "障害物：{}件（積載計算では座席を含めて回避）",
            blocks.len()
        ));
        for (i, a) in blocks.iter().enumerate() {
            let (name, kind, h, stack, fold) = obstacle_info(v, i);
            let title = if name.is_empty() {
                kind
            } else {
                format!("{name}（{kind}）")
            };
            let height = h
                .map(|x| format!("高{x}mm"))
                .unwrap_or_else(|| "高不明→安全側判定".into());
            let stacking = if stack {
                "上載せ可〔自動では回避〕"
            } else {
                "上載せ不可"
            };
            let folding = if fold { "・可倒" } else { "" };
            notes.push(format!(
                "{title}：位置 X{} Y{}、幅{}×奥行{} mm、{height}・{stacking}{folding}",
                a[0], a[1], a[2], a[3]
            ));
        }
    }
    for (key, label) in [
        ("ceiling_note", "天井/壁の張り出し"),
        ("payload_note", "積載注意"),
    ] {
        if !t(&v[key]).trim().is_empty() {
            notes.push(format!("{label}：{}", t(&v[key])));
        }
    }
    notes
}
pub fn truck_display_name(tr: &V) -> String {
    let name = t(&tr["name"]).trim();
    let kind = vehicle_kind(tr);
    if kind == "未設定" {
        name.to_owned()
    } else {
        format!("{name}〔{kind}〕")
    }
}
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
    let mut s = format!(
        "{}{}",
        if x < 0 { "-" } else { "" },
        num((abs / 1000) as i64)
    );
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
pub fn valid_bg_image(s: &str) -> bool {
    if s.is_empty() {
        return true;
    }
    if s.len() > 1_200_000 {
        return false;
    }
    let Some(rest) = s
        .strip_prefix("data:image/jpeg;base64,")
        .or_else(|| s.strip_prefix("data:image/png;base64,"))
        .or_else(|| s.strip_prefix("data:image/webp;base64,"))
    else {
        return false;
    };
    !rest.is_empty()
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
}
fn safe(v: &V, d: usize) -> bool {
    safe_inner(v, d, false)
}
fn safe_inner(v: &V, d: usize, allow_bg: bool) -> bool {
    d < 16
        && match v {
            V::String(x) => {
                if allow_bg {
                    valid_bg_image(x)
                } else {
                    x.encode_utf16().count() <= 2000
                }
            }
            V::Number(x) => x
                .as_i64()
                .is_some_and(|x| x.unsigned_abs() <= 9007199254740991),
            V::Array(a) => a.iter().all(|x| safe_inner(x, d + 1, false)),
            V::Object(o) => o.iter().all(|(k, v)| {
                !matches!(k.as_str(), "__proto__" | "constructor" | "prototype")
                    && safe_inner(v, d + 1, d == 1 && k == "bg_image")
            }),
            _ => true,
        }
}
pub fn range(v: &V, l: i64, h: i64) -> bool {
    v.as_i64().is_some_and(|x| (l..=h).contains(&x))
}
fn valid_plate(p: &V) -> bool {
    p.is_string() && t(p).encode_utf16().count() <= 40
}
pub fn master_ok(v: &V, is_truck: bool) -> R {
    let key = t(&v["id"]);
    need(
        (1..=40).contains(&key.len())
            && key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            && !matches!(key, "constructor" | "prototype" | "__proto__")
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
            v.get("plate").is_none_or(valid_plate)
                && v.get("fleet_count").is_none_or(|x| range(x, 1, 100))
                && v.get("plates").is_none_or(|list| {
                    list.is_array() && arr(list).len() <= 100 && arr(list).iter().all(valid_plate)
                }),
            "保管台数は1〜100台、登録車番は100件まで、各40文字以内です",
        )?;
        need(
            v.get("vehicle_kind")
                .is_none_or(|x| x.is_string() && (t(x).is_empty() || VEHICLE_KINDS.contains(&t(x))))
                && v.get("rear_door")
                    .is_none_or(|x| x.is_string() && REAR_DOORS.contains(&t(x)))
                && v.get("floor_h").is_none_or(|x| range(x, 0, 3000))
                && ["step_l", "step_r"]
                    .iter()
                    .all(|k| v.get(*k).is_none_or(|x| range(x, 0, 100000)))
                && v.get("preset_used").is_none_or(V::is_boolean)
                && v.get("temp_vehicle").is_none_or(V::is_boolean)
                && ["ceiling_note", "dim_note", "payload_note"]
                    .iter()
                    .all(|k| v.get(*k).is_none_or(|x| x.is_string() && t(x).encode_utf16().count() <= 200)),
            "車種区分・ドア形式・床面高・補足欄を確認してください",
        )?;
        if let Some(om) = v.get("obstacle_meta") {
            need(
                om.is_array()
                    && arr(om).len() <= 100
                    && arr(om).iter().all(|m| {
                        m.is_object()
                            && m.get("name").is_none_or(|x| x.is_string() && t(x).encode_utf16().count() <= 60)
                            && m.get("kind").is_none_or(|x| x.is_string() && OBSTACLE_KINDS.contains(&t(x)))
                            && m.get("h").is_none_or(|x| x.is_null() || range(x, 1, h))
                            && m.get("stackable").is_none_or(V::is_boolean)
                            && m.get("foldable").is_none_or(V::is_boolean)
                    }),
                "障害物の名称・種類・高さを確認してください",
            )?;
        }
        if let Some(pr) = v.get("plate_records") {
            need(
                pr.is_array()
                    && arr(pr).len() <= 100
                    && arr(pr).iter().all(|r| {
                        r.is_object()
                            && r.get("plate").is_some_and(valid_plate)
                            && r.get("ownership")
                                .is_none_or(|x| x.is_string() && OWNERSHIPS.contains(&t(x)))
                            && r.get("depot")
                                .is_none_or(|x| x.is_string() && t(x).encode_utf16().count() <= 60)
                            && r.get("note")
                                .is_none_or(|x| x.is_string() && t(x).encode_utf16().count() <= 120)
                    }),
                "実車リスト（所有区分・保管場所・メモ）を確認してください",
            )?;
        }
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
// Old snapshots receive IDs once, on import. Array indices can change on removal.
pub fn new_id() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let mut bytes = [0u8; 16];
        super::win()
            .crypto()
            .expect("Web Crypto")
            .get_random_values_with_u8_array(&mut bytes)
            .expect("random ID");
        format!("{:032x}", u128::from_le_bytes(bytes))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        format!("{:032x}", NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

pub fn registered(v: &V) -> impl Iterator<Item = &str> {
    let mut seen = HashSet::new();
    std::iter::once(t(&v["plate"]))
        .chain(arr(&v["plates"]).iter().map(t))
        .map(str::trim)
        .filter(move |p| !p.is_empty() && seen.insert(*p))
}
pub fn dispatch_plate<'a>(s: &'a V, d: &'a V) -> &'a str {
    let p = t(&d["plate"]).trim();
    if p.is_empty() {
        if d["plate_pending"] == true {
            return "";
        }
        let default = registered(truck_by_id(s, t(&d["vehicle"])))
            .next()
            .unwrap_or("");
        // A repeated vehicle type can await a rental plate when all numbers are in use.
        if arr(&s["dispatches"]).iter().any(|other| {
            !t(&other["plate"]).is_empty() && plate_key(t(&other["plate"])) == plate_key(default)
        }) {
            ""
        } else {
            default
        }
    } else {
        p
    }
}
pub fn dispatch_plate_display<'a>(s: &'a V, d: &'a V) -> &'a str {
    let p = dispatch_plate(s, d);
    if p.is_empty() {
        "車番未定"
    } else {
        p
    }
}
pub fn active_plate(s: &V) -> &str {
    dispatch_plate(s, &s["dispatches"][id(&s["active_dispatch"])])
}
pub fn plate_key(p: &str) -> String {
    p.split_whitespace().collect()
}
pub fn free_plate<'a>(s: &'a V, v: &'a V, skip: usize) -> &'a str {
    registered(v)
        .find(|p| {
            arr(&s["dispatches"])
                .iter()
                .enumerate()
                .all(|(i, d)| i == skip || plate_key(dispatch_plate(s, d)) != plate_key(p))
        })
        .unwrap_or("")
}
pub fn used_total(s: &V, u: &V) -> i64 {
    arr(&s["dispatches"])
        .iter()
        .enumerate()
        .map(|(i, d)| {
            if i == id(&s["active_dispatch"]) {
                n(&u["q"])
            } else {
                n(&d["q"][t(&u["id"])])
            }
        })
        .sum()
}

// A new festival uses one internal draft vehicle until the first selection.
pub fn selected_dispatches(s: &V) -> &[V] {
    if s["select_trucks"] == true {
        &[]
    } else {
        arr(&s["dispatches"])
    }
}
pub fn dispatch_id(s: &V) -> &str {
    t(&s["dispatches"][id(&s["active_dispatch"])]["id"])
}
pub fn dispatch_from_top(s: &V, label: &str) -> V {
    let mut qs = serde_json::Map::new();
    for u in arr(&s["units"]) {
        qs.insert(txt(&u["id"]), u["q"].clone());
    }
    let active_d = s["dispatches"].get(id(&s["active_dispatch"]));
    let mut out = json!({
        "id": dispatch_id(s),
        "plate": active_d.map(|d| t(&d["plate"])).unwrap_or(""),
        "label": label,
        "vehicle": s["vehicle"],
        "entry": s["entry"],
        "extra": s["extra"],
        "q": qs,
        "edges": s["edges"],
        "choices": s["choices"],
        "selected": s["selected"]
    });
    if let (Some(src), Some(dst)) = (active_d, out.as_object_mut()) {
        for k in ["role", "zone_note", "assignee", "plate_pending", "temp_vehicle"] {
            if let Some(val) = src.get(k) {
                dst.insert(k.into(), val.clone());
            }
        }
    }
    out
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
    load_dispatch(s, target)
}
pub fn load_dispatch(s: &mut V, target: usize) -> R {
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
            need(
                (0..=300.min(n(&u["stock"]))).contains(&q),
                "配車数量が在庫または上限を超えています",
            )?;
            u["q"] = json!(q);
        }
    }
    Ok(())
}
pub fn add_dispatch(s: &mut V) -> R<usize> {
    sync_active_dispatch(s);
    let idx = append_dispatch(s)?;
    load_dispatch(s, idx)?;
    Ok(idx)
}
fn append_dispatch(s: &mut V) -> R<usize> {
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
    let label = (1..=len + 1)
        .map(|i| format!("{i}号車"))
        .find(|name| {
            arr(&s["dispatches"])
                .iter()
                .all(|d| !t(&d["label"]).starts_with(name.as_str()))
        })
        .unwrap();
    let new_d = json!({
        "id": new_id(),
        "label": label,
        "vehicle": vehicle,
        "plate": free_plate(s, truck_by_id(s, &vehicle), len),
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
    Ok(len)
}
fn renumber_dispatches(list: &mut [V]) {
    for (i, d) in list.iter_mut().enumerate() {
        let label = t(&d["label"]);
        if label.is_empty() {
            d["label"] = json!(format!("{}号車", i + 1));
        } else if let Some((number, suffix)) = label.split_once("号車") {
            if !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) {
                d["label"] = json!(format!("{}号車{suffix}", i + 1));
            }
        }
    }
}
pub fn removal_message(s: &V, idx: usize) -> String {
    let d = &s["dispatches"][idx];
    let role = t(&d["role"]);
    format!("{}（{}／{}）を削除します。\n役割：{}　担当者：{}\nこの号車の積荷の割り当て・役割・担当者・設置場所も消えます。残る号車は順番を保って番号を詰めます。",
        t(&d["label"]),dispatch_plate_display(s,d),t(&truck_by_id(s,t(&d["vehicle"]))["name"]),
        if role.is_empty(){"未設定"}else{role},if t(&d["assignee"]).is_empty(){"未設定"}else{t(&d["assignee"])})
}
pub fn move_dispatch(s: &mut V, from: usize, to: usize) -> R {
    sync_active_dispatch(s);
    let len = arr(&s["dispatches"]).len();
    need(from < len && to < len, "号車番号を確認してください")?;
    if from == to {
        return Ok(());
    }
    let active_id = dispatch_id(s).to_owned();
    if let Some(list) = s["dispatches"].as_array_mut() {
        let item = list.remove(from);
        list.insert(to, item);
        renumber_dispatches(list);
    }
    let next_active = arr(&s["dispatches"])
        .iter()
        .position(|d| t(&d["id"]) == active_id)
        .unwrap_or(0);
    load_dispatch(s, next_active)
}
fn prepare_dispatch_add(s: &mut V) -> R<usize> {
    sync_active_dispatch(s);
    if s["select_trucks"] == true {
        s["dispatches"] = json!([]);
    }
    let len = arr(&s["dispatches"]).len();
    need(len < MAX_DISPATCHES, "配車は最大10台までです")?;
    Ok(len)
}
pub fn add_pending_dispatch(
    s: &mut V,
    vehicle_id: &str,
    role: &str,
    assignee: &str,
    zone_note: &str,
) -> R<usize> {
    let len = prepare_dispatch_add(s)?;
    need(
        !truck_by_id(s, vehicle_id).is_null(),
        "車両の型を選択してください",
    )?;
    let label = (1..=len + 1)
        .map(|i| format!("{i}号車"))
        .find(|name| {
            arr(&s["dispatches"])
                .iter()
                .all(|d| !t(&d["label"]).starts_with(name.as_str()))
        })
        .unwrap_or_else(|| format!("{}号車", len + 1));
    let mut new_d = json!({
        "id": new_id(),
        "label": label,
        "vehicle": vehicle_id,
        "plate": "",
        "plate_pending": true,
        "entry": "後方",
        "extra": 0,
        "q": {},
        "edges": [[], []],
        "choices": [],
        "selected": 0
    });
    if !role.trim().is_empty() {
        new_d["role"] = json!(role.trim());
    }
    if !assignee.trim().is_empty() {
        new_d["assignee"] = json!(assignee.trim());
    }
    if !zone_note.trim().is_empty() {
        new_d["zone_note"] = json!(zone_note.trim());
    }
    if let Some(list) = s["dispatches"].as_array_mut() {
        list.push(new_d);
    }
    s["select_trucks"] = json!(false);
    load_dispatch(s, len)?;
    Ok(len)
}
pub fn add_rental_dispatch(
    s: &mut V,
    mut truck_obj: V,
    plate: &str,
    role: &str,
    assignee: &str,
    zone_note: &str,
) -> R<usize> {
    let len = prepare_dispatch_add(s)?;
    need(
        arr(&s["trucks"]).len() < MAX_TRUCK_TYPES,
        "車両の型は最大300種類までです",
    )?;
    let trimmed_plate = plate.trim();
    if !trimmed_plate.is_empty() {
        need(
            trimmed_plate.encode_utf16().count() <= 40,
            "車番は40文字以内です",
        )?;
        need(
            arr(&s["dispatches"])
                .iter()
                .all(|d| plate_key(dispatch_plate(s, d)) != plate_key(trimmed_plate)),
            "当日車番が他の号車と重複しています",
        )?;
    }
    let tid = txt(&truck_obj["id"]);
    need(
        arr(&s["trucks"]).iter().all(|tr| t(&tr["id"]) != tid),
        "同じIDの車両が既に存在します",
    )?;
    truck_obj["temp_vehicle"] = json!(true);
    truck_obj["plate"] = json!(trimmed_plate);
    truck_obj["plates"] = if trimmed_plate.is_empty() {
        json!([])
    } else {
        json!([trimmed_plate])
    };
    truck_obj["fleet_count"] = json!(1);
    master_ok(&truck_obj, true)?;
    if let Some(trucks) = s["trucks"].as_array_mut() {
        trucks.push(truck_obj);
    }
    let label = (1..=len + 1)
        .map(|i| format!("{i}号車"))
        .find(|name| {
            arr(&s["dispatches"])
                .iter()
                .all(|d| !t(&d["label"]).starts_with(name.as_str()))
        })
        .unwrap_or_else(|| format!("{}号車", len + 1));
    let mut new_d = json!({
        "id": new_id(),
        "label": label,
        "vehicle": tid,
        "plate": trimmed_plate,
        "plate_pending": trimmed_plate.is_empty(),
        "temp_vehicle": true,
        "entry": "後方",
        "extra": 0,
        "q": {},
        "edges": [[], []],
        "choices": [],
        "selected": 0
    });
    if !role.trim().is_empty() {
        new_d["role"] = json!(role.trim());
    }
    if !assignee.trim().is_empty() {
        new_d["assignee"] = json!(assignee.trim());
    }
    if !zone_note.trim().is_empty() {
        new_d["zone_note"] = json!(zone_note.trim());
    }
    if let Some(list) = s["dispatches"].as_array_mut() {
        list.push(new_d);
    }
    s["select_trucks"] = json!(false);
    load_dispatch(s, len)?;
    Ok(len)
}
pub fn remove_dispatch(s: &mut V, target: usize) -> R {
    sync_active_dispatch(s);
    let len = arr(&s["dispatches"]).len();
    need(len > 1, "最後の1台は削除できません")?;
    need(target < len, "指定の号車が見つかりません")?;
    s["venue_pending"] = json!(true);
    let removed_id = txt(&s["dispatches"][target]["id"]);
    if let Some(list) = s["dispatches"].as_array_mut() {
        list.remove(target);
        renumber_dispatches(list);
    }
    if let Some(vl) = s.get_mut("venue_layout").and_then(V::as_object_mut) {
        if let Some(zones) = vl.get_mut("zones").and_then(V::as_array_mut) {
            for z in zones {
                if t(&z["dispatch_id"]) == removed_id {
                    z["dispatch_id"] = json!("");
                }
            }
        }
        if let Some(items) = vl.get_mut("items").and_then(V::as_array_mut) {
            items.retain(|it| t(&it["dispatch_id"]) != removed_id);
        }
    }
    let next = target.min(len - 2);
    load_dispatch(s, next)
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
        append_dispatch(s)?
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
    load_dispatch(s, target)?;
    reconcile_venue_from_dispatches(s);
    Ok(total_moved)
}
pub fn default_venue_layout() -> V {
    json!({
        "mode": "outbound",
        "width_m": 30,
        "depth_m": 20,
        "bg_image": "",
        "bg_opacity": 45,
        "zones": [],
        "items": []
    })
}
pub fn zone_default_color(kind: &str) -> &'static str {
    match kind {
        "stage" => "#1d4ed8",
        "audience" => "#64748b",
        "foh" => "#7c3aed",
        "monitor" => "#0f766e",
        "power" => "#c2410c",
        "dock" => "#146346",
        _ => "#334155",
    }
}
fn valid_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s.as_bytes()[1..].iter().all(|b| b.is_ascii_hexdigit())
}
pub fn find_zone_at(s: &V, x: i64, y: i64) -> Option<V> {
    arr(&s["venue_layout"]["zones"])
        .iter()
        .rev()
        .find(|z| {
            let zx = n(&z["x"]);
            let zy = n(&z["y"]);
            let zw = n(&z["w"]);
            let zh = n(&z["h"]);
            x >= zx && x <= zx + zw && y >= zy && y <= zy + zh
        })
        .cloned()
}
/// Syncs venue layout placements into every dispatch's quantities, unit zones, and unloading priority.
/// Only plans with unchanged quantities and priority inputs may be reused.
pub fn sync_venue_to_dispatches(s: &mut V) -> R<Vec<usize>> {
    sync_active_dispatch(s);
    let items = arr(&s["venue_layout"]["items"]).to_vec();
    if items.is_empty() {
        return Ok(vec![]);
    }
    let zones_map: std::collections::HashMap<String, String> = arr(&s["venue_layout"]["zones"])
        .iter()
        .map(|z| (txt(&z["id"]), txt(&z["name"])))
        .collect();
    let is_return = t(&s["venue_layout"]["mode"]) == "return";
    let priority_phase = if is_return { 0 } else { 1 };
    let order_only = s["venue_layout"]["order_only"] == true;
    let mut reranked = HashSet::new();
    let mut per_dispatch: std::collections::HashMap<
        String,
        std::collections::HashMap<String, i64>,
    > = Default::default();
    let mut unit_zones: std::collections::HashMap<String, Vec<String>> = Default::default();
    let mut unit_min_prio: std::collections::HashMap<String, i64> = Default::default();

    for it in &items {
        let did = txt(&it["dispatch_id"]);
        let uid = txt(&it["unit_id"]);
        let qty = n(&it["qty"]);
        *per_dispatch
            .entry(did)
            .or_default()
            .entry(uid.clone())
            .or_insert(0) += qty;
        if let Some(zname) = zones_map.get(t(&it["zone_id"])) {
            let zt = zname.trim();
            if !zt.is_empty() {
                let list = unit_zones.entry(uid.clone()).or_default();
                if !list.iter().any(|x| x == zt) {
                    list.push(zt.to_string());
                }
            }
        }
        let prio = n(&it["priority"]);
        if prio > 0 {
            unit_min_prio
                .entry(uid)
                .and_modify(|p| *p = (*p).min(prio))
                .or_insert(prio);
        }
    }

    let unit_ids: Vec<String> = arr(&s["units"]).iter().map(|u| txt(&u["id"])).collect();
    if let Some(list) = s["units"].as_array_mut() {
        for u in list {
            let uid = txt(&u["id"]);
            if let Some(zs) = unit_zones.get(&uid).filter(|_| !order_only) {
                u["zone"] = json!(zs.join("・"));
            }
            if let Some(&prio) = unit_min_prio.get(&uid) {
                if n(&u["rank"][priority_phase]) != prio || u["mode"][priority_phase] == "自由" {
                    reranked.insert(uid.clone());
                }
                u["rank"][priority_phase] = json!(prio.clamp(0, 9999));
                if t(&u["mode"][priority_phase]) == "自由" {
                    u["mode"][priority_phase] = json!("優先");
                }
            }
        }
    }

    let mut changed = vec![];
    let active = id(&s["active_dispatch"]);
    if let Some(dispatches) = s["dispatches"].as_array_mut() {
        for (idx, d) in dispatches.iter_mut().enumerate() {
            let did = txt(&d["id"]);
            let target_map = per_dispatch.get(&did);
            let mut next_q = serde_json::Map::new();
            let mut q_changed = false;
            for uid in &unit_ids {
                let old_val = d["q"].get(uid).map(n).unwrap_or(0);
                let new_val = target_map.and_then(|m| m.get(uid)).copied().unwrap_or(0);
                if old_val != new_val || (new_val > 0 && reranked.contains(uid)) {
                    q_changed = true;
                }
                next_q.insert(uid.clone(), json!(new_val));
            }
            if q_changed {
                d["q"] = V::Object(next_q);
                d["choices"] = json!([]);
                d["selected"] = json!(0);
                changed.push(idx);
            }
        }
    }
    load_dispatch(s, active)?;
    Ok(changed)
}
/// Keeps existing venue layout items aligned when dispatch quantities are edited outside the venue tab.
pub fn reconcile_venue_from_dispatches(s: &mut V) {
    if arr(&s["venue_layout"]["items"]).is_empty() {
        return;
    }
    sync_active_dispatch(s);
    let zones: Vec<V> = arr(&s["venue_layout"]["zones"]).to_vec();
    let unit_meta: Vec<(String, String, i64)> = arr(&s["units"])
        .iter()
        .map(|u| {
            (
                txt(&u["id"]),
                txt(&u["zone"]),
                n(&u["rank"][1]).clamp(0, 99),
            )
        })
        .collect();
    let dispatches: Vec<(String, V)> = arr(&s["dispatches"])
        .iter()
        .map(|d| (txt(&d["id"]), d["q"].clone()))
        .collect();
    let mut items = arr(&s["venue_layout"]["items"]).to_vec();
    for (did, qmap) in &dispatches {
        for (uid, uzone, uprio) in &unit_meta {
            let target = qmap.get(uid).map(n).unwrap_or(0);
            let current: i64 = items
                .iter()
                .filter(|it| t(&it["dispatch_id"]) == did && t(&it["unit_id"]) == uid)
                .map(|it| n(&it["qty"]))
                .sum();
            if current < target {
                let diff = target - current;
                if let Some(existing) = items
                    .iter_mut()
                    .rev()
                    .find(|it| t(&it["dispatch_id"]) == did && t(&it["unit_id"]) == uid)
                {
                    existing["qty"] = json!(n(&existing["qty"]) + diff);
                } else {
                    let matched_zone = zones
                        .iter()
                        .find(|z| !uzone.is_empty() && uzone.contains(t(&z["name"])))
                        .or_else(|| zones.iter().find(|z| t(&z["dispatch_id"]) == did))
                        .or_else(|| zones.iter().find(|z| t(&z["kind"]) == "dock"));
                    let (x, y, zid, prio) = if let Some(z) = matched_zone {
                        (
                            (n(&z["x"]) + n(&z["w"]) / 2).clamp(20, 980),
                            (n(&z["y"]) + n(&z["h"]) / 2).clamp(20, 980),
                            txt(&z["id"]),
                            if n(&z["priority"]) > 0 {
                                n(&z["priority"])
                            } else {
                                *uprio
                            },
                        )
                    } else {
                        (500, 500, String::new(), *uprio)
                    };
                    items.push(json!({
                        "id": new_id(),
                        "unit_id": uid,
                        "qty": diff,
                        "x": x,
                        "y": y,
                        "zone_id": zid,
                        "dispatch_id": did,
                        "priority": prio.clamp(0, 99),
                        "note": ""
                    }));
                }
            } else if current > target {
                let mut excess = current - target;
                for it in items.iter_mut().rev() {
                    if excess == 0 {
                        break;
                    }
                    if t(&it["dispatch_id"]) == did && t(&it["unit_id"]) == uid {
                        let q = n(&it["qty"]);
                        let take = q.min(excess);
                        it["qty"] = json!(q - take);
                        excess -= take;
                    }
                }
                items.retain(|it| n(&it["qty"]) > 0);
            }
        }
    }
    if items != arr(&s["venue_layout"]["items"]) {
        s["venue_pending"] = json!(true);
        if s["venue_layout"]["order_only"] == true {
            let mut ranks = std::collections::HashMap::new();
            for item in arr(&s["venue_layout"]["items"]) {
                ranks.insert(txt(&item["unit_id"]), n(&item["priority"]));
            }
            let mut next = ranks.values().copied().max().unwrap_or(0);
            for item in &mut items {
                item["priority"] =
                    json!(*ranks.entry(txt(&item["unit_id"])).or_insert_with(|| {
                        next += 1;
                        next
                    }));
            }
        }
        s["venue_layout"]["items"] = json!(items);
        if s["venue_layout"]["order_only"] == true {
            super::setup_order::initialize(s);
        }
    }
}
/// Generates starter zones (if empty) and populates markers from the current dispatches.
pub fn populate_venue_from_dispatches(s: &mut V) -> R {
    sync_active_dispatch(s);
    if !s["venue_layout"].is_object() {
        s["venue_layout"] = default_venue_layout();
    }
    let d0 = arr(&s["dispatches"])
        .first()
        .map(|d| txt(&d["id"]))
        .unwrap_or_default();
    let d1 = arr(&s["dispatches"])
        .get(1)
        .map(|d| txt(&d["id"]))
        .unwrap_or_else(|| d0.clone());
    if arr(&s["venue_layout"]["zones"]).is_empty() {
        s["venue_layout"]["zones"] = json!([
            {
                "id": "z_stage",
                "name": "ステージ",
                "kind": "stage",
                "x": 160, "y": 40, "w": 540, "h": 240,
                "priority": 1,
                "dispatch_id": d0,
                "color": zone_default_color("stage")
            },
            {
                "id": "z_monitor",
                "name": "モニター・袖",
                "kind": "monitor",
                "x": 30, "y": 60, "w": 120, "h": 220,
                "priority": 2,
                "dispatch_id": d1,
                "color": zone_default_color("monitor")
            },
            {
                "id": "z_dock",
                "name": "搬入口（トラック着け）",
                "kind": "dock",
                "x": 740, "y": 40, "w": 230, "h": 240,
                "priority": 0,
                "dispatch_id": "",
                "color": zone_default_color("dock")
            },
            {
                "id": "z_audience",
                "name": "客席エリア",
                "kind": "audience",
                "x": 120, "y": 320, "w": 620, "h": 340,
                "priority": 0,
                "dispatch_id": "",
                "color": zone_default_color("audience")
            },
            {
                "id": "z_foh",
                "name": "FOH（PA卓）",
                "kind": "foh",
                "x": 290, "y": 710, "w": 280, "h": 220,
                "priority": 3,
                "dispatch_id": d0,
                "color": zone_default_color("foh")
            }
        ]);
    }
    let zones = arr(&s["venue_layout"]["zones"]).to_vec();
    let mut zone_slot: std::collections::HashMap<String, usize> = Default::default();
    let mut new_items = vec![];
    let phase = if s["venue_layout"]["mode"]=="return" {0} else {1};
    let planned = arr(&s["dispatches"]).iter().any(|d|!arr(&d["choices"]).is_empty());
    for d in arr(&s["dispatches"]) {
        let did = txt(&d["id"]);
        for u in arr(&s["units"]) {
            let uid = txt(&u["id"]);
            let q = d["q"].get(&uid).map(n).unwrap_or(0);
            if q <= 0 {
                continue;
            }
            let uzone = t(&u["zone"]).trim();
            let z = zones
                .iter()
                .find(|z| {
                    !uzone.is_empty()
                        && (uzone.contains(t(&z["name"])) || t(&z["name"]).contains(uzone))
                })
                .or_else(|| zones.iter().find(|z| t(&z["dispatch_id"]) == did))
                .or_else(|| zones.first());
            let (x, y, zid, prio) = if let Some(z) = z {
                let zkey = txt(&z["id"]);
                let slot = *zone_slot.entry(zkey.clone()).or_insert(0);
                *zone_slot.get_mut(&zkey).unwrap() += 1;
                let cols = ((n(&z["w"]) / 110).max(1)) as usize;
                let col = (slot % cols) as i64;
                let row = (slot / cols) as i64;
                let zx = n(&z["x"]);
                let zy = n(&z["y"]);
                let zw = n(&z["w"]);
                let zh = n(&z["h"]);
                let px = (zx + 55 + col * 105).min(zx + zw - 35).max(zx + 25);
                let py = (zy + 65 + row * 75).min(zy + zh - 30).max(zy + 35);
                let p = if n(&z["priority"]) > 0 {
                    n(&z["priority"])
                } else {
                    n(&u["rank"][1]).clamp(0, 99)
                };
                (px, py, zkey, p)
            } else {
                (500, 500, String::new(), n(&u["rank"][1]).clamp(0, 99))
            };
            // Expanding an existing plan on the map is not a request to change its priorities.
            let prio = if planned {
                if u["mode"][phase]=="自由" {0} else {n(&u["rank"][phase])}
            } else {prio};
            new_items.push(json!({
                "id": new_id(),
                "unit_id": uid,
                "qty": q,
                "x": x.clamp(20, 980),
                "y": y.clamp(20, 980),
                "zone_id": zid,
                "dispatch_id": did,
                "priority": prio.clamp(0, 300),
                "note": ""
            }));
        }
    }
    s["venue_layout"]["items"] = json!(new_items);
    Ok(())
}
pub fn make_return_trip(orig: &V) -> R<V> {
    let mut s = orig.clone();
    sync_active_dispatch(&mut s);
    let base_name = t(&s["name"]).trim();
    let new_name = if let Some(stripped) = base_name.strip_suffix("（撤収便）") {
        format!("{stripped}（往路）")
    } else if let Some(stripped) = base_name.strip_suffix("（往路）") {
        format!("{stripped}（撤収便）")
    } else {
        format!("{base_name}（撤収便）")
    };
    s["name"] = json!(new_name);
    s["version"] = json!(1);
    s["case_id"] = json!(new_id());

    let mut min_r = [i64::MAX; 2];
    let mut max_r = [i64::MIN; 2];
    for u in arr(&s["units"]) {
        for k in 0..2 {
            let r = n(&u["rank"][k]);
            min_r[k] = min_r[k].min(r);
            max_r[k] = max_r[k].max(r);
        }
    }
    if let Some(list) = s["units"].as_array_mut() {
        for u in list {
            let r0 = n(&u["rank"][0]);
            let r1 = n(&u["rank"][1]);
            let m0 = u["mode"][0].clone();
            let m1 = u["mode"][1].clone();
            let new_r0 = if min_r[1] <= max_r[1] {
                (max_r[1] - r1 + min_r[1]).clamp(0, 9999)
            } else {
                r1
            };
            let new_r1 = if min_r[0] <= max_r[0] {
                (max_r[0] - r0 + min_r[0]).clamp(0, 9999)
            } else {
                r0
            };
            u["rank"] = json!([new_r0, new_r1]);
            u["mode"] = json!([m1, m0]);
        }
    }

    let reverse_edges = |edges: &V| -> V {
        let rev = |list: &[V]| -> Vec<V> {
            list.iter()
                .map(|p| json!([p[1].clone(), p[0].clone()]))
                .collect()
        };
        json!([rev(arr(&edges[1])), rev(arr(&edges[0]))])
    };
    let reverse_choices = |choices: &mut V| {
        if let Some(list) = choices.as_array_mut() {
            for c in list {
                let o0: Vec<V> = arr(&c["plan"]["order"][1]).iter().rev().cloned().collect();
                let o1: Vec<V> = arr(&c["plan"]["order"][0]).iter().rev().cloned().collect();
                c["plan"]["order"] = json!([o0, o1]);
                if c.get("pins").is_some() {
                    c["pins"] = json!([]);
                }
            }
        }
    };

    let active = id(&s["active_dispatch"]);
    let mut dispatch_id_map: std::collections::HashMap<String, String> = Default::default();
    if let Some(dispatches) = s["dispatches"].as_array_mut() {
        for d in dispatches {
            let old_id = txt(&d["id"]);
            let fresh_id = new_id();
            dispatch_id_map.insert(old_id, fresh_id.clone());
            d["id"] = json!(fresh_id);
            d["edges"] = reverse_edges(&d["edges"]);
            reverse_choices(&mut d["choices"]);
        }
    }
    if let Some(vl) = s.get_mut("venue_layout").and_then(V::as_object_mut) {
        let next_mode = if vl.get("mode").and_then(V::as_str) == Some("return") {
            "outbound"
        } else {
            "return"
        };
        vl.insert("mode".into(), json!(next_mode));
        let mut min_p = i64::MAX;
        let mut max_p = i64::MIN;
        for key in ["zones", "items"] {
            for entry in arr(vl.get(key).unwrap_or(&V::Null)) {
                let p = n(&entry["priority"]);
                if p > 0 {
                    min_p = min_p.min(p);
                    max_p = max_p.max(p);
                }
            }
        }
        for key in ["zones", "items"] {
            if let Some(list) = vl.get_mut(key).and_then(V::as_array_mut) {
                for entry in list {
                    let old_d = txt(&entry["dispatch_id"]);
                    if let Some(mapped) = dispatch_id_map.get(&old_d) {
                        entry["dispatch_id"] = json!(mapped);
                    }
                    let p = n(&entry["priority"]);
                    if p > 0 && min_p <= max_p {
                        entry["priority"] = json!(
                            (max_p - p + min_p).clamp(1, if key == "items" { 300 } else { 99 })
                        );
                    }
                }
            }
        }
    }
    load_dispatch(&mut s, active)?;
    valid(s)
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
/// Persisted snapshots must agree with their duplicated edit buffer. Reports are always rebuilt.
pub fn import_snapshot(s: V) -> R<V> {
    if let Some(d) = s["dispatches"].get(id(&s["active_dispatch"])) {
        let top = dispatch_from_top(&s, t(&d["label"]));
        need(
            ["vehicle", "entry", "extra", "edges"]
                .iter()
                .all(|k| d[*k] == top[*k])
                && d["q"]
                    .as_object()
                    .is_some_and(|map| map.keys().all(|k| top["q"].get(k).is_some()))
                && arr(&s["units"]).iter().all(|u| {
                    let q = d["q"].get(t(&u["id"]));
                    q.map_or(u["q"] == 0, |v| v == &u["q"])
                })
                && n(&d["selected"]) == n(&s["selected"])
                && arr(&d["choices"])
                    .iter()
                    .map(|c| &c["plan"])
                    .eq(arr(&s["choices"]).iter().map(|c| &c["plan"])),
            "選択号車と案件の配車情報が一致しません",
        )?;
    }
    valid(s)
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
    normalize_masters(&mut s)?;
    if s.get("case_id").is_none() {
        s["case_id"] = json!(new_id());
    }
    need(valid_id(&s["case_id"]), "案件ID不正")?;
    if s.get("dispatches").is_none() || s["dispatches"] == json!([]) {
        s["dispatches"] = json!([dispatch_from_top(&s, "1号車")]);
        s["dispatches"][0]["id"] = json!(new_id());
        s["active_dispatch"] = json!(0);
        if s.get("venue_layout").is_some() {
            s["venue_layout"] = default_venue_layout();
        }
    }
    let mut s = validate_dispatches(s)?;
    validate_venue_layout(&mut s)?;
    if let Some(needs) = s.get("festival_needs") {
        let needs = needs.as_object().ok_or("選出した機材数の形式が不正です")?;
        need(
            needs.len() <= 300
                && needs.iter().all(|(key, q)| {
                    arr(&s["units"])
                        .iter()
                        .any(|u| u["id"] == *key && range(q, 1, n(&u["stock"])))
                }),
            "選出した機材と在庫数を確認してください",
        )?;
    }
    for key in ["venue_pending", "select_trucks"] {
        need(
            s.get(key).is_none_or(V::is_boolean),
            "案件の確認状態が不正です",
        )?;
    }
    Ok(s)
}
fn validate_venue_layout(s: &mut V) -> R {
    if s.get("venue_layout").is_none() || s["venue_layout"].is_null() {
        s["venue_layout"] = default_venue_layout();
    }
    need(
        s["venue_layout"].is_object(),
        "会場見取り図の形式が不正です",
    )?;
    let vl = s["venue_layout"].as_object_mut().unwrap();
    if vl.get("mode").is_none() {
        vl.insert("mode".into(), json!("outbound"));
    }
    if vl.get("width_m").is_none() {
        vl.insert("width_m".into(), json!(30));
    }
    if vl.get("depth_m").is_none() {
        vl.insert("depth_m".into(), json!(20));
    }
    if vl.get("bg_image").is_none() {
        vl.insert("bg_image".into(), json!(""));
    }
    if vl.get("bg_opacity").is_none() {
        vl.insert("bg_opacity".into(), json!(45));
    }
    if vl.get("zones").is_none() {
        vl.insert("zones".into(), json!([]));
    }
    if vl.get("items").is_none() {
        vl.insert("items".into(), json!([]));
    }
    let vl = &s["venue_layout"];
    need(
        matches!(t(&vl["mode"]), "outbound" | "return")
            && range(&vl["width_m"], 1, 500)
            && range(&vl["depth_m"], 1, 500)
            && vl["bg_image"].is_string()
            && valid_bg_image(t(&vl["bg_image"]))
            && range(&vl["bg_opacity"], 0, 100)
            && vl["zones"].is_array()
            && vl["items"].is_array()
            && arr(&vl["zones"]).len() <= 40
            && arr(&vl["items"]).len() <= 300,
        "会場見取り図の設定または背景画像を確認してください",
    )?;
    let dispatch_ids: HashSet<String> = arr(&s["dispatches"])
        .iter()
        .map(|d| txt(&d["id"]))
        .collect();
    let unit_stock: std::collections::HashMap<String, i64> = arr(&s["units"])
        .iter()
        .map(|u| (txt(&u["id"]), n(&u["stock"])))
        .collect();
    let mut zone_ids = HashSet::new();
    for z in arr(&vl["zones"]) {
        let zid = t(&z["id"]);
        let kind = t(&z["kind"]);
        let did = t(&z["dispatch_id"]);
        let x = n(&z["x"]);
        let y = n(&z["y"]);
        let w = n(&z["w"]);
        let h = n(&z["h"]);
        need(
            z.is_object()
                && !zid.is_empty()
                && zid.encode_utf16().count() <= 40
                && zone_ids.insert(zid.to_string())
                && z["name"].is_string()
                && t(&z["name"]).encode_utf16().count() <= 60
                && matches!(
                    kind,
                    "stage" | "audience" | "foh" | "monitor" | "power" | "dock" | "custom"
                )
                && range(&z["x"], 0, 980)
                && range(&z["y"], 0, 980)
                && range(&z["w"], 20, 1000)
                && range(&z["h"], 20, 1000)
                && x + w <= 1000
                && y + h <= 1000
                && range(&z["priority"], 0, 99)
                && z["dispatch_id"].is_string()
                && (did.is_empty() || dispatch_ids.contains(did))
                && z["color"].is_string()
                && valid_hex_color(t(&z["color"])),
            "会場ゾーンの定義が不正です",
        )?;
    }
    let mut item_ids = HashSet::new();
    let mut used_stock: std::collections::HashMap<String, i64> = Default::default();
    let mut used_per_dispatch: std::collections::HashMap<String, i64> = Default::default();
    for it in arr(&vl["items"]) {
        let iid = t(&it["id"]);
        let uid = t(&it["unit_id"]);
        let zid = t(&it["zone_id"]);
        let did = t(&it["dispatch_id"]);
        let qty = n(&it["qty"]);
        need(
            it.is_object()
                && !iid.is_empty()
                && iid.encode_utf16().count() <= 40
                && item_ids.insert(iid.to_string())
                && unit_stock.contains_key(uid)
                && range(&it["qty"], 1, 300)
                && range(&it["x"], 0, 1000)
                && range(&it["y"], 0, 1000)
                && it["zone_id"].is_string()
                && (zid.is_empty() || zone_ids.contains(zid))
                && dispatch_ids.contains(did)
                && range(&it["priority"], 0, 300)
                && it["note"].is_string()
                && t(&it["note"]).encode_utf16().count() <= 120,
            "見取り図の機材配置データが不正です",
        )?;
        let u_total = used_stock.entry(uid.to_string()).or_insert(0);
        *u_total += qty;
        need(
            *u_total <= unit_stock[uid],
            &format!("{uid} の見取り図配置合計が保有在庫を超えています"),
        )?;
        let d_total = used_per_dispatch.entry(did.to_string()).or_insert(0);
        *d_total += qty;
        need(*d_total <= 300, "1台あたり見取り図配置は上限300点です")?;
    }
    Ok(())
}

fn normalize_masters(s: &mut V) -> R {
    if let Some(list) = s["trucks"].as_array_mut() {
        for v in list {
            need(v.is_object(), "車両データ不正")?;
            if v.get("fleet_count").is_none() {
                v["fleet_count"] = json!(1);
            }
            if v.get("plate").is_none() {
                v["plate"] = json!("");
            }
            if v.get("plates").is_none() {
                v["plates"] = if t(&v["plate"]).trim().is_empty() {
                    json!([])
                } else {
                    json!([v["plate"]])
                };
            }
        }
    }
    if let Some(list) = s["units"].as_array_mut() {
        for u in list {
            need(u.is_object(), "機材データ不正")?;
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
    Ok(())
}
pub fn catalog(s: &V) -> V {
    let mut c = json!({"schema":"loadform-catalog-v1", "trucks":s["trucks"], "units":s["units"]});
    for u in c["units"].as_array_mut().unwrap() {
        u["q"] = json!(0);
        u["rank"] = json!([1, n(&u["group"]).min(9999)]);
        u["mode"] = json!(["自由", "優先"]);
    }
    c
}
pub fn load_catalog(mut c: V) -> R<V> {
    need(
        c["schema"] == "loadform-catalog-v1" && safe(&c, 0),
        "保有マスターの形式が不正です",
    )?;
    normalize_masters(&mut c)?;
    Ok(catalog(&c))
}
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct CatalogMeta {
    pub edition: u32,
    pub updated_at: String,
    pub device_id: String,
    pub device_name: String,
    pub lineage_id: String,
    pub content_hash: String,
    pub ancestors: Vec<String>,
}
pub fn catalog_fingerprint(c: &V) -> String {
    let canonical = catalog(c).to_string();
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in canonical.as_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}
pub fn extract_catalog_meta(raw: &V, base: &V) -> CatalogMeta {
    let edition = raw
        .get("edition")
        .map(n)
        .filter(|&e| (1..=u32::MAX as i64).contains(&e))
        .unwrap_or(1) as u32;
    let hash = catalog_fingerprint(base);
    let ancestors = arr(&raw["ancestors"])
        .iter()
        .filter_map(|v| v.as_str())
        .filter(|s| s.len() <= 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .take(64)
        .map(str::to_owned)
        .collect();
    CatalogMeta {
        edition,
        updated_at: txt(&raw["updated_at"]),
        device_id: txt(&raw["device_id"]),
        device_name: txt(&raw["device_name"]),
        lineage_id: txt(&raw["lineage_id"]),
        content_hash: hash,
        ancestors,
    }
}
pub fn attach_catalog_meta(base: &V, meta: &CatalogMeta) -> V {
    let mut rec = catalog(base);
    rec["edition"] = json!(meta.edition);
    if !meta.updated_at.is_empty() {
        rec["updated_at"] = json!(meta.updated_at);
    }
    if !meta.device_id.is_empty() {
        rec["device_id"] = json!(meta.device_id);
    }
    if !meta.device_name.is_empty() {
        rec["device_name"] = json!(meta.device_name);
    }
    if !meta.lineage_id.is_empty() {
        rec["lineage_id"] = json!(meta.lineage_id);
    }
    rec["content_hash"] = json!(catalog_fingerprint(base));
    if !meta.ancestors.is_empty() {
        let kept: Vec<&String> = meta
            .ancestors
            .iter()
            .rev()
            .take(64)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        rec["ancestors"] = json!(kept);
    }
    rec
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CatalogRelation {
    Initial,
    Identical,
    FastForward,
    Behind,
    Conflict,
}
pub fn classify_catalog_transfer(
    local: Option<(&V, &CatalogMeta)>,
    incoming: &V,
    incoming_meta: &CatalogMeta,
) -> CatalogRelation {
    let Some((loc, loc_meta)) = local else {
        return CatalogRelation::Initial;
    };
    let lh = catalog_fingerprint(loc);
    let ih = catalog_fingerprint(incoming);
    if lh == ih {
        return CatalogRelation::Identical;
    }
    if incoming_meta.ancestors.iter().any(|h| h == &lh) {
        return CatalogRelation::FastForward;
    }
    if loc_meta.ancestors.iter().any(|h| h == &ih) {
        return CatalogRelation::Behind;
    }
    CatalogRelation::Conflict
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogDiffRow {
    pub kind: &'static str,
    pub id: String,
    pub name: String,
    pub local_summary: String,
    pub incoming_summary: String,
}
fn unit_summary(u: &V) -> String {
    format!(
        "保有 {} 点・{}×{}×{} mm・{} kg",
        n(&u["stock"]),
        n(&u["w"]),
        n(&u["d"]),
        n(&u["h"]),
        kg(n(&u["g"]))
    )
}
fn truck_summary(tr: &V) -> String {
    let plates: Vec<&str> = registered(tr).collect();
    let plate_str = if plates.is_empty() {
        "車番未登録".into()
    } else {
        plates.join("／")
    };
    format!(
        "保管 {} 台・{}・最大 {} kg",
        n(&tr["fleet_count"]),
        plate_str,
        kg(n(&tr["max"]))
    )
}
pub fn diff_catalogs(local: &V, incoming: &V) -> Vec<CatalogDiffRow> {
    let mut rows = vec![];
    for (kind, key) in [("unit", "units"), ("truck", "trucks")] {
        let loc_list = arr(&local[key]);
        let inc_list = arr(&incoming[key]);
        let mut seen = HashSet::new();
        for item in loc_list.iter().chain(inc_list.iter()) {
            let id_str = txt(&item["id"]);
            if !seen.insert(id_str.clone()) {
                continue;
            }
            let a = loc_list.iter().find(|x| t(&x["id"]) == id_str);
            let b = inc_list.iter().find(|x| t(&x["id"]) == id_str);
            if a == b {
                continue;
            }
            let name = b
                .or(a)
                .map(|x| txt(&x["name"]))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| id_str.clone());
            let summarize = |opt: Option<&V>| match opt {
                None => "未登録".to_string(),
                Some(v) => {
                    if kind == "unit" {
                        unit_summary(v)
                    } else {
                        truck_summary(v)
                    }
                }
            };
            rows.push(CatalogDiffRow {
                kind,
                id: id_str,
                name,
                local_summary: summarize(a),
                incoming_summary: summarize(b),
            });
        }
    }
    rows
}
pub fn merge_catalog_choices(
    local: &V,
    incoming: &V,
    pick_incoming: &HashSet<(String, String)>,
) -> R<V> {
    let mut merged = json!({"schema": "loadform-catalog-v1", "trucks": [], "units": []});
    for (kind, key) in [("unit", "units"), ("truck", "trucks")] {
        let loc_list = arr(&local[key]);
        let inc_list = arr(&incoming[key]);
        let mut seen = HashSet::new();
        let mut out = vec![];
        for item in loc_list.iter().chain(inc_list.iter()) {
            let id_str = txt(&item["id"]);
            if !seen.insert(id_str.clone()) {
                continue;
            }
            let a = loc_list.iter().find(|x| t(&x["id"]) == id_str);
            let b = inc_list.iter().find(|x| t(&x["id"]) == id_str);
            let chosen = if pick_incoming.contains(&(kind.to_string(), id_str)) {
                b
            } else {
                a
            };
            if let Some(v) = chosen {
                out.push(v.clone());
            }
        }
        merged[key] = json!(out);
    }
    let validated = load_catalog(merged)?;
    let mut seen_plates = HashSet::new();
    for tr in arr(&validated["trucks"]) {
        for p in registered(tr) {
            need(
                seen_plates.insert(plate_key(p)),
                &format!("車番 {p} が重複しています。どちらの車両を採用するか見直してください"),
            )?;
        }
    }
    Ok(validated)
}
pub fn incorporate(mut s: V, c: V) -> R<V> {
    sync_active_dispatch(&mut s);
    let mut next = c["units"].clone();
    for u in arr(&s["units"]) {
        let uid = t(&u["id"]);
        let required = used_total(&s, u).max(n(&s["festival_needs"][uid]));
        let available = arr(&next)
            .iter()
            .find(|v| v["id"] == uid)
            .map(|v| n(&v["stock"]))
            .unwrap_or(0);
        need(required<=available,&format!("{} の使用・選出数 {required} 点に対し、元表の在庫は {available} 点です。案件を変更せず取り込みを中止しました",t(&u["name"])))?;
    }
    for u in next.as_array_mut().unwrap() {
        if let Some(old) = arr(&s["units"]).iter().find(|v| v["id"] == u["id"]) {
            for k in ["q", "rank", "mode", "zone"] {
                if let Some(value) = old.get(k) {
                    u[k] = value.clone();
                }
            }
        }
    }
    // Keep the case's item order: every placement refers to its expanded index.
    next.as_array_mut().unwrap().sort_by_key(|u| {
        arr(&s["units"])
            .iter()
            .position(|v| v["id"] == u["id"])
            .unwrap_or(usize::MAX)
    });
    let mut removed = Vec::new();
    for u in arr(&s["units"]) {
        if !arr(&next).iter().any(|v| v["id"] == u["id"]) {
            need(
                used_total(&s, u) == 0,
                "使用中の機材が保有マスターにありません",
            )?;
            removed.push(txt(&u["id"]));
        }
    }
    for d in s["dispatches"].as_array_mut().unwrap() {
        for key in &removed {
            d["q"].as_object_mut().unwrap().remove(key);
        }
    }
    if let Some(items) = s
        .get_mut("venue_layout")
        .and_then(|vl| vl.get_mut("items"))
        .and_then(V::as_array_mut)
    {
        items.retain(|it| !removed.iter().any(|k| k == t(&it["unit_id"])));
    }
    s["units"] = next;
    let mut vehicles = c["trucks"].clone();
    for d in selected_dispatches(&s) {
        let vehicle = t(&d["vehicle"]);
        let old = truck_by_id(&s, vehicle);
        if let Some(new) = arr(&vehicles).iter().find(|v| v["id"] == vehicle) {
            need(
                old["temp_vehicle"] != true || old == new,
                "一時車両と元表の車両IDが重複しています",
            )?;
        } else {
            // A removed model or case-only rental must remain available to this dispatch.
            vehicles.as_array_mut().unwrap().push(old.clone());
        }
    }
    s["trucks"] = vehicles;
    valid(s)
}
fn validate_dispatches(mut s: V) -> R<V> {
    let len = arr(&s["dispatches"]).len();
    need(
        (1..=10).contains(&len) && range(&s["active_dispatch"], 0, len as i64 - 1),
        "配車は1〜10台、選択中の号車を確認してください",
    )?;
    let active = id(&s["active_dispatch"]);
    let mut ids = HashSet::new();
    for d in s["dispatches"].as_array_mut().unwrap() {
        need(
            d.is_object() && d["label"].is_string(),
            "号車の形式が不正です",
        )?;
        need(
            d.get("plate").is_none_or(valid_plate)
                && d.get("role")
                    .is_none_or(|x| x.is_string() && t(x).encode_utf16().count() <= 60)
                && d.get("zone_note")
                    .is_none_or(|x| x.is_string() && t(x).encode_utf16().count() <= 80)
                && d.get("assignee")
                    .is_none_or(|x| x.is_string() && t(x).encode_utf16().count() <= 60)
                && d.get("plate_pending").is_none_or(V::is_boolean)
                && d.get("temp_vehicle").is_none_or(V::is_boolean),
            "号車の車番・役割・担当者を確認してください",
        )?;
        if d.get("id").is_none() {
            d["id"] = json!(new_id());
        }
        need(
            valid_id(&d["id"]) && ids.insert(txt(&d["id"])),
            "号車ID不正または重複",
        )?;
    }
    // The top level is the editing buffer for the active truck only.
    sync_active_dispatch(&mut s);
    let mut plates = HashSet::new();
    for i in 0..len {
        let d = &s["dispatches"][i];
        let p = dispatch_plate(&s, d).to_owned();
        need(
            p.is_empty() || plates.insert(plate_key(&p)),
            "当日車番が他の号車と重複しています",
        )?;
        s["dispatches"][i]["plate"] = json!(p);
    }
    let mut remaining: std::collections::HashMap<_, _> = arr(&s["units"])
        .iter()
        .map(|u| (txt(&u["id"]), n(&u["stock"])))
        .collect();
    for i in 0..len {
        let d = &s["dispatches"][i];
        let quantities = d["q"].as_object().ok_or("号車の機材数が不正です")?;
        for (key, q) in quantities {
            let left = remaining.get_mut(key).ok_or("未登録の機材IDです")?;
            need(range(q, 0, 300), "号車の機材数は0〜300です")?;
            *left -= n(q);
            need(
                *left >= 0,
                &format!("{key} の全号車合計が倉庫在庫を超えています"),
            )?;
        }
        load_dispatch(&mut s, i)?;
        validate_plan(&mut s).map_err(|err| format!("{}号車：{err}", i + 1))?;
        sync_active_dispatch(&mut s);
    }
    load_dispatch(&mut s, active)?;
    s["notice"] = json!(NOTICE);
    Ok(s)
}
fn valid_id(v: &V) -> bool {
    t(v).len() == 32
        && t(v)
            .bytes()
            .all(|x| x.is_ascii_hexdigit() && !x.is_ascii_uppercase())
}
fn validate_plan(s: &mut V) -> R {
    need(
        range(&s["extra"], 0, 1000000000)
            && matches!(t(&s["entry"]), "後方" | "左側" | "右側" | "側面"),
        "搬入口・補助具の値を確認してください",
    )?;
    let count = arr(&s["units"]).iter().map(|u| n(&u["q"])).sum::<i64>();
    need(count <= 300 && !truck(s).is_null(), "上限300点・車両必須")?;
    if matches!(t(&s["entry"]), "左側" | "右側") {
        need(
            side(truck(s), t(&s["entry"])).is_some(),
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
        audit(s, c)?;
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
    if s["selected"].is_null() {
        s["selected"] = json!(0);
    }
    need(
        range(
            &s["selected"],
            0,
            arr(&s["choices"]).len().saturating_sub(1) as i64,
        ),
        "配置候補の選択が不正です",
    )?;
    if count > 0
        && arr(&s["choices"]).is_empty()
        && arr(&s["edges"]).iter().any(|a| !arr(a).is_empty())
    {
        let mut j = job(s);
        j["plan"] = json!({"boxes":[],"order":[[],[]]});
        solve(&j)?;
    }
    Ok(())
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
    fn inventory_and_inactive_dispatches_are_validated_on_load() {
        let s = import_snapshot(parse(SAMPLE).unwrap()).unwrap();
        let mut low = s.clone();
        low["units"][4]["stock"] = json!(5);
        assert!(valid(low).is_err());
        for (k, v) in [
            ("vehicle", json!("missing")),
            ("q", json!({"SP":-1})),
            ("q", json!({"unknown":1})),
            ("id", s["dispatches"][0]["id"].clone()),
            ("selected", json!(9)),
        ] {
            let mut bad = s.clone();
            bad["dispatches"][1][k] = v;
            assert!(valid(bad).is_err(), "{k}");
        }
        let mut too_many = s.clone();
        too_many["units"][0]["stock"] = json!(500);
        too_many["dispatches"][1]["q"]["SP"] = json!(300);
        too_many["dispatches"][1]["choices"] = json!([]);
        assert!(valid(too_many).is_err());
        let mut forged = s.clone();
        forged["dispatches"][0]["q"]["SP"] = json!(3);
        assert!(import_snapshot(forged).is_err());
        let mut stale = s;
        stale["spacing"] = json!(1000);
        assert_eq!(
            valid(stale).unwrap()["dispatches"][1]["choices"][0]["report"]["hard"],
            false
        );
    }
    #[test]
    fn overflow_conserves_each_item_for_existing_and_new_trucks() {
        fn totals(s: &V) -> Vec<i64> {
            arr(&s["units"])
                .iter()
                .map(|u| {
                    arr(&s["dispatches"])
                        .iter()
                        .map(|d| n(&d["q"][t(&u["id"])]))
                        .sum()
                })
                .collect()
        }
        for source in [0, 1] {
            let mut s = valid(parse(SAMPLE).unwrap()).unwrap();
            let before = totals(&s);
            switch_dispatch(&mut s, source).unwrap();
            let plan = &mut s["choices"][0]["plan"];
            plan["boxes"]
                .as_array_mut()
                .unwrap()
                .retain(|b| b["i"] != 0);
            for ph in 0..2 {
                plan["order"][ph]
                    .as_array_mut()
                    .unwrap()
                    .retain(|i| *i != 0);
            }
            let mut s = valid(s).unwrap();
            assert_eq!(move_overflow_to_next_dispatch(&mut s), Ok(1));
            let s = valid(s).unwrap();
            assert_eq!(s["active_dispatch"], source + 1);
            assert_eq!(totals(&s), before);
        }
    }
    #[test]
    fn legacy_snapshots_migrate_and_ids_survive_switching() {
        let mut s = parse(SAMPLE).unwrap();
        s.as_object_mut().unwrap().remove("dispatches");
        let mut s = import_snapshot(s).unwrap();
        let one = dispatch_id(&s).to_string();
        add_dispatch(&mut s).unwrap();
        let two = dispatch_id(&s).to_string();
        assert_ne!(one, two);
        switch_dispatch(&mut s, 0).unwrap();
        assert_eq!(dispatch_id(&s), one);
        remove_dispatch(&mut s, 0).unwrap();
        assert_eq!(dispatch_id(&s), two);
    }
    #[test]
    fn removal_preserves_the_remaining_assignment_and_catalog_import_keeps_used_models() {
        let mut s = valid(parse(SAMPLE).unwrap()).unwrap();
        let remaining = s["dispatches"][1].clone();
        s["dispatches"][1]["role"] = json!("照明");
        s["dispatches"][1]["zone_note"] = json!("下手");
        s["dispatches"][1]["assignee"] = json!("担当B");
        remove_dispatch(&mut s, 0).unwrap();
        let mut base = catalog(&s);
        base["trucks"]
            .as_array_mut()
            .unwrap()
            .retain(|v| v["id"] != remaining["vehicle"]);
        let merged = incorporate(s, base).unwrap();
        let d = &merged["dispatches"][0];
        assert!(t(&d["label"]).starts_with("1号車"));
        for key in ["id", "plate", "vehicle", "q"] {
            assert_eq!(d[key], remaining[key]);
        }
        assert_eq!(d["role"], "照明");
        assert_eq!(d["zone_note"], "下手");
        assert_eq!(d["assignee"], "担当B");
    }
    #[test]
    fn catalog_migrates_and_merges_without_reassigning_boxes() {
        let mut legacy = parse(SAMPLE).unwrap();
        for tr in legacy["trucks"].as_array_mut().unwrap() {
            tr.as_object_mut().unwrap().remove("fleet_count");
            tr.as_object_mut().unwrap().remove("plates");
        }
        for d in legacy["dispatches"].as_array_mut().unwrap() {
            d.as_object_mut().unwrap().remove("plate");
        }
        let s = import_snapshot(legacy).unwrap();
        assert_eq!(truck(&s)["fleet_count"], 1);
        assert_eq!(truck(&s)["plates"], json!(["品川 100 あ 10-01"]));
        assert_eq!(active_plate(&s), "品川 100 あ 10-01");
        assert_eq!(valid(s.clone()).unwrap(), s);
        let mut c = load_catalog(catalog(&s)).unwrap();
        assert!(arr(&c["units"]).iter().all(|u| u["q"] == 0));
        assert!(c.get("dispatches").is_none());
        assert_eq!(load_catalog(c.clone()).unwrap(), c);
        c["units"][4]["stock"] = json!(5);
        assert!(incorporate(s.clone(), c.clone()).is_err());
        c["units"][4]["stock"] = json!(6);
        c["units"].as_array_mut().unwrap().reverse();
        let merged = incorporate(s.clone(), c).unwrap();
        assert_eq!(merged["units"][4]["stock"], 6);
        assert_eq!(merged["dispatches"], s["dispatches"]);
        for (k, v) in [
            ("fleet_count", json!(0)),
            ("fleet_count", json!(101)),
            ("plates", json!(vec!["X"; 101])),
            ("plates", json!([1])),
            ("plates", json!(["あ".repeat(41)])),
        ] {
            let mut bad = catalog(&s);
            bad["trucks"][0][k] = v;
            assert!(load_catalog(bad).is_err());
        }
    }
    #[test]
    fn dispatch_numbers_survive_switches_and_reject_duplicates() {
        let mut s = valid(parse(SAMPLE).unwrap()).unwrap();
        s["trucks"][0]["plate"] = json!("");
        s["dispatches"][0]["plate"] = json!("");
        assert_eq!(active_plate(&s), "品川 100 あ 10-01");
        s["dispatches"][0]["plate"] = json!("代車 01");
        switch_dispatch(&mut s, 1).unwrap();
        s["dispatches"][1]["plate"] = json!("代車　01");
        assert!(valid(s.clone()).is_err());
        s["dispatches"][1]["plate"] = json!("x".repeat(41));
        assert!(valid(s.clone()).is_err());
        s["dispatches"][1]["plate"] = json!("代車 02");
        let mut s = valid(s).unwrap();
        switch_dispatch(&mut s, 0).unwrap();
        assert_eq!(active_plate(&s), "代車 01");
        assert_eq!(valid(s.clone()).unwrap(), s);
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
    #[test]
    fn return_trip_reverses_orders_and_passes_audit() {
        let mut s = valid(parse(SAMPLE).unwrap()).unwrap();
        // Add an explicit unloading dependency edge matching the existing valid plan.
        let out_o1 = arr(&s["choices"][0]["plan"]["order"][1]).to_vec();
        let out_o0 = arr(&s["choices"][0]["plan"]["order"][0]).to_vec();
        let a = units(&s);
        let first_id = txt(&a[id(&out_o1[0])]["id"]);
        let last_id = txt(&a[id(out_o1.last().unwrap())]["id"]);
        if first_id != last_id {
            s["edges"][1] = json!([[first_id, last_id]]);
            s = valid(s).unwrap();
        }
        let ret = make_return_trip(&s).unwrap();
        assert_eq!(ret["version"], 1);
        assert_ne!(ret["case_id"], s["case_id"]);
        assert!(t(&ret["name"]).ends_with("（撤収便）"));
        assert_ne!(ret["dispatches"][0]["id"], s["dispatches"][0]["id"]);
        assert_ne!(ret["dispatches"][1]["id"], s["dispatches"][1]["id"]);
        // Both dispatches preserve boxes and pass independent audit under reversed loading/unloading.
        for i in 0..arr(&ret["dispatches"]).len() {
            let d = &ret["dispatches"][i];
            let c = &d["choices"][id(&d["selected"])];
            assert_eq!(c["report"]["hard"], true);
            assert_eq!(arr(&c["report"]["missing"]).len(), 0);
            assert_eq!(
                c["plan"]["boxes"],
                s["dispatches"][i]["choices"][id(&s["dispatches"][i]["selected"])]["plan"]["boxes"]
            );
        }
        let ret_o0: Vec<V> = arr(&ret["choices"][0]["plan"]["order"][0]).to_vec();
        let ret_o1: Vec<V> = arr(&ret["choices"][0]["plan"]["order"][1]).to_vec();
        assert_eq!(ret_o0, out_o1.iter().rev().cloned().collect::<Vec<_>>());
        assert_eq!(ret_o1, out_o0.iter().rev().cloned().collect::<Vec<_>>());
        if first_id != last_id {
            assert_eq!(ret["edges"][0], json!([[last_id, first_id]]));
        }
        // Round-trip toggle switches label back to outbound and keeps validity.
        let back = make_return_trip(&ret).unwrap();
        assert!(t(&back["name"]).ends_with("（往路）"));
        assert_eq!(back["choices"][0]["plan"]["order"][0], json!(out_o0));
        assert_eq!(back["choices"][0]["plan"]["order"][1], json!(out_o1));
    }
    #[test]
    fn venue_layout_sync_security_and_return_trip() {
        let mut s = valid(parse(SAMPLE).unwrap()).unwrap();
        populate_venue_from_dispatches(&mut s).unwrap();
        let mut s = valid(s).unwrap();
        assert!(!arr(&s["venue_layout"]["zones"]).is_empty());
        assert!(!arr(&s["venue_layout"]["items"]).is_empty());
        // Syncing unchanged placements preserves existing 3D choices on every dispatch.
        let changed = sync_venue_to_dispatches(&mut s).unwrap();
        assert!(changed.is_empty());
        assert!(!arr(&s["dispatches"][0]["choices"]).is_empty());
        assert!(!arr(&s["dispatches"][1]["choices"]).is_empty());
        // Adding 1 item to dispatch 0 on venue layout updates only dispatch 0 and keeps dispatch 1 choices intact.
        let d0 = txt(&s["dispatches"][0]["id"]);
        let z0 = txt(&s["venue_layout"]["zones"][0]["id"]);
        s["venue_layout"]["items"]
            .as_array_mut()
            .unwrap()
            .push(json!({
                "id": new_id(),
                "unit_id": "SP",
                "qty": 1,
                "x": 220,
                "y": 140,
                "zone_id": z0,
                "dispatch_id": d0,
                "priority": 1,
                "note": "追加テスト"
            }));
        let changed = sync_venue_to_dispatches(&mut s).unwrap();
        assert_eq!(changed, vec![0]);
        let s = valid(s).unwrap();
        assert_eq!(s["dispatches"][0]["q"]["SP"], 5);
        assert!(arr(&s["dispatches"][0]["choices"]).is_empty());
        assert!(!arr(&s["dispatches"][1]["choices"]).is_empty());
        // Background image security: reject SVG & external URL, allow valid JPEG base64.
        let mut bad_svg = s.clone();
        bad_svg["venue_layout"]["bg_image"] = json!("data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=");
        assert!(valid(bad_svg).is_err());
        let mut bad_url = s.clone();
        bad_url["venue_layout"]["bg_image"] = json!("https://example.com/map.jpg");
        assert!(valid(bad_url).is_err());
        let mut good_jpg = s.clone();
        good_jpg["venue_layout"]["bg_image"] = json!("data:image/jpeg;base64,/9j/4AAQSkZJRg==");
        assert!(valid(good_jpg).is_ok());
        // Return trip remaps dispatch IDs and toggles mode + priority cleanly.
        let ret = make_return_trip(&s).unwrap();
        assert_eq!(ret["venue_layout"]["mode"], "return");
        let ret_d0 = txt(&ret["dispatches"][0]["id"]);
        assert!(arr(&ret["venue_layout"]["items"])
            .iter()
            .any(|it| t(&it["dispatch_id"]) == ret_d0));
    }
    #[test]
    fn catalog_transfer_fast_forward_conflict_and_merge() {
        let s = valid(parse(SAMPLE).unwrap()).unwrap();
        let v1 = load_catalog(catalog(&s)).unwrap();
        let h1 = catalog_fingerprint(&v1);
        let m1 = CatalogMeta {
            edition: 1,
            updated_at: "2026-12-22T10:00:00+09:00".into(),
            device_id: "pc01".into(),
            device_name: "事務所PC".into(),
            lineage_id: "lin01".into(),
            content_hash: h1.clone(),
            ancestors: vec![],
        };
        assert_eq!(
            classify_catalog_transfer(None, &v1, &m1),
            CatalogRelation::Initial
        );
        assert_eq!(
            classify_catalog_transfer(Some((&v1, &m1)), &v1, &m1),
            CatalogRelation::Identical
        );
        // iPad advances v1 -> v2 (fast-forward on PC)
        let mut v2_ipad = v1.clone();
        v2_ipad["units"][0]["stock"] = json!(15);
        let h2_ipad = catalog_fingerprint(&v2_ipad);
        let m2_ipad = CatalogMeta {
            edition: 2,
            updated_at: "2026-12-22T11:00:00+09:00".into(),
            device_id: "ipad01".into(),
            device_name: "指揮者iPad".into(),
            lineage_id: "lin01".into(),
            content_hash: h2_ipad.clone(),
            ancestors: vec![h1.clone()],
        };
        assert_eq!(
            classify_catalog_transfer(Some((&v1, &m1)), &v2_ipad, &m2_ipad),
            CatalogRelation::FastForward
        );
        assert_eq!(
            classify_catalog_transfer(Some((&v2_ipad, &m2_ipad)), &v1, &m1),
            CatalogRelation::Behind
        );
        // PC ALSO edits v1 -> v2_pc separately -> CONFLICT!
        let mut v2_pc = v1.clone();
        v2_pc["units"][2]["stock"] = json!(18);
        let h2_pc = catalog_fingerprint(&v2_pc);
        let m2_pc = CatalogMeta {
            edition: 2,
            updated_at: "2026-12-22T11:05:00+09:00".into(),
            device_id: "pc01".into(),
            device_name: "事務所PC".into(),
            lineage_id: "lin01".into(),
            content_hash: h2_pc.clone(),
            ancestors: vec![h1.clone()],
        };
        assert_eq!(
            classify_catalog_transfer(Some((&v2_pc, &m2_pc)), &v2_ipad, &m2_ipad),
            CatalogRelation::Conflict
        );
        let diffs = diff_catalogs(&v2_pc, &v2_ipad);
        assert_eq!(diffs.len(), 2);
        // Pick iPad's SP (15) while keeping PC's AMP (18)
        let mut picks = HashSet::new();
        picks.insert(("unit".into(), "SP".into()));
        let merged = merge_catalog_choices(&v2_pc, &v2_ipad, &picks).unwrap();
        assert_eq!(merged["units"][0]["stock"], 15);
        assert_eq!(merged["units"][2]["stock"], 18);
        // Round-trip metadata attachment keeps load_catalog happy
        let packed = attach_catalog_meta(&merged, &m2_pc);
        let loaded = load_catalog(packed.clone()).unwrap();
        assert_eq!(loaded, merged);
        let meta_back = extract_catalog_meta(&packed, &loaded);
        assert_eq!(meta_back.device_name, "事務所PC");
        assert_eq!(meta_back.ancestors, vec![h1]);
    }

    #[test]
    fn van_vehicle_metadata_compatibility_and_dispatch_order_pending_rental() {
        // Legacy truck without vehicle_kind stays "未設定" and never mutates snapshot identity
        let base = valid(parse(SAMPLE).unwrap()).unwrap();
        assert_eq!(vehicle_kind(&base["trucks"][0]), "未設定");
        assert!(!is_van_like(&base["trucks"][0]));

        // Van with rear_door, floor_h, side doors, obstacle_meta (known + unknown h), plate_records
        let mut van = json!({
            "id": "VAN01",
            "name": "ハイエース標準",
            "type": "VAN",
            "vehicle_kind": "バン",
            "rear_door": "跳ね上げ",
            "floor_h": 620,
            "ceiling_note": "リアクーラー張り出しあり",
            "dim_note": "内張り間実測",
            "payload_note": "運転手2名＋満タンで実質850kg目安",
            "preset_used": true,
            "plate": "品川 400 あ 11-11",
            "fleet_count": 2,
            "plates": ["品川 400 あ 11-11", "品川 400 あ 22-22"],
            "plate_records": [
                {"plate": "品川 400 あ 11-11", "ownership": "自社", "depot": "本社倉庫", "note": ""},
                {"plate": "品川 400 あ 22-22", "ownership": "自社", "depot": "第2倉庫", "note": "スタッドレス"}
            ],
            "w": 1520,
            "d": 3000,
            "h": 1320,
            "left": 90,
            "door": 1340,
            "high": 1220,
            "max": 1000000,
            "blocks": [[0, 1750, 180, 700], [1340, 1750, 180, 700], [0, 0, 1520, 600]],
            "obstacle_meta": [
                {"name": "左タイヤハウス", "kind": "タイヤハウス", "h": 320, "stackable": true, "foldable": false},
                {"name": "右タイヤハウス", "kind": "タイヤハウス", "h": 320, "stackable": true, "foldable": false},
                {"name": "2列目座席", "kind": "座席", "h": null, "stackable": false, "foldable": true}
            ],
            "side": [["L", 350, 950, 1180], ["R", 350, 950, 1180]],
            "notes": "",
            "revision": 1,
            "evidence": "実測",
            "verified": "2026-12-22"
        });
        master_ok(&van, true).unwrap();
        assert_eq!(vehicle_kind(&van), "バン");
        assert!(is_van_like(&van));
        assert_eq!(entry_label(&van, "後方"), "後方（跳ね上げ）");
        assert_eq!(entry_label(&van, "左側"), "左側スライドドア");
        assert_eq!(obstacle_info(&van, 0).0, "左タイヤハウス");
        assert_eq!(obstacle_info(&van, 0).2, Some(320));
        assert_eq!(obstacle_info(&van, 2).2, None);

        // Add van to case + add pending-plate dispatch + add case-only rental + reorder dispatches
        let mut s = base.clone();
        s["trucks"].as_array_mut().unwrap().push(van.clone());
        let p_idx = add_pending_dispatch(&mut s, "VAN01", "楽器搬入", "佐藤", "ステージ下手").unwrap();
        assert_eq!(dispatch_plate(&s, &s["dispatches"][p_idx]), "");
        assert_eq!(dispatch_plate_display(&s, &s["dispatches"][p_idx]), "車番未定");
        assert_eq!(t(&s["dispatches"][p_idx]["role"]), "楽器搬入");

        van["id"] = json!("RENT01");
        van["name"] = json!("レンタカー ハイエース");
        let r_idx = add_rental_dispatch(&mut s, van, "練馬 400 わ 99-99", "照明補助", "鈴木", "FOH").unwrap();
        assert_eq!(dispatch_plate(&s, &s["dispatches"][r_idx]), "練馬 400 わ 99-99");
        assert_eq!(s["dispatches"][r_idx]["temp_vehicle"], true);

        // Reorder dispatch 3 -> 0 without swapping plates
        let before_plate = dispatch_plate(&s, &s["dispatches"][r_idx]).to_owned();
        move_dispatch(&mut s, r_idx, 0).unwrap();
        assert_eq!(dispatch_plate(&s, &s["dispatches"][0]), before_plate);
        let validated = valid(s).unwrap();
        assert_eq!(dispatch_plate(&validated, &validated["dispatches"][0]), before_plate);
        assert_eq!(t(&validated["dispatches"][0]["role"]), "照明補助");
    }
}
