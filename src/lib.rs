use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
mod check;
mod search;
type N = i64;
#[derive(Deserialize)]
struct Unit {
    id: String,
    w: N,
    d: N,
    h: N,
    g: N,
    q: N,
    stock: N,
    rot: Vec<N>,
    rank: [N; 2],
    mode: [String; 2],
    handles: Vec<Grip>,
    evidence: String,
}
#[derive(Deserialize)]
struct Grip {
    face: String,
    p: [N; 3],
    radius: N,
    reach: N,
    phase: String,
}
#[derive(Deserialize)]
struct Truck {
    w: N,
    d: N,
    h: N,
    left: N,
    door: N,
    high: N,
    max: N,
    blocks: Vec<[N; 4]>,
    #[serde(default)]
    side: Vec<Value>,
    evidence: String,
}
#[derive(Deserialize)]
struct Job {
    units: Vec<Unit>,
    truck: Truck,
    extra: N,
    gap: N,
    #[serde(default)]
    spacing: N,
    entry: String,
    edges: [Vec<[String; 2]>; 2],
    seed: u32,
    #[serde(default)]
    trial: u32,
    #[serde(default)]
    priority: Vec<BoxAt>,
    plan: Option<Plan>,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
struct BoxAt {
    i: usize,
    x: N,
    y: N,
    z: N,
    r: N,
}
#[derive(Default, Serialize, Deserialize)]
struct Plan {
    boxes: Vec<BoxAt>,
    order: [Vec<usize>; 2],
}
type Items<'a> = Vec<&'a Unit>;
fn before(j: &Job, a: &Unit, b: &Unit, k: usize) -> bool {
    (a.mode[k] == "厳守" && b.mode[k] == "厳守" && a.rank[k] < b.rank[k])
        || j.edges[k].iter().any(|[x, y]| *x == a.id && *y == b.id)
}
// Search coordinates run along the opening, then from the far wall toward it.
// Plans and audit evidence always use the vehicle's original X/Y coordinates.
#[derive(Clone, Copy, PartialEq)]
enum Direction {
    Rear,
    Left,
    Right,
}
struct Door {
    dir: Direction,
    start: N,
    span: N,
    high: N,
    depth: N,
}
impl Door {
    fn new(j: &Job) -> Result<Self, &'static str> {
        let t = &j.truck;
        let (dir, key) = match j.entry.as_str() {
            "左側" => (Direction::Left, "L"),
            "右側" => (Direction::Right, "R"),
            "後方" | "側面" => {
                return Ok(Self {
                    dir: Direction::Rear,
                    start: t.left,
                    span: t.door,
                    high: t.high,
                    depth: t.d,
                })
            }
            _ => return Err("搬入口の指定が不正です"),
        };
        let mut matches = t.side.iter().filter(|row| row[0] == key);
        let row = matches
            .next()
            .ok_or("選択した側の開口を車両詳細に登録してください")?;
        if matches.next().is_some() {
            return Err("開口は片側1か所までです");
        }
        let (Some(start), Some(span), Some(high)) =
            (row[1].as_i64(), row[2].as_i64(), row[3].as_i64())
        else {
            return Err("側面開口は整数 mm で指定してください");
        };
        if !(0..t.d).contains(&start)
            || !(1..=t.d - start).contains(&span)
            || !(1..=t.h).contains(&high)
        {
            return Err("側面開口が荷室の範囲外です");
        }
        Ok(Self {
            dir,
            start,
            span,
            high,
            depth: t.w,
        })
    }
    fn size(&self, u: &Unit, r: N) -> (N, N) {
        if (r % 2 == 0) == (self.dir == Direction::Rear) {
            (u.w, u.d)
        } else {
            (u.d, u.w)
        }
    }
}
fn solve(j: Job) -> Value {
    let t = &j.truck;
    let mut ids = HashSet::new();
    let mut a = vec![];
    let dim = |v| (1..=100000).contains(&v);
    let mass = |v| (1..=1000000000).contains(&v);
    if ![t.w, t.d, t.h, t.door, t.high].into_iter().all(dim)
        || !mass(t.max)
        || !(0..=100000).contains(&t.left)
        || t.left + t.door > t.w
        || t.high > t.h
        || !(0..=1000000000).contains(&j.extra)
        || !(0..=10000).contains(&j.gap)
        || !(0..=10000).contains(&j.spacing)
        || t.blocks.len() > 100
        || t.blocks.iter().any(|[x, y, w, d]| {
            !dim(*w)
                || !dim(*d)
                || !(0..=t.w).contains(x)
                || !(0..=t.d).contains(y)
                || x + w > t.w
                || y + d > t.d
        })
    {
        return json!({"error":"車両・開口・障害物・余裕の値を確認してください"});
    }
    if j.units.len() > 300 || j.edges.iter().any(|v| v.len() > 100) {
        return json!({"error":"マスター300件・依存100組まで"});
    }
    for u in &j.units {
        if !ids.insert(&u.id)
            || u.id.is_empty()
            || ![u.w, u.d, u.h].into_iter().all(dim)
            || !mass(u.g)
            || !(0..=300).contains(&u.q)
            || u.q > u.stock
            || u.rot.is_empty()
            || u.rot.len() > 4
            || u.handles.len() > 16
            || u.rank.iter().any(|v| !(0..=9999).contains(v))
            || u.rot.iter().any(|r| !(0..4).contains(r))
            || u.rot.iter().collect::<HashSet<_>>().len() != u.rot.len()
            || u.mode
                .iter()
                .any(|m| !matches!(m.as_str(), "自由" | "優先" | "厳守"))
            || u.handles.iter().any(|h| {
                !dim(h.radius)
                    || !dim(h.reach)
                    || !matches!(h.phase.as_str(), "両方" | "積込" | "荷降")
                    || h.p
                        .iter()
                        .zip([u.w, u.d, u.h])
                        .any(|(v, max)| !(0..=max).contains(v))
                    || !match h.face.as_str() {
                        "L" => h.p[0] == 0,
                        "R" => h.p[0] == u.w,
                        "F" => h.p[1] == 0,
                        "B" => h.p[1] == u.d,
                        "U" => h.p[2] == 0,
                        "T" => h.p[2] == u.h,
                        _ => false,
                    }
            })
        {
            return json!({"error":format!("{} のID・寸法・重量・在庫・向き・取っ手を確認",u.id)});
        }
        for _ in 0..u.q {
            a.push(u)
        }
        if a.len() > 300 {
            return json!({"error":"上限300点"});
        }
    }
    if a.is_empty() {
        return json!({"error":"機材を選択してください"});
    }
    for k in 0..2 {
        if j.edges[k].iter().flatten().any(|id| !ids.contains(id)) {
            return json!({"error":"依存先ID不明"});
        }
        let active: Vec<_> = j.units.iter().filter(|u| u.q > 0).collect();
        let mut incoming = vec![0; active.len()];
        let mut outgoing = vec![vec![]; active.len()];
        for (i, u) in active.iter().enumerate() {
            for (n, v) in active.iter().enumerate() {
                if before(&j, u, v, k) {
                    outgoing[i].push(n);
                    incoming[n] += 1
                }
            }
        }
        let mut ready: Vec<_> = (0..active.len()).filter(|&i| incoming[i] == 0).collect();
        while let Some(i) = ready.pop() {
            for &n in &outgoing[i] {
                incoming[n] -= 1;
                if incoming[n] == 0 {
                    ready.push(n)
                }
            }
        }
        if incoming.iter().any(|&v| v != 0) {
            return json!({"error":format!("{}順が循環。依存か厳守順位を修正",["積込","荷降"][k])});
        }
    }
    if j.plan.is_none() && j.entry == "側面" {
        return json!({"error":"UNSUPPORTED 側面経路は未対応"});
    }
    let door = match Door::new(&j) {
        Ok(door) => door,
        Err(error) => return json!({"error":error}),
    };
    let mut proof = vec![];
    let required = a.iter().map(|u| u.g).sum::<N>() + j.extra;
    if required > t.max {
        proof.push(format!(
            "総重量超過 全数 {} kg / 上限 {} kg",
            required as f64 / 1000.0,
            t.max as f64 / 1000.0
        ))
    }
    for u in j.units.iter().filter(|u| u.q > 0) {
        if u.h > door.high
            || !u.rot.iter().any(|r| {
                let (w, d) = door.size(u, *r);
                w + 2 * j.gap <= door.span && d <= door.depth
            })
        {
            proof.push(format!("{} 単体寸法・{}開口", u.id, j.entry))
        }
    }
    if let Some(p) = &j.plan {
        if p.boxes.len() > 300 || p.order.iter().any(|v| v.len() > 300) {
            return json!({"error":"配置上限超過"});
        }
        let mut report = check::audit(&j, &a, p, &door);
        report["proof"] = json!(proof);
        return report;
    }
    let mut pinned = HashSet::new();
    for b in &j.priority {
        if b.i >= a.len()
            || !pinned.insert(b.i)
            || !a[b.i].rot.contains(&b.r)
            || b.z != 0
            || !(-100000..=100000).contains(&b.x)
            || !(-100000..=100000).contains(&b.y)
        {
            return json!({"error":"先積みの機材・位置・向きを確認してください"});
        }
    }
    let p = match search::pack(&j, &a, &door) {
        Ok(plan) => plan,
        Err(i) => {
            return json!({"error":format!("{} を先積みできません。位置、開口、障害物、重量、厳守順を確認してください", a[i].id), "item":i})
        }
    };
    let report = check::audit(&j, &a, &p, &door);
    let state = if !proof.is_empty() {
        "provably_infeasible"
    } else if p.boxes.is_empty() || report["hard"] != true {
        "not_found_within_budget"
    } else if p.boxes.len() < a.len() {
        "partial"
    } else {
        "found"
    };
    json!({"plan":p,"report":report,"state":state,"proof":proof})
}
pub fn run(s: &str) -> String {
    serde_json::from_str(s)
        .map(solve)
        .unwrap_or_else(|_| json!({"error":"UNKNOWN 必須値不足または型不正（整数 mm / g）"}))
        .to_string()
}

/// Web UI entry point. Shares the typed Job and solver with the CLI.
pub fn evaluate(value: &Value) -> Result<Value, serde_json::Error> {
    Job::deserialize(value).map(solve)
}
