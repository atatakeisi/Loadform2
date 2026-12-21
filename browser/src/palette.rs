use super::*;

pub enum Change {
    Place(usize, Option<[f64; 2]>),
    Unload(usize),
}

// Individual IDs are positions in units(), grouped by master row, not insertion order.
fn reindex(c: &mut V, at: usize, inserting: bool) {
    let shift = |index: &mut V| {
        let i = id(index);
        if !inserting && i == at {
            return false;
        }
        if i >= at {
            *index = json!(if inserting { i + 1 } else { i - 1 });
        }
        true
    };
    c["plan"]["boxes"]
        .as_array_mut()
        .unwrap()
        .retain_mut(|b| shift(&mut b["i"]));
    for seq in c["plan"]["order"].as_array_mut().unwrap() {
        seq.as_array_mut().unwrap().retain_mut(shift);
    }
    c["pins"].as_array_mut().unwrap().retain_mut(shift);
}

fn vacant(s: &V, c: &V, items: &[V], bx: &V) -> [f64; 2] {
    let v = truck(s);
    let [w, d, _] = size(&items[id(&bx["i"])], n(&bx["r"]));
    let mut low = bx.clone();
    let mut high = bx.clone();
    high["x"] = json!(100000);
    high["y"] = json!(100000);
    if planning::clamp(s, &items[id(&bx["i"])], &mut low).is_err() {
        return [0., 0.];
    }
    planning::clamp(s, &items[id(&bx["i"])], &mut high).unwrap();
    let spacing = n(&s["spacing"]).max(n(&s["gap"]));
    let mut occupied: Vec<_> = arr(&v["blocks"])
        .iter()
        .map(|b| [n(&b[0]), n(&b[1]), n(&b[2]), n(&b[3])])
        .collect();
    for b in arr(&c["plan"]["boxes"]) {
        let [width, depth, _] = size(&items[id(&b["i"])], n(&b["r"]));
        occupied.push([n(&b["x"]), n(&b["y"]), width, depth]);
    }
    // Scan candidate rows, skipping past occupied horizontal intervals.
    occupied.sort_by_key(|b| b[0]);
    let mut rows = vec![n(&low["y"])];
    rows.extend(occupied.iter().map(|b| b[1] + b[3] + spacing));
    rows.sort_unstable();
    rows.dedup();
    for y in rows {
        if y < n(&low["y"]) || y > n(&high["y"]) {
            continue;
        }
        let mut x = n(&low["x"]);
        for &[left, top, width, depth] in &occupied {
            if x + w + spacing <= left {
                break;
            }
            if y + d + spacing > top && y < top + depth + spacing {
                x = x.max(left + width + spacing);
            }
        }
        if x <= n(&high["x"]) {
            return [x as f64, y as f64];
        }
    }
    [n(&low["x"]) as f64, n(&high["y"]) as f64]
}

fn changed_load(mut s: V, change: Change) -> R<(V, Option<usize>, String)> {
    let current = &s["choices"][id(&s["selected"])];
    let mut c = json!({"manual":true,"state":"manual","pins":arr(&current["pins"]),
        "plan":{"boxes":[],"order":[[],[]]}});
    if !current.is_null() {
        c["plan"] = current["plan"].clone();
    }
    let (selected, log) = match change {
        Change::Place(row, point) => {
            let list = arr(&s["units"]);
            let u = list.get(row).ok_or("機材がありません")?;
            need(used_total(&s, u) < n(&u["stock"]), "在庫なし")?;
            need(
                list.iter().map(|unit| id(&unit["q"])).sum::<usize>() < 300,
                "1台あたり上限300点です",
            )?;
            let i = list[..=row]
                .iter()
                .map(|unit| id(&unit["q"]))
                .sum::<usize>();
            let q = n(&u["q"]) + 1;
            s["units"][row]["q"] = json!(q);
            reindex(&mut c, i, true);
            let items = units(&s);
            let u = &items[i];
            let r = n(&u["rot"][0]);
            let [w, d, _] = size(u, r);
            let mut bx = json!({"i":i,"x":0,"y":0,"z":0,"r":r});
            let pos = match point {
                Some([x, y]) => [x - w as f64 / 2., y - d as f64 / 2.],
                None => vacant(&s, &c, &items, &bx),
            };
            interaction::snap(&s, &c, &items, &mut bx, pos, false);
            // An oversize item remains a draft so audit can report the actual violation.
            let _ = planning::clamp(&s, u, &mut bx);
            let log = format!(
                "{} を X {} / Y {} mm に仮置き（先積みに追加）",
                t(&u["key"]),
                bx["x"],
                bx["y"]
            );
            c["plan"]["boxes"].as_array_mut().unwrap().push(bx);
            for seq in c["plan"]["order"].as_array_mut().unwrap() {
                seq.as_array_mut().unwrap().push(json!(i));
            }
            c["pins"].as_array_mut().unwrap().push(json!(i));
            (Some(i), log)
        }
        Change::Unload(i) => {
            need(!planning::box_for(&c, i).is_null(), "未積載です")?;
            let u = &units(&s)[i];
            let row = id(&u["n"]);
            s["units"][row]["q"] = json!(n(&u["q"]) - 1);
            reindex(&mut c, i, false);
            (None, format!("{} を荷室から下ろしました", t(&u["key"])))
        }
    };
    // Previous candidates refer to a different inventory. Undo retains the entire snapshot.
    s["choices"] = if arr(&s["units"]).iter().any(|u| n(&u["q"]) > 0) {
        json!([c])
    } else {
        json!([])
    };
    s["selected"] = json!(0);
    sync_active_dispatch(&mut s);
    reconcile_venue_from_dispatches(&mut s);
    // valid audits every nonempty plan, including inactive trucks.
    Ok((valid(s)?, selected, log))
}

impl App {
    pub fn change_load(&mut self, change: Change) -> R {
        self.require_editor()?;
        need(
            self.page == 0 && self.worker.is_none() && !self.playing,
            "積載計画の再生・探索を停止してください",
        )?;
        let (next, sel, log) = changed_load(self.s.clone(), change)?;
        self.remember();
        self.invalidate_plan();
        self.reset_step();
        self.s = next;
        self.sel = sel;
        self.dirty = true;
        self.last_action = log;
        close();
        self.render();
        Ok(())
    }
    pub fn palette(&self) -> String {
        if self.viewer_only {
            return String::new();
        }
        let mut html = format!("<section class='palette'><button data-do='palette' aria-expanded='{}'>保有機材パレット　{}</button>",self.palette_open,if self.palette_open {"閉じる"} else {"開く"});
        if self.palette_open {
            html += &format!("<input type='search' name='paletteQuery' aria-label='保有機材を検索' value='{}' placeholder='名称・ID・設置場所で検索'><div id='paletteCards'>{}</div><div id='cardGhost' hidden></div>",esc(&self.palette_query),self.cards());
        }
        html + "</section>"
    }
    pub fn cards(&self) -> String {
        if self.viewer_only {
            return String::new();
        }
        let query = self.palette_query.trim().to_lowercase();
        let list = arr(&self.s["units"]);
        let full = list.iter().map(|u| n(&u["q"])).sum::<i64>() >= 300;
        let mut out = String::new();
        for (i, u) in list.iter().enumerate() {
            if !["id", "name", "zone"]
                .iter()
                .any(|k| t(&u[*k]).to_lowercase().contains(&query))
            {
                continue;
            }
            let stock = n(&u["stock"]);
            let remaining = stock - used_total(&self.s, u);
            let disabled = remaining == 0 || full || self.playing;
            let badge = if remaining == 0 {
                "在庫なし".into()
            } else {
                format!("残 {remaining} / {stock}")
            };
            let zone = if t(&u["zone"]).is_empty() {
                "設置場所未指定".into()
            } else {
                e(&u["zone"])
            };
            let [w, d, h] = size(u, 0);
            let action = if full {
                "上限300点"
            } else {
                "＋ 仮置き"
            };
            out += &format!("<article class='stock-card' data-card='{i}' aria-disabled='{disabled}'><b>{} · {}</b><small>{w} × {d} × {h} mm</small><small>{} kg　{zone}</small><div class='bar'><strong>{badge}</strong><button class='compact' data-do='place:{i}' {}>{action}</button></div></article>",e(&u["name"]),e(&u["id"]),kg(n(&u["g"])),if disabled {"disabled"} else {""});
        }
        if out.is_empty() {
            out += "<small>該当する機材がありません</small>";
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inserting_and_unloading_reindexes_both_orders_and_pins() {
        let mut s = valid(parse(SAMPLE).unwrap()).unwrap();
        s["choices"][0]["pins"] = json!([1, 4, 15]);
        sync_active_dispatch(&mut s);
        let before = &s["choices"][0];
        let (added, selected, _) = changed_load(s.clone(), Change::Place(0, None)).unwrap();
        assert_eq!(selected, Some(4));
        assert_eq!(added["choices"][0]["pins"], json!([1, 5, 16, 4]));
        assert_eq!(added["dispatches"][1], s["dispatches"][1]);
        assert_eq!(added["dispatches"][0]["q"]["SP"], 5);
        assert_eq!(import_snapshot(added.clone()).unwrap(), added);
        let (restored, sel, _) = changed_load(added, Change::Unload(4)).unwrap();
        assert_eq!(sel, None);
        for key in ["plan", "pins", "report"] {
            assert_eq!(restored["choices"][0][key], before[key]);
        }
    }
    #[test]
    fn empty_truck_stock_limits_and_overlapping_drafts() {
        let mut s = valid(parse(SAMPLE).unwrap()).unwrap();
        s["units"][4]["stock"] = json!(6);
        assert!(changed_load(s.clone(), Change::Place(4, None)).is_err());
        add_dispatch(&mut s).unwrap();
        let (one, _, _) = changed_load(s, Change::Place(0, Some([1300., 3100.]))).unwrap();
        let (two, _, _) =
            changed_load(one.clone(), Change::Place(0, Some([1300., 3100.]))).unwrap();
        assert_eq!(two["choices"][0]["report"]["hard"], false);
        let (mut empty, _, _) = changed_load(one, Change::Unload(0)).unwrap();
        assert!(arr(&empty["choices"]).is_empty());
        assert_eq!(empty["units"][0]["q"], 0);
        empty["units"][0]["stock"] = json!(400);
        empty["units"][0]["q"] = json!(300);
        assert!(changed_load(empty, Change::Place(0, None)).is_err());
    }
}
