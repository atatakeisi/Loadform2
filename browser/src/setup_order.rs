use super::*;
use std::collections::HashMap;
use web_sys::PointerEvent;

// The solver has one priority per equipment type, shared by all trucks.
fn rows(s: &V) -> Vec<(usize, i64)> {
    let mut priority = HashMap::new();
    for item in arr(&s["venue_layout"]["items"]) {
        let p = n(&item["priority"]);
        let p = if p == 0 { i64::MAX } else { p };
        priority
            .entry(t(&item["unit_id"]))
            .and_modify(|rank: &mut i64| *rank = (*rank).min(p))
            .or_insert(p);
    }
    let mut list: Vec<_> = arr(&s["units"])
        .iter()
        .enumerate()
        .filter_map(|(i, u)| priority.get(t(&u["id"])).map(|p| (i, *p)))
        .collect();
    list.sort_by_key(|(_, p)| *p);
    list
}

fn set_order(s: &mut V, order: &[(usize, i64)]) {
    let rank: HashMap<_, _> = order
        .iter()
        .enumerate()
        .map(|(k, (i, _))| (txt(&s["units"][*i]["id"]), k + 1))
        .collect();
    if let Some(items) = s["venue_layout"]["items"].as_array_mut() {
        for item in items {
            if let Some(p) = rank.get(t(&item["unit_id"])) {
                item["priority"] = json!(p);
            }
        }
    }
    s["venue_pending"] = json!(true);
}

pub fn initialize(s: &mut V) {
    s["venue_layout"]["order_only"] = json!(true);
    set_order(s, &rows(s));
}

fn reorder(s: &mut V, from: usize, to: usize) -> R {
    let mut list = rows(s);
    need(
        from < list.len() && to < list.len(),
        "設置順の範囲を確認してください",
    )?;
    let item = list.remove(from);
    list.insert(to, item);
    set_order(s, &list);
    sync_venue_to_dispatches(s)?;
    Ok(())
}

impl App {
    pub fn setup_view(&self) -> String {
        let s = &self.s;
        let order_only = s["venue_layout"]["order_only"] == true;
        let returning = s["venue_layout"]["mode"] == "return";
        let title = if returning { "撤収順" } else { "設置順" };
        let phase = if returning {
            "積み込み"
        } else {
            "荷降ろし"
        };
        let map = if self.viewer_only && !order_only {
            self.venue_view()
        } else {
            String::new()
        };
        if self.venue.map_open && !self.viewer_only {
            let note = if order_only {
                "表示中の位置は仮配置です。見取り図を編集すると配置も保存対象になります。"
            } else {
                ""
            };
            return format!(
                "<div class='setup-mode'>{} {note}</div>{}",
                b("setupMode", &format!("← {title}に戻る")),
                self.venue_view()
            );
        }
        let list = rows(s);
        if list.is_empty() || (self.viewer_only && list.iter().all(|(_, rank)| *rank == i64::MAX)) {
            return map;
        }
        let tools = if self.viewer_only {
            String::new()
        } else {
            b(
                "setupMode",
                if order_only {
                    "見取り図を使う（任意）"
                } else {
                    "見取り図を開く"
                },
            )
        };
        let hint = if self.viewer_only {
            "上から順に確認してください。"
        } else {
            "上から順に設置します。行をドラッグするか、↑ ↓ で移動します。同じ種類の機材は全号車でまとめて動きます。"
        };
        let hint = if returning && !self.viewer_only {
            "上から順に撤収します。行をドラッグするか、↑ ↓ で機材の種類ごとに移動します。"
        } else {
            hint
        };
        let mut out = format!("<section class='pad setup-list'><div class='bar'><h2>{title}　{} 種類</h2>{tools}</div><p>{hint}</p><small>{phase}の希望順に反映します。実際の作業順は積載検証後の作業手順書で確認してください。</small><ol>", list.len());
        for (index, (i, priority)) in list.iter().enumerate() {
            let u = &s["units"][*i];
            let uid = t(&u["id"]);
            let mut amount = 0;
            let mut trucks = vec![];
            for d in arr(&s["dispatches"]) {
                let qty: i64 = arr(&s["venue_layout"]["items"])
                    .iter()
                    .filter(|it| it["unit_id"] == uid && it["dispatch_id"] == d["id"])
                    .map(|it| n(&it["qty"]))
                    .sum();
                if qty > 0 {
                    amount += qty;
                    trucks.push(format!("{}　{qty}点", e(&d["label"])));
                }
            }
            let name = e(&u["name"]);
            let moves = if self.viewer_only {
                String::new()
            } else {
                let up = if index == 0 { "disabled" } else { "" };
                let down = if index + 1 == list.len() {
                    "disabled"
                } else {
                    ""
                };
                format!("<div class='tools'><button data-do='setupUp:{index}' aria-label='{name}を上へ' {up}>↑</button><button data-do='setupDown:{index}' aria-label='{name}を下へ' {down}>↓</button></div>")
            };
            let rank = if *priority == i64::MAX {
                "–".into()
            } else {
                priority.to_string()
            };
            let grip = if self.viewer_only {
                ""
            } else {
                "<span class='setup-grip' aria-hidden='true'>⠿</span>"
            };
            out+=&format!("<li data-setup='{index}'>{grip}<strong>{rank}</strong><div><b>{name}</b><small>{}</small></div><b>{amount} 点</b><div class='setup-trucks'>{}</div>{moves}</li>",e(&u["id"]),trucks.join("　／　"));
        }
        out + "</ol></section>" + &map
    }

    pub fn move_setup(&mut self, from: usize, to: usize) -> R {
        self.require_editor()?;
        need(
            self.page == 9 && !self.venue.map_open && self.venue_edit.is_none(),
            "設置順を開いてください",
        )?;
        if from == to {
            return Ok(());
        }
        let mut next = self.s.clone();
        reorder(&mut next, from, to)?;
        self.replace(valid(next)?, 9, true);
        self.render();
        let row = el(&format!("[data-setup='{to}']"));
        let _ = row.set_attribute("data-moved", "");
        if let Some(button) = row.query_selector("button:enabled").ok().flatten() {
            let _ = button.unchecked_ref::<web_sys::HtmlElement>().focus();
        }
        Ok(())
    }

    pub fn setup_pointer(&mut self, ev: &PointerEvent) -> R<bool> {
        if self.viewer_only || self.page != 9 || self.venue.map_open {
            return Ok(false);
        }
        if let Some((pointer, from)) = self.venue.setup_drag {
            if ev.pointer_id() != pointer {
                return Ok(true);
            }
            let x = ev.client_x() as f32;
            let y = ev.client_y() as f32;
            let dest = doc()
                .element_from_point(x, y)
                .and_then(|e| e.closest("[data-setup]").ok().flatten())
                .and_then(|e| e.get_attribute("data-setup"))
                .and_then(|v| v.parse::<usize>().ok());
            if let Some(old) = find("[data-dest]") {
                let _ = old.remove_attribute("data-dest");
            }
            if ev.type_() == "pointermove" {
                if let Some(to) = dest.filter(|&to| to != from) {
                    let _ = el(&format!("[data-setup='{to}']"))
                        .set_attribute("data-dest", if to < from { "above" } else { "below" });
                }
                if y < 45. {
                    win().scroll_by_with_x_and_y(0., -18.);
                } else if (y as i32) > el("html").client_height() - 45 {
                    win().scroll_by_with_x_and_y(0., 18.);
                }
            } else if matches!(ev.type_().as_str(), "pointerup" | "pointercancel") {
                self.venue.setup_drag = None;
                let _ = el(&format!("[data-setup='{from}']")).remove_attribute("data-dragging");
                if let Some(to) = dest.filter(|_| ev.type_() == "pointerup") {
                    self.move_setup(from, to)?;
                }
            }
            return Ok(true);
        }
        if ev.type_() == "pointerdown" && ev.button() == 0 {
            let Some(target) = element(ev) else {
                return Ok(false);
            };
            if target.closest("button").ok().flatten().is_some() {
                return Ok(false);
            }
            if let Some(row) = target.closest("[data-setup]").ok().flatten() {
                self.require_editor()?;
                let from = row
                    .get_attribute("data-setup")
                    .and_then(|v| v.parse().ok())
                    .ok_or("機材が見つかりません")?;
                ev.prevent_default();
                row.set_pointer_capture(ev.pointer_id()).map_err(js_error)?;
                let _ = row.set_attribute("data-dragging", "");
                self.venue.setup_drag = Some((ev.pointer_id(), from));
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priority_change_only_invalidates_trucks_carrying_the_type() {
        let mut s = valid(parse(SAMPLE).unwrap()).unwrap();
        populate_venue_from_dispatches(&mut s).unwrap();
        let old = s["dispatches"][1].clone();
        let item = s["venue_layout"]["items"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|it| it["unit_id"] == "SP")
            .unwrap();
        item["priority"] = json!(7);
        assert_eq!(sync_venue_to_dispatches(&mut s).unwrap(), vec![0]);
        assert!(arr(&s["choices"]).is_empty());
        assert_eq!(s["dispatches"][1], old);
        assert_eq!(s["units"][0]["rank"][1], 7);
        assert!(sync_venue_to_dispatches(&mut s).unwrap().is_empty());
    }

    #[test]
    fn reorder_preserves_quantities_and_coordinates_and_reverses_on_return() {
        let mut s = valid(parse(SAMPLE).unwrap()).unwrap();
        populate_venue_from_dispatches(&mut s).unwrap();
        initialize(&mut s);
        let before = s.clone();
        let last = rows(&s).len() - 1;
        let moved = rows(&s)[last].0;
        reorder(&mut s, last, 0).unwrap();
        assert_eq!(s["venue_pending"], true);
        assert_eq!(s["units"][moved]["rank"][1], 1);
        assert_eq!(rows(&s)[0], (moved, 1));
        for (d, old) in arr(&s["dispatches"]).iter().zip(arr(&before["dispatches"])) {
            assert_eq!(d["q"], old["q"]);
        }
        for (it, old) in arr(&s["venue_layout"]["items"])
            .iter()
            .zip(arr(&before["venue_layout"]["items"]))
        {
            for k in ["x", "y", "zone_id", "dispatch_id", "unit_id", "qty"] {
                assert_eq!(it[k], old[k]);
            }
        }
        let mut ret = make_return_trip(&s).unwrap();
        assert_eq!(rows(&ret)[last].0, moved);
        let unload = ret["units"][moved]["rank"][1].clone();
        reorder(&mut ret, last, 0).unwrap();
        assert_eq!(ret["units"][moved]["rank"][0], 1);
        assert_eq!(ret["units"][moved]["rank"][1], unload);
        assert!(valid(ret).is_ok());
    }
}
