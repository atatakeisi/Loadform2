use super::*;
use web_sys::{MessageEvent, Worker, WorkerOptions, WorkerType};
pub fn box_for(c: &V, i: usize) -> &V {
    arr(&c["plan"]["boxes"])
        .iter()
        .find(|b| id(&b["i"]) == i)
        .unwrap_or(&V::Null)
}
pub fn full(c: &V) -> bool {
    c["report"]["hard"] == true && arr(&c["report"]["missing"]).is_empty()
}
fn pin(c: &mut V, i: usize) {
    let mut pins = arr(&c["pins"]).to_vec();
    if !pins.contains(&json!(i)) {
        pins.push(json!(i))
    }
    c["pins"] = json!(pins)
}
pub fn update(c: &mut V, bx: V) {
    let i = id(&bx["i"]);
    if let Some(x) = c["plan"]["boxes"]
        .as_array_mut()
        .and_then(|v| v.iter_mut().find(|x| id(&x["i"]) == i))
    {
        *x = bx
    }
}
pub fn next_rotation(u: &V, cur: i64) -> Option<(i64, i64)> {
    let allowed = arr(&u["rot"]);
    (1..=3)
        .map(|step| (step, (cur + step) % 4))
        .find(|(_, r)| allowed.contains(&json!(r)))
}
pub fn rotate(u: &V, bx: &mut V) -> R {
    let cur = n(&bx["r"]);
    let (_, r) =
        next_rotation(u, cur).ok_or_else(|| "他の向きへの回転は許可されていません".to_string())?;
    let [ow, od, _] = size(u, cur);
    let [w, d, _] = size(u, r);
    bx["x"] = json!(n(&bx["x"]) + (ow - w) / 2);
    bx["y"] = json!(n(&bx["y"]) + (od - d) / 2);
    bx["r"] = json!(r);
    Ok(())
}
pub fn clamp(s: &V, u: &V, bx: &mut V) -> R {
    let v = truck(s);
    let [w, d, _] = size(u, n(&bx["r"]));
    let gap = n(&s["gap"]);
    let (x0, x1, y0, y1) = if let Some(a) = side(v, t(&s["entry"])) {
        (
            0,
            n(&v["w"]) - w,
            n(&a[1]) + gap,
            n(&a[1]) + n(&a[2]) - gap - d,
        )
    } else {
        (
            n(&v["left"]) + gap,
            n(&v["left"]) + n(&v["door"]) - gap - w,
            0,
            n(&v["d"]) - d,
        )
    };
    need(x0 <= x1 && y0 <= y1, "寸法が開口・荷室を超えます")?;
    bx["x"] = json!(n(&bx["x"]).clamp(x0, x1));
    bx["y"] = json!(n(&bx["y"]).clamp(y0, y1));
    Ok(())
}
pub struct Search {
    worker: Worker,
    _message: Closure<dyn FnMut(MessageEvent)>,
    _failure: Closure<dyn FnMut(Event)>,
    pins: Vec<V>,
    results: Vec<V>,
    failure: String,
}
impl Drop for Search {
    fn drop(&mut self) {
        self.worker.set_onmessage(None);
        self.worker.set_onerror(None);
        self.worker.terminate()
    }
}
#[wasm_bindgen]
pub fn trials(data: &str, send: &js_sys::Function) -> Result<(), JsValue> {
    let mut j = parse(data)?;
    for trial in 0..n(&j["budget"]).clamp(1, 60) {
        j["trial"] = json!(trial);
        let c = solve(&j).unwrap_or_else(|s| json!({"error":s}));
        send.call1(&JsValue::NULL, &json!([trial, c]).to_string().into())?;
        if c["error"].is_string() {
            break;
        }
    }
    Ok(())
}
impl App {
    pub fn remember(&mut self) {
        self.undo.push((self.s.clone(), self.sel));
        if self.undo.len() > 20 {
            self.undo.remove(0);
        }
    }
    pub fn calculate(&mut self, priority: Vec<V>) -> R {
        self.require_editor()?;
        let mut j = job(&self.s);
        j["priority"] = json!(priority);
        let pins = priority.iter().map(|b| b["i"].clone()).collect::<Vec<_>>();
        let opts = WorkerOptions::new();
        opts.set_type(WorkerType::Module);
        let worker = Worker::new_with_options("thread.js?v=0.5.5-3", &opts).map_err(js_error)?;
        let message = Closure::wrap(Box::new(move |msg: MessageEvent| {
            event(move |a| {
                let v = parse(&msg.data().as_string().ok_or("探索応答不正")?)?;
                a.receive(id(&v[0]), v[1].clone())
            })
        }) as Box<dyn FnMut(MessageEvent)>);
        let failure = Closure::wrap(Box::new(move |_: Event| {
            event(|a| {
                a.worker = None;
                a.render();
                Err("探索用 Worker を起動できません".into())
            })
        }) as Box<dyn FnMut(Event)>);
        worker.set_onmessage(Some(message.as_ref().unchecked_ref()));
        worker.set_onerror(Some(failure.as_ref().unchecked_ref()));
        worker
            .post_message(&j.to_string().into())
            .map_err(js_error)?;
        self.invalidate_plan();
        if pins.is_empty() {
            if !self.current().is_null() {
                self.remember()
            }
            self.s["choices"] = json!([]);
            self.s["selected"] = json!(0);
            sync_active_dispatch(&mut self.s);
            self.dirty = true
        }
        self.worker = Some(Search {
            worker,
            _message: message,
            _failure: failure,
            pins,
            results: vec![],
            failure: String::new(),
        });
        self.page = 0;
        self.reset_step();
        self.sel = None;
        close();
        self.render();
        Ok(())
    }
    fn receive(&mut self, trial: usize, mut c: V) -> R {
        let Some(work) = self.worker.as_mut() else {
            return Ok(());
        };
        if let Some(msg) = c["error"].as_str() {
            self.worker = None;
            self.render();
            let _ = el("#body").insert_adjacent_html(
                "afterbegin",
                &format!("<section class='pad error'>{}</section>", esc(msg)),
            );
            return Ok(());
        }
        if !work.pins.is_empty() && !full(&c) {
            work.failure = "制約または未積載を確認してください".into()
        } else {
            c["trial"] = json!(trial);
            c["pins"] = json!(work.pins);
            rank(&mut work.results, c, !work.pins.is_empty())
        }
        let budget = id(&self.s["budget"]);
        text("#progress", &format!("探索中 {} / {budget}", trial + 1));
        if trial + 1 == budget {
            self.finish_search(false)
        }
        Ok(())
    }
    pub fn finish_search(&mut self, cancel: bool) {
        let Some(mut work) = self.worker.take() else {
            return;
        };
        if work.pins.is_empty() || !cancel && !work.results.is_empty() {
            if cancel {
                for c in &mut work.results {
                    c["state"] = json!("cancelled")
                }
            }
            if !work.pins.is_empty() {
                self.remember()
            }
            self.last_action = if cancel {
                "探索を中断しました".into()
            } else if !work.pins.is_empty() {
                format!(
                    "先積み {} 点を優先して再配置しました（候補 {} 案）",
                    work.pins.len(),
                    work.results.len()
                )
            } else {
                format!("全体を自動配置しました（候補 {} 案）", work.results.len())
            };
            self.s["choices"] = json!(work.results);
            self.s["selected"] = json!(0);
            sync_active_dispatch(&mut self.s);
            self.dirty = true
        } else if !cancel {
            toast(&format!("元の配置を維持しました。{}", work.failure))
        }
        self.render()
    }
    pub fn commit_edit(&mut self, i: Option<usize>, mut c: V, allow: bool) -> R {
        self.require_editor()?;
        audit(&self.s, &mut c)?;
        if c["report"]["hard"] != true && !allow {
            html(
                "#editWarning",
                &format!(
                    "<b class='bad'>条件違反のため変更を反映していません</b>{}",
                    self.issues(&c)
                ),
            );
            let _ = el("#draft").remove_attribute("hidden");
            return Ok(());
        }
        let mut choices = arr(&self.s["choices"]).to_vec();
        if self.current()["manual"] == true {
            choices.remove(id(&self.s["selected"]));
        }
        c.as_object_mut().unwrap().remove("trial");
        c["manual"] = json!(true);
        c["state"] = json!("manual");
        choices.insert(0, c);
        choices.truncate(6);
        self.invalidate_plan();
        self.remember();
        self.s["choices"] = json!(choices);
        self.s["selected"] = json!(0);
        sync_active_dispatch(&mut self.s);
        self.dirty = true;
        self.page = 0;
        self.reset_step();
        self.sel = i;
        close();
        self.render();
        Ok(())
    }
    pub fn compact(&mut self) -> R {
        let c = self.current();
        let boxes = &c["plan"]["boxes"];
        need(
            !arr(boxes).is_empty() && arr(&c["report"]["missing"]).is_empty(),
            "全数を配置してください",
        )?;
        let mut j = job(&self.s);
        j["priority"] = boxes.clone();
        let mut packed = solve(&j)?;
        let axis = if self.wing() { "y" } else { "x" };
        need(
            full(&packed)
                && arr(boxes).iter().all(|b| {
                    let p = box_for(&packed, id(&b["i"]));
                    p[axis] == b[axis] && p["r"] == b["r"]
                }),
            "並びを保ったまま詰められません。元の配置を維持しました",
        )?;
        packed["pins"] = json!(arr(&c["pins"]));
        let extent = n(&packed["report"]["extent"]);
        self.last_action = format!(
            "並びと向きを保って詰めました（{} {} mm）",
            self.axis(),
            num(extent)
        );
        self.commit_edit(self.sel, packed, false)?;
        toast(&format!(
            "並びを維持して再検証しました。{} {} mm",
            self.axis(),
            num(extent)
        ));
        Ok(())
    }
    pub fn placement(&mut self, i: usize, bx: V) -> R {
        let mut c = self.current().clone();
        let u = &units(&self.s)[i];
        let key = txt(&u["key"]);
        let (x, y, deg) = (n(&bx["x"]), n(&bx["y"]), n(&bx["r"]) * 90);
        update(&mut c, bx);
        pin(&mut c, i);
        self.last_action = format!("{key} を X {x} / Y {y} mm・{deg}° に移動（先積みに追加）");
        self.commit_edit(Some(i), c, true)
    }
    pub fn turn(&mut self, i: usize) -> R {
        let mut bx = box_for(self.current(), i).clone();
        need(!bx.is_null(), "未積載です")?;
        let u = &units(&self.s)[i];
        rotate(u, &mut bx)?;
        clamp(&self.s, u, &mut bx)?;
        self.placement(i, bx)
    }
    pub fn move_dialog(&self, i: usize) -> R {
        let c = self.current();
        let bx = box_for(c, i);
        need(!bx.is_null(), "未積載です")?;
        let u = &units(&self.s)[i];
        let mut s = format!(
            "<p>{}　{} kg　{}</p><div class='form'>",
            e(&u["variant"]),
            kg(n(&u["g"])),
            e(&u["notes"])
        );
        for (k, title) in [("x", "右 X mm"), ("y", "後方 Y mm")] {
            s += &label(title, field(k, &bx[k], "number"))
        }
        s += &label(
            "回転",
            options(
                "r",
                &txt(&bx["r"]),
                arr(&u["rot"])
                    .iter()
                    .map(|x| (txt(x), format!("{}°", n(x) * 90))),
            ),
        );
        for (k, title) in PHASE.iter().enumerate() {
            s += &label(
                title,
                field(
                    &format!("o{k}"),
                    arr(&c["plan"]["order"][k])
                        .iter()
                        .position(|x| id(x) == i)
                        .unwrap()
                        + 1,
                    "number",
                ),
            )
        }
        s+="</div><p>位置と回転を指定し、経路を再検証できます。先積みは開口の反対側へ寄せます。</p>";
        s += &b(
            &format!("unload:{i}"),
            "この1点を荷室から下ろす（パレットへ戻す）",
        );
        s += &b(&format!("pin:{i}"), "先積みに追加（仮配置）");
        s += &btn(
            &format!("rotatePack:{i}"),
            "回転を固定して全体を再配置",
            "priority-action",
        );
        s += &format!("<div id='editWarning'>{}</div>", self.issues(c));
        modal(
            &format!("{}　{}", t(&u["key"]), t(&u["name"])),
            s,
            format!(
                "{}{}<span id='draft' hidden>{}</span>",
                b(&format!("pick:{i}"), "図で強調"),
                btn(&format!("adjust:{i}"), "位置・順序を再検証", "primary"),
                b(&format!("draft:{i}"), "違反を残して仮配置に反映")
            ),
        );
        Ok(())
    }
    pub fn adjust(&mut self, action: &str, i: usize) -> R {
        let mut c = self.current().clone();
        let mut bx = box_for(&c, i).clone();
        for k in ["x", "y", "r"] {
            bx[k] = json!(int(k)?)
        }
        need(
            range(&bx["x"], -100000, 100000)
                && range(&bx["y"], -100000, 100000)
                && range(&bx["r"], 0, 3),
            "配置データ不正",
        )?;
        update(&mut c, bx);
        match action {
            "pin" | "rotatePack" => pin(&mut c, i),
            "unpin" => {
                c["pins"] = json!(arr(&c["pins"])
                    .iter()
                    .filter(|x| id(x) != i)
                    .collect::<Vec<_>>());
            }
            _ => {
                for k in 0..2usize {
                    let pos = int(&format!("o{k}"))?;
                    let seq = c["plan"]["order"][k].as_array_mut().unwrap();
                    need((1..=seq.len() as i64).contains(&pos), "順番が範囲外")?;
                    seq.retain(|x| id(x) != i);
                    seq.insert(pos as usize - 1, json!(i))
                }
            }
        }
        if action == "rotatePack" {
            return self.repack(&c);
        }
        let key = txt(&units(&self.s)[i]["key"]);
        self.last_action = if action == "pin" {
            format!("{key} を先積みに追加しました（仮配置）")
        } else if action == "draft" {
            format!("{key} を違反を残したまま仮配置に反映しました")
        } else {
            format!("{key} の位置・向き・順序を更新して再検証しました")
        };
        self.commit_edit(Some(i), c, action != "adjust")
    }
    pub fn repack(&mut self, c: &V) -> R {
        let pins = arr(&c["pins"]);
        need(!pins.is_empty(), "先積みを指定してください")?;
        self.calculate(
            arr(&c["plan"]["boxes"])
                .iter()
                .filter(|b| pins.contains(&b["i"]))
                .cloned()
                .collect(),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotate_skips_disallowed_angles() {
        let u = json!({"w":1000,"d":600,"h":500,"rot":[0,2]});
        let mut bx = json!({"i":0,"x":100,"y":200,"z":0,"r":0});
        rotate(&u, &mut bx).unwrap();
        assert_eq!(bx, json!({"i":0,"x":100,"y":200,"z":0,"r":2}));
        rotate(&u, &mut bx).unwrap();
        assert_eq!(bx, json!({"i":0,"x":100,"y":200,"z":0,"r":0}));
        let u2 = json!({"w":1000,"d":600,"h":500,"rot":[0,1,3]});
        rotate(&u2, &mut bx).unwrap();
        assert_eq!(bx, json!({"i":0,"x":300,"y":0,"z":0,"r":1}));
        rotate(&u2, &mut bx).unwrap();
        assert_eq!(bx, json!({"i":0,"x":300,"y":0,"z":0,"r":3}));
        let fixed = json!({"w":1000,"d":600,"h":500,"rot":[0]});
        bx["r"] = json!(0);
        assert!(rotate(&fixed, &mut bx).is_err());
    }
}
