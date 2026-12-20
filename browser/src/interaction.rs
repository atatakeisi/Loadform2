use super::*;
use graphics::Camera;
use planning::{box_for, rotate, update};
use web_sys::PointerEvent;
pub struct Drag {
    pub item: Option<usize>,
    pub bx: V,
    pub moved: bool,
    origin: [f64; 2],
    base: V,
    camera: Camera,
    pointer: i32,
}
impl App {
    pub fn pointer(&mut self, ev: PointerEvent) -> R {
        let x = ev.client_x() as f64;
        let y = ev.client_y() as f64;
        if ev.type_() == "pointerdown" {
            if self.drag.is_some() || self.playing || ev.button() != 0 {
                return Ok(());
            }
            let Some(gpu) = &self.gpu else { return Ok(()) };
            let canvas = &gpu.canvas;
            if !ev
                .target()
                .is_some_and(|x| x.dyn_ref::<web_sys::HtmlCanvasElement>() == Some(canvas))
            {
                return Ok(());
            }
            let r = canvas.get_bounding_client_rect();
            let item = if self.viewer_only {
                None
            } else {
                self.hit(x - r.left(), y - r.top())
            };
            let bx = item
                .map(|i| box_for(self.current(), i).clone())
                .unwrap_or_default();
            let _ = canvas.set_pointer_capture(ev.pointer_id());
            self.drag = Some(Drag {
                item,
                bx: bx.clone(),
                moved: false,
                origin: [x, y],
                base: bx,
                camera: self.camera,
                pointer: ev.pointer_id(),
            });
            return Ok(());
        }
        let Some(mut drag) = self.drag.take() else {
            return Ok(());
        };
        if ev.pointer_id() != drag.pointer {
            self.drag = Some(drag);
            return Ok(());
        }
        if ev.type_() == "pointercancel" {
            self.render();
            return Ok(());
        }
        if ev.type_() == "pointerup" {
            if let Some(i) = drag.item {
                if drag.moved {
                    return self.placement(i, drag.bx);
                } else if self.sel == Some(i) || self.step.is_some() {
                    return self.move_dialog(i);
                } else {
                    self.sel = Some(i);
                    self.render()
                }
            } else if !drag.moved {
                self.sel = None;
                self.render()
            }
            return Ok(());
        }
        let dx = x - drag.origin[0];
        let dy = y - drag.origin[1];
        if !drag.moved
            && dx.hypot(dy)
                < if ev.pointer_type() == "touch" {
                    10.
                } else {
                    4.
                }
        {
            self.drag = Some(drag);
            return Ok(());
        }
        drag.moved = true;
        if let Some(i) = drag.item {
            if self.step.is_some() {
                toast("「全体」に戻すと移動できます");
                return Ok(());
            }
            let a = units(&self.s);
            let u = &a[i];
            let v = truck(&self.s);
            let [w, d, _] = size(v, 0);
            let [sx, sy] = self.delta(dx, dy);
            let old = size(u, n(&drag.base["r"]));
            let cur = size(u, n(&drag.bx["r"]));
            for (axis, key) in ["x", "y"].into_iter().enumerate() {
                let limit = [w, d][axis] - cur[axis];
                let value = n(&drag.base[key]) as f64
                    + (old[axis] - cur[axis]) as f64 / 2.
                    + [sx, sy][axis];
                let mut best = value.round() as i64;
                let mut dist = if ev.alt_key() {
                    0.
                } else {
                    35f64.min(w.max(d) as f64 / 200.)
                };
                let gap = if (axis == 1) == self.wing() {
                    n(&self.s["gap"])
                } else {
                    0
                };
                let sep = gap.max(n(&self.s["spacing"]));
                let margin = if let Some(s) = side(v, t(&self.s["entry"])) {
                    if axis == 1 {
                        [n(&s[1]) + gap, n(&s[1]) + n(&s[2]) - gap - cur[1]]
                    } else {
                        [0, limit]
                    }
                } else if axis == 0 {
                    [
                        n(&v["left"]) + gap,
                        n(&v["left"]) + n(&v["door"]) - gap - cur[0],
                    ]
                } else {
                    [0, limit]
                };
                let mut snap = |edge: i64| {
                    let dd = (edge as f64 - value).abs();
                    if dd < dist {
                        best = edge;
                        dist = dd
                    }
                };
                for edge in margin {
                    snap(edge)
                }
                for bx in arr(&self.current()["plan"]["boxes"]) {
                    let j = id(&bx["i"]);
                    if i != j {
                        let start = n(&bx[key]);
                        let dim = size(&a[j], n(&bx["r"]))[axis];
                        snap(start - cur[axis] - sep);
                        snap(start + dim + sep);
                        snap(start)
                    }
                }
                drag.bx[key] = json!(best.clamp(0, limit.max(0)));
            }
            self.drag = Some(drag);
            self.drag_preview()?
        } else {
            self.camera.yaw = drag.camera.yaw - dx * 0.008;
            self.camera.pitch = (drag.camera.pitch + dy * 0.008).clamp(0.08, 1.56);
            self.drag = Some(drag);
            self.draw()
        }
        Ok(())
    }
    fn drag_preview(&mut self) -> R {
        let d = self.drag.as_ref().unwrap();
        let bx = &d.bx;
        let i = d.item.unwrap();
        let mut c = self.current().clone();
        update(&mut c, bx.clone());
        audit(&self.s, &mut c)?;
        let a = units(&self.s);
        let r = &c["report"];
        let note = arr(&r["issues"])
            .first()
            .or_else(|| arr(&r["warnings"]).first())
            .map(|x| view::issue(x, &a))
            .unwrap_or("配置・経路の違反なし".into());
        let info = el("#dragInfo");
        let _ = info.remove_attribute("hidden");
        info.set_class_name(if r["hard"] == true { "pass" } else { "bad" });
        text(
            "#dragInfo",
            &format!(
                "{}　X {}　Y {} mm　{}°　{note}",
                t(&a[i]["key"]),
                bx["x"],
                bx["y"],
                n(&bx["r"]) * 90
            ),
        );
        for (j, key) in ["x", "y", "r"].iter().enumerate() {
            text(
                &format!(".orders tr[data-index='{i}'] td:nth-child({})", 4 + j),
                &(n(&bx[*key]) * if j == 2 { 90 } else { 1 }).to_string(),
            )
        }
        self.draw();
        Ok(())
    }
    pub fn key(&mut self, k: &str) -> R {
        if self.viewer_only
            || dialog().open()
            || self.page != 0
            || self.worker.is_some()
            || self.step.is_some()
        {
            return Ok(());
        }
        if k == "Escape" && self.drag.take().is_some() {
            self.render();
            return Ok(());
        }
        if k != "KeyR" {
            return Ok(());
        }
        if let Some(d) = &mut self.drag {
            if let Some(i) = d.item {
                let u = &units(&self.s)[i];
                rotate(u, &mut d.bx)?;
                planning::clamp(&self.s, u, &mut d.bx)?;
                d.moved = true;
                self.drag_preview()?
            }
        } else if let Some(i) = self.sel {
            self.turn(i)?
        }
        Ok(())
    }
    pub fn reset_step(&mut self) {
        self.step = None;
        self.finished = false;
        self.flow = false;
        self.playing = false;
        self.paused = false;
        self.path = 0.;
        self.drag = None
    }
    pub fn play(&mut self, continuous: bool) -> R {
        if self.flow && continuous {
            self.paused = !self.paused;
            self.last_tick = js_sys::Date::now();
            self.render();
            return Ok(());
        }
        need(
            planning::full(self.current()) && !self.seq().is_empty(),
            "全数を検証してから再生してください",
        )?;
        if self.finished || self.step.is_none() {
            self.step = Some(0)
        }
        self.sel = None;
        self.finished = false;
        self.flow = continuous;
        self.playing = true;
        self.paused = false;
        self.path = 0.;
        self.last_tick = js_sys::Date::now();
        self.render();
        Ok(())
    }
    pub fn tick(&mut self) {
        if !self.playing || self.paused {
            return;
        }
        let now = js_sys::Date::now();
        self.path = ((now - self.last_tick) / 1150. + self.path).clamp(0., 1.);
        self.last_tick = now;
        if self.path < 1. {
            self.draw();
            return;
        }
        let next = self.step.unwrap_or(0) + 1;
        if self.flow && next < self.seq().len() {
            self.path = 0.;
            self.step = Some(next)
        } else {
            self.finished = true;
            self.flow = false;
            self.playing = false
        }
        self.render()
    }
}
