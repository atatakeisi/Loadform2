use super::*;
type Bits = [u64; 5];
fn bit_has(b: &Bits, i: usize) -> bool {
    (b[i / 64] & (1u64 << (i % 64))) != 0
}
fn bit_set(b: &mut Bits, i: usize) {
    b[i / 64] |= 1u64 << (i % 64);
}
fn bit_or(dst: &mut Bits, src: &Bits) {
    for (d, s) in dst.iter_mut().zip(src.iter()) {
        *d |= *s;
    }
}
fn add_edge(reach: &mut [Bits], from: usize, to: usize) {
    if bit_has(&reach[from], to) {
        return;
    }
    let tail = reach[to];
    bit_set(&mut reach[from], to);
    bit_or(&mut reach[from], &tail);
    let updated = reach[from];
    for row in reach.iter_mut() {
        if bit_has(row, from) {
            bit_or(row, &updated);
        }
    }
}
// Precedence edges are rebuilt for each operation after packing.
fn topo(j: &Job, a: &Items, ids: &[usize], k: usize, geom: &[(usize, usize)]) -> Vec<usize> {
    let mut out = vec![vec![]; a.len()];
    let mut deg = vec![0; a.len()];
    for &i in ids {
        for &b in ids {
            if before(j, a[i], a[b], k) {
                out[i].push(b);
                deg[b] += 1
            }
        }
    }
    for &(x, y) in geom {
        let (i, b) = if k == 0 { (x, y) } else { (y, x) };
        out[i].push(b);
        deg[b] += 1
    }
    let mut remaining = ids.to_vec();
    let mut seq = vec![];
    while !remaining.is_empty() {
        let ix = remaining
            .iter()
            .enumerate()
            .filter(|(_, i)| deg[**i] == 0)
            .min_by_key(|(_, i)| {
                let u = a[**i];
                if u.mode[k] == "自由" {
                    10000
                } else {
                    u.rank[k]
                }
            })
            .map(|(ix, _)| ix);
        let Some(ix) = ix else {
            seq.extend(remaining);
            break;
        };
        let i = remaining.remove(ix);
        seq.push(i);
        for &b in &out[i] {
            deg[b] -= 1
        }
    }
    seq
}
pub(super) fn pack(j: &Job, a: &Items, door: &Door) -> Result<Plan, usize> {
    let t = &j.truck;
    let c = j.gap;
    // A shared lateral space can serve both transit and parked clearance.
    let lateral = |item: Option<usize>| if item.is_some() { c.max(j.spacing) } else { c };
    let mut seed = j.seed.wrapping_add(j.trial.wrapping_mul(7919));
    let mut ids: Vec<_> = (0..a.len()).collect();
    match j.trial % 5 {
        0 => {
            ids = topo(j, a, &ids, 1, &[]);
            ids.reverse()
        }
        1 => ids = topo(j, a, &ids, 0, &[]),
        2 => ids.sort_by_key(|&i| -(a[i].w * a[i].d)),
        3 => ids.sort_by_key(|&i| a[i].g),
        _ => ids.sort_by_cached_key(|_| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed
        }),
    }
    // Keep the rough front-to-back order, then compact each lane independently.
    let mut priority: Vec<_> = j.priority.iter().collect();
    priority.sort_by_key(|b| match door.dir {
        Direction::Rear => (b.y, b.x, b.i),
        Direction::Right => (b.x, b.y, b.i),
        Direction::Left => (t.w - b.x - door.size(a[b.i], b.r).1, b.y, b.i),
    });
    let mut fixed = vec![None; a.len()];
    for b in &priority {
        fixed[b.i] = Some(*b);
    }
    ids.retain(|&i| fixed[i].is_none());
    let ids = priority.iter().map(|b| b.i).chain(ids);
    let mut p = Plan::default();
    let mut used = vec![];
    let mut mass = j.extra;
    let mut segments: Vec<(N, N, N, Option<usize>)> = t
        .blocks
        .iter()
        .map(|[x, y, w, d]| match door.dir {
            Direction::Rear => (*x, x + w, y + d, None),
            Direction::Left => (*y, y + d, t.w - x, None),
            Direction::Right => (*y, y + d, x + w, None),
        })
        .collect();
    let mut reach = [vec![[0u64; 5]; a.len()], vec![[0u64; 5]; a.len()]];
    for (k, table) in reach.iter_mut().enumerate() {
        let mut any = false;
        for u in 0..a.len() {
            for v in 0..a.len() {
                if before(j, a[u], a[v], k) {
                    bit_set(&mut table[u], v);
                    any = true;
                }
            }
        }
        if any {
            for m in 0..a.len() {
                let mid = table[m];
                for row in table.iter_mut() {
                    if bit_has(row, m) {
                        bit_or(row, &mid);
                    }
                }
            }
        }
    }
    let mut geom = vec![];
    for i in ids {
        let u = a[i];
        let pin = fixed[i];
        if pin.is_some()
            && (mass + u.g > t.max
                || u.h > door.high
                || (0..a.len()).any(|n| fixed[n].is_none() && bit_has(&reach[0][n], i)))
        {
            return Err(i);
        }
        if mass + u.g > t.max || u.h > door.high {
            continue;
        }
        let mut best = None;
        for &r in &u.rot {
            let (w, d) = door.size(u, r);
            let l = door.start + c;
            let right = door.start + door.span - c - w;
            let mut xs = vec![l, right];
            for &(x, b, _, other) in &segments {
                let pad = lateral(other);
                xs.extend([x - w - pad, b + pad])
            }
            if let Some(b) = pin {
                if b.r != r || right < l {
                    continue;
                }
                // Correct small lateral overshoots at the doorway, never jump lanes.
                let lane = if door.dir == Direction::Rear {
                    b.x
                } else {
                    b.y
                };
                xs = vec![lane.clamp(l, right)];
            }
            xs.sort_unstable();
            xs.dedup();
            for x in xs {
                if x < l || x > right {
                    continue;
                }
                let mut y = 0;
                let mut ok = true;
                for &(b, e, h, other) in &segments {
                    let pad = lateral(other);
                    if x + w + pad <= b || e + pad <= x {
                        continue;
                    }
                    let Some(o) = other else {
                        y = y.max(h);
                        continue;
                    };
                    if x + w + c > b && e + c > x && (bit_has(&reach[0][i], o) || bit_has(&reach[1][o], i)) {
                        ok = false;
                        break;
                    }
                    y = y.max(h + j.spacing)
                }
                if !ok || y + d > door.depth {
                    continue;
                }
                let side_grips = u
                    .handles
                    .iter()
                    .filter(|g| {
                        let f = match g.face.as_str() {
                            "B" => 0,
                            "R" => 1,
                            "F" => 2,
                            "L" => 3,
                            _ => return false,
                        };
                        let facing = match door.dir {
                            Direction::Rear => 0,
                            Direction::Left => 3,
                            Direction::Right => 1,
                        };
                        (f + 4 - r) % 4 != facing
                    })
                    .count();
                let score = (
                    if j.trial.is_multiple_of(5) {
                        side_grips
                    } else {
                        0
                    },
                    if j.trial % 3 == 1 { y } else { y + d },
                    if j.trial % 2 == 1 { -x } else { x },
                    (r + j.trial as N / 2) % 4,
                );
                if best.as_ref().is_none_or(|(s, _, _, _, _, _)| score < *s) {
                    best = Some((score, x, y, r, w, d))
                }
            }
        }
        if let Some((_, x, y, r, w, d)) = best {
            for &(l, b, _, o) in &segments {
                if x + w + c > l && x < b + c {
                    if let Some(o) = o {
                        geom.push((o, i));
                        add_edge(&mut reach[0], o, i);
                        add_edge(&mut reach[1], i, o);
                    }
                }
            }
            segments.push((x, x + w, y + d, Some(i)));
            used.push(i);
            mass += u.g;
            let (x, y) = match door.dir {
                Direction::Rear => (x, y),
                Direction::Right => (y, x),
                Direction::Left => (t.w - y - d, x),
            };
            p.boxes.push(BoxAt { i, x, y, z: 0, r })
        } else if pin.is_some() {
            return Err(i);
        }
    }
    for (k, order) in p.order.iter_mut().enumerate() {
        *order = topo(j, a, &used, k, &geom)
    }
    // Loading priority must not impose a reverse order on independent unloading lanes.
    p.order[0].sort_by_key(|&i| fixed[i].is_none());
    Ok(p)
}
