use super::*;
fn hit(a: [N; 6], b: [N; 6]) -> bool {
    (0..3).all(|i| a[i].max(b[i]) < a[i + 3].min(b[i + 3]))
}
fn access(u: &Unit, b: &BoxAt, h: &Grip) -> [N; 6] {
    let [mut x, mut y, z] = h.p;
    let (mut w, mut d) = (u.w, u.d);
    let (mut i, mut j, k) = match h.face.as_str() {
        "L" => (-1, 0, 0),
        "R" => (1, 0, 0),
        "F" => (0, -1, 0),
        "B" => (0, 1, 0),
        "T" => (0, 0, 1),
        _ => (0, 0, -1),
    };
    for _ in 0..b.r {
        (x, y) = (d - y, x);
        (w, d) = (d, w);
        (i, j) = (-j, i)
    }
    let mut v = [0; 6];
    for (axis, (q, s)) in [(x + b.x, i), (y + b.y, j), (z, k)].into_iter().enumerate() {
        v[axis] = q + if s == 0 {
            -h.radius
        } else {
            s.min(0) * h.reach
        };
        v[axis + 3] = q + if s == 0 { h.radius } else { s.max(0) * h.reach }
    }
    v
}
pub(super) fn audit(j: &Job, a: &Items, p: &Plan, door: &Door) -> Value {
    let t = &j.truck;
    let mut issues = vec![];
    let mut warn = vec![];
    let mut mass = j.extra;
    let mut length = 0;
    let mut extent = 0;
    let mut rect = vec![None; a.len()];
    let mut seen_box = vec![false; a.len()];
    let mut inv = 0;
    let obs: Vec<_> = t
        .blocks
        .iter()
        .map(|[x, y, w, d]| [*x, *y, 0, x + w, y + d, t.h])
        .collect();
    macro_rules! fail{($($x:expr),*)=>{if issues.len()<500{issues.push(json!([$($x),*]))}}}
    for b in &p.boxes {
        let i = b.i;
        if i >= a.len() || seen_box[i] {
            fail!("ID", i);
            continue;
        }
        seen_box[i] = true;
        let u = a[i];
        mass += u.g;
        if !u.rot.contains(&b.r) {
            fail!("ROT", i, b.r, &u.rot);
            continue;
        }
        if b.z != 0 || !(-100000..=100000).contains(&b.x) || !(-100000..=100000).contains(&b.y) {
            fail!("FLOOR", i, b);
            continue;
        }
        let mut w = u.w;
        let mut d = u.d;
        if matches!(b.r, 1 | 3) {
            std::mem::swap(&mut w, &mut d)
        }
        let v = [b.x, b.y, 0, b.x + w, b.y + d, u.h];
        length = length.max(v[4]);
        extent = extent.max(match door.dir {
            Direction::Rear => v[4],
            Direction::Left => t.w - v[0],
            Direction::Right => v[3],
        });
        if b.x < 0 || b.y < 0 || v[3] > t.w || v[4] > t.d || u.h > t.h {
            fail!("BOUNDS", i, v, [t.w, t.d, t.h])
        }
        if obs.iter().any(|&o| hit(v, o)) {
            fail!("COLUMN", i, v)
        }
        for (n, o) in rect.iter().enumerate() {
            if o.is_some_and(|q| hit(v, q)) {
                fail!("OVERLAP", i, n, v, o)
            } else if let Some(q) = o {
                let distance = (v[0] - q[3])
                    .max(q[0] - v[3])
                    .max(v[1] - q[4])
                    .max(q[1] - v[4]);
                if distance < j.spacing {
                    fail!("SPACING", i, n, distance, j.spacing)
                }
            }
        }
        rect[i] = Some(v)
    }
    if mass > t.max {
        fail!("MASS", mass, t.max)
    }
    let missing: Vec<_> = (0..a.len()).filter(|&i| rect[i].is_none()).collect();
    if j.entry == "側面" {
        fail!("UNSUPPORTED", "側面")
    }
    for k in 0..2 {
        let seq = &p.order[k];
        let mut seen = HashSet::new();
        if seq.len() != p.boxes.len()
            || seq
                .iter()
                .any(|&i| i >= a.len() || rect[i].is_none() || !seen.insert(i))
        {
            fail!("SEQUENCE", k);
            continue;
        }
        for (step, &i) in seq.iter().enumerate() {
            let u = a[i];
            let v = rect[i].unwrap();
            let (sweep, axis) = match door.dir {
                Direction::Rear => ([v[0] - j.gap, v[1], 0, v[3] + j.gap, t.d, v[5]], 0),
                Direction::Left => ([0, v[1] - j.gap, 0, v[3], v[4] + j.gap, v[5]], 1),
                Direction::Right => ([v[0], v[1] - j.gap, 0, t.w, v[4] + j.gap, v[5]], 1),
            };
            if k == 0
                && (sweep[axis] < door.start
                    || sweep[axis + 3] > door.start + door.span
                    || v[5] > door.high)
            {
                fail!(
                    "DOOR",
                    i,
                    sweep,
                    [door.start, door.start + door.span, door.high]
                )
            }
            if obs.iter().any(|&o| hit(sweep, o)) {
                fail!("PATH_COLUMN", i, k, sweep)
            }
            for &n in &seq[..step] {
                let b = a[n];
                let ranked = u.rank[k] < b.rank[k];
                if (ranked && u.mode[k] == "厳守" && b.mode[k] == "厳守")
                    || j.edges[k].iter().any(|e| e[0] == u.id && e[1] == b.id)
                {
                    fail!("STRICT", i, n, k)
                } else if ranked && u.mode[k] != "自由" && b.mode[k] != "自由" {
                    inv += 1
                }
            }
            let remain = if k == 0 {
                &seq[..step]
            } else {
                &seq[step + 1..]
            };
            for &n in remain {
                if hit(sweep, rect[n].unwrap()) {
                    fail!("BLOCKED", i, n, k, sweep)
                }
            }
            let b = p.boxes.iter().find(|b| b.i == i).unwrap();
            for h in &u.handles {
                if h.phase != "両方" && h.phase != ["積込", "荷降"][k] {
                    continue;
                }
                let g = access(u, b, h);
                let outside = match door.dir {
                    Direction::Rear => {
                        let through = g[4] > t.d;
                        g[0] < 0
                            || g[1] < 0
                            || g[3] > t.w
                            || (through
                                && (g[0] < door.start
                                    || g[3] > door.start + door.span
                                    || g[5] > door.high))
                    }
                    Direction::Left | Direction::Right => {
                        let through = g[0] < 0 || g[3] > t.w;
                        g[1] < 0
                            || g[4] > t.d
                            || (door.dir == Direction::Left && g[3] > t.w)
                            || (door.dir == Direction::Right && g[0] < 0)
                            || (through
                                && (g[1] < door.start
                                    || g[4] > door.start + door.span
                                    || g[5] > door.high))
                    }
                };
                if outside
                    || g[2] < 0
                    || g[5] > t.h
                    || obs.iter().any(|&o| hit(g, o))
                    || remain.iter().any(|&n| hit(g, rect[n].unwrap()))
                {
                    warn.push(json!(["GRIP", i, k, g]))
                }
            }
        }
    }
    let status = |codes: &[&str]| {
        if issues
            .iter()
            .any(|v| codes.contains(&v[0].as_str().unwrap_or("")))
        {
            "FAIL"
        } else if issues.len() >= 500
            || issues
                .iter()
                .any(|v| matches!(v[0].as_str(), Some("ID" | "ROT" | "FLOOR" | "SEQUENCE")))
        {
            "NOT_EVALUATED"
        } else {
            "PASS"
        }
    };
    let mut checks = serde_json::Map::new();
    let mut add = |name: &str, state: &str| {
        checks.insert(name.to_string(), json!(state));
    };
    add(
        "全数・在庫",
        if missing.is_empty() && p.boxes.len() == a.len() {
            "PASS"
        } else {
            "FAIL"
        },
    );
    add("床・境界・姿勢", status(&["FLOOR", "BOUNDS", "ROT", "ID"]));
    add("衝突・障害物", status(&["COLUMN", "OVERLAP", "SPACING"]));
    add("積載重量", status(&["MASS"]));
    add("順序", status(&["SEQUENCE", "STRICT"]));
    add(
        match door.dir {
            Direction::Rear => "後方直線経路",
            Direction::Left => "左側直線経路",
            Direction::Right => "右側直線経路",
        },
        if j.entry == "側面" {
            "UNSUPPORTED"
        } else {
            status(&["BLOCKED", "DOOR", "PATH_COLUMN"])
        },
    );
    add(
        "取っ手空間",
        if !warn.is_empty() {
            "FAIL"
        } else if a.iter().any(|u| u.handles.is_empty()) {
            "UNKNOWN"
        } else {
            status(&[])
        },
    );
    add(
        "実測根拠",
        if t.evidence.is_empty() || a.iter().any(|u| u.evidence.is_empty()) {
            "UNKNOWN"
        } else {
            "NOT_EVALUATED"
        },
    );
    add("軸重・床荷重", "UNKNOWN");
    add("旋回・人体・ゲート", "UNSUPPORTED");
    add("固定・動荷重・法令", "NOT_EVALUATED");
    if p.boxes.is_empty() {
        for v in checks.values_mut() {
            if v == "PASS" {
                *v = json!("NOT_EVALUATED")
            }
        }
    }
    json!({"hard":issues.is_empty(),"missing":missing,"issues":issues,"warnings":warn,"mass":mass,"length":length,"extent":extent,"inversions":inv,
"checks":checks})
}
