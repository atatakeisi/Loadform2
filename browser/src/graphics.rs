use super::*;
use planning::box_for;
use web_sys::{HtmlCanvasElement, WebGlRenderingContext as Gl};
type Point = [f64; 3];
const PALETTE: [u32; 8] = [
    0x487beb, 0x16ab9b, 0x72aa60, 0x9865d9, 0x6872ad, 0x3caad4, 0x64768b, 0xa967ae,
];
pub fn color(u: &V) -> u32 {
    PALETTE[id(&u["n"]) % PALETTE.len()]
}
fn point(v: &V) -> Point {
    [0, 1, 2].map(|i: usize| n(&v[i]) as f64)
}
fn local(mut p: Point, u: &V, r: i64) -> Point {
    let [mut w, mut d, _] = size(u, 0).map(|x| x as f64);
    for _ in 0..r {
        p = [d - p[1], p[0], p[2]];
        std::mem::swap(&mut w, &mut d)
    }
    p
}
#[derive(Clone, Copy)]
pub struct Camera {
    pub yaw: f64,
    pub pitch: f64,
    pub zoom: f64,
}
impl Camera {
    pub fn new(right: bool) -> Self {
        Self {
            yaw: if right { 0.958 } else { -0.958 },
            pitch: 0.558,
            zoom: 1.,
        }
    }
    fn project(self, v: &V, w: f64, h: f64) -> Projection {
        let [x, y, z] = size(v, 0).map(|n| n as f64);
        let scale = self.zoom
            * (w / ((0.84 * y + 0.56 * x) * 1.28))
                .min(h / ((0.51 * x + 0.35 * y + 0.86 * z) * 1.09));
        Projection {
            camera: self,
            center: [x / 2., y / 2., z * 0.28],
            scale,
            w,
            h,
            depth: x.max(y).max(z) * 4.,
        }
    }
}
struct Projection {
    camera: Camera,
    center: Point,
    scale: f64,
    w: f64,
    h: f64,
    depth: f64,
}
impl Projection {
    fn project(&self, p: Point) -> Point {
        let [x, y, z] = [0, 1, 2].map(|i| p[i] - self.center[i]);
        let (s, c) = self.camera.yaw.sin_cos();
        let (a, b) = self.camera.pitch.sin_cos();
        let forward = s * x + c * y;
        [
            self.w / 2. + self.scale * (c * x - s * y),
            self.h / 2. + self.scale * (a * forward - b * z),
            -(b * forward + a * z) / self.depth,
        ]
    }
    fn delta(&self, x: f64, y: f64) -> [f64; 2] {
        let (s, c) = self.camera.yaw.sin_cos();
        let y = y / self.camera.pitch.sin();
        [(c * x + s * y) / self.scale, (c * y - s * x) / self.scale]
    }
    fn floor(&self, x: f64, y: f64) -> [f64; 2] {
        // At z=0 the projected origin already includes the camera's height offset.
        let [ox, oy, _] = self.project([0.; 3]);
        self.delta(x - ox, y - oy)
    }
    fn pick(&self, x: f64, y: f64, p: Point, d: Point) -> Option<f64> {
        // Ray / axis-aligned box intersection, using the same orthographic view as the GPU.
        let [dx, dy] = self.delta(x - self.w / 2., y - self.h / 2.);
        let origin = [self.center[0] + dx, self.center[1] + dy, self.center[2]];
        let (s, c) = self.camera.yaw.sin_cos();
        let (a, b) = self.camera.pitch.sin_cos();
        let ray = [s * b, c * b, a];
        let mut lo = f64::NEG_INFINITY;
        let mut hi = f64::INFINITY;
        for i in 0..3 {
            let q = p[i] - origin[i];
            if ray[i].abs() < 1e-9 {
                if q > 0. || q + d[i] < 0. {
                    return None;
                }
            } else {
                let x = q / ray[i];
                let y = (q + d[i]) / ray[i];
                lo = lo.max(x.min(y));
                hi = hi.min(x.max(y))
            }
        }
        (lo <= hi).then_some(hi)
    }
}
#[derive(Default)]
struct Mesh {
    tris: Vec<f32>,
    lines: Vec<f32>,
}
impl Mesh {
    fn vertex(buf: &mut Vec<f32>, p: Point, rgb: u32, light: f32) {
        buf.extend(p.map(|x| x as f32));
        for shift in [16, 8, 0] {
            buf.push(((rgb >> shift) & 255) as f32 / 255. * light)
        }
    }
    fn line(&mut self, a: Point, b: Point, color: u32) {
        for p in [a, b] {
            Self::vertex(&mut self.lines, p, color, 1.)
        }
    }
    fn block(&mut self, p: Point, d: Point, color: u32, edge: u32) {
        let corners: [Point; 8] = std::array::from_fn(|i| {
            std::array::from_fn(|j| p[j] + if i & (1 << j) == 0 { 0. } else { d[j] })
        });
        for (axis, face) in [
            [0, 2, 6, 4],
            [1, 3, 7, 5],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
            [0, 1, 3, 2],
            [4, 5, 7, 6],
        ]
        .iter()
        .enumerate()
        {
            let light = [0.83, 0.71, 0.65, 0.76, 0.57, 1.][axis];
            for i in [0, 1, 2, 0, 2, 3] {
                Self::vertex(&mut self.tris, corners[face[i]], color, light)
            }
        }
        for i in 0..8 {
            for bit in [1, 2, 4] {
                if i & bit == 0 {
                    self.line(corners[i], corners[i | bit], edge)
                }
            }
        }
    }
}
pub struct Gpu {
    gl: Gl,
    pub canvas: HtmlCanvasElement,
}
impl Gpu {
    fn new() -> Option<Self> {
        let canvas: HtmlCanvasElement = doc().create_element("canvas").ok()?.unchecked_into();
        let opts = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&opts, &"preserveDrawingBuffer".into(), &true.into());
        let gl: Gl = canvas
            .get_context_with_context_options("webgl", &opts)
            .ok()??
            .dyn_into()
            .ok()?;
        let prog = gl.create_program()?;
        for (kind,source)in [(Gl::VERTEX_SHADER,"attribute vec3 position; attribute vec3 tint; varying vec3 col; void main(){gl_Position=vec4(position,1.0);col=tint;}"),(Gl::FRAGMENT_SHADER,"precision mediump float; varying vec3 col; void main(){gl_FragColor=vec4(col,1.0);}")]{let shader=gl.create_shader(kind)?;gl.shader_source(&shader,source);gl.compile_shader(&shader);gl.attach_shader(&prog,&shader)}
        gl.link_program(&prog);
        if !gl.get_program_parameter(&prog, Gl::LINK_STATUS).as_bool()? {
            return None;
        }
        gl.use_program(Some(&prog));
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&gl.create_buffer()?));
        for (name, offset) in [("position", 0), ("tint", 12)] {
            let i = gl.get_attrib_location(&prog, name) as u32;
            gl.enable_vertex_attrib_array(i);
            gl.vertex_attrib_pointer_with_i32(i, 3, Gl::FLOAT, false, 24, offset)
        }
        gl.enable(Gl::DEPTH_TEST);
        gl.depth_func(Gl::LEQUAL);
        gl.enable(Gl::POLYGON_OFFSET_FILL);
        gl.polygon_offset(1., 1.);
        canvas
            .set_attribute("style", "touch-action:none;cursor:grab")
            .ok()?;
        canvas.set_attribute("aria-label", "3D 積載図").ok()?;
        Some(Self { gl, canvas })
    }
    fn render(&self, proj: &Projection, mesh: Mesh) {
        let scale = win().device_pixel_ratio().min(2.);
        let (w, h) = ((proj.w * scale) as u32, (proj.h * scale) as u32);
        if self.canvas.width() != w || self.canvas.height() != h {
            self.canvas.set_width(w);
            self.canvas.set_height(h)
        }
        let gl = &self.gl;
        gl.viewport(0, 0, w as i32, h as i32);
        gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT);
        for (mode, mut verts) in [(Gl::TRIANGLES, mesh.tris), (Gl::LINES, mesh.lines)] {
            for v in verts.as_chunks_mut::<6>().0 {
                let [x, y, z] = proj.project([v[0] as f64, v[1] as f64, v[2] as f64]);
                v[0] = (2. * x / proj.w - 1.) as f32;
                v[1] = (1. - 2. * y / proj.h) as f32;
                v[2] = z as f32
            }
            let data = js_sys::Float32Array::from(&verts[..]);
            gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &data, Gl::STREAM_DRAW);
            gl.draw_arrays(mode, 0, (verts.len() / 6) as i32)
        }
    }
}
impl App {
    fn box_color(&self, u: &V, i: usize, selected: bool) -> u32 {
        if arr(&self.current()["report"]["issues"])
            .iter()
            .any(|issue| match t(&issue[0]) {
                "OVERLAP" | "SPACING" | "BLOCKED" | "STRICT" => {
                    id(&issue[1]) == i || id(&issue[2]) == i
                }
                "MASS" | "UNSUPPORTED" => false,
                _ => id(&issue[1]) == i,
            })
        {
            0xe54748
        } else if selected {
            0x95e6f9
        } else {
            color(u)
        }
    }
    fn projection(&self) -> Option<Projection> {
        let c = &self.gpu.as_ref()?.canvas;
        let (w, h) = (c.client_width(), c.client_height());
        if w < 1 || h < 1 {
            return None;
        }
        Some(self.camera.project(truck(&self.s), w as f64, h as f64))
    }
    pub fn draw(&mut self) {
        if find("#scene").is_none() {
            return;
        }
        if self.view == 0 && self.gpu.is_none() {
            self.gpu = Gpu::new();
            if self.gpu.is_none() {
                self.view = 1;
                toast("WebGL が使えないため上面図を表示します");
                self.render();
                return;
            }
        }
        if self.view != 0 {
            self.svg();
            return;
        }
        let gpu = self.gpu.as_ref().unwrap();
        if !gpu.canvas.is_connected() {
            let _ = el("#scene").append_child(&gpu.canvas);
            let _ = el("#scene")
                .insert_adjacent_html("beforeend", "<div id='tags' aria-hidden='true'></div>");
        }
        let Some(proj) = self.projection() else {
            return;
        };
        let v = truck(&self.s);
        let [w, d, h] = size(v, 0).map(|x| x as f64);
        let mut mesh = Mesh::default();
        mesh.block([0., 0., -65.], [w, d, 60.], 0xe0e9f2, 0x607990);
        for x in (0..w as i64).step_by(500) {
            mesh.line([x as f64, 0., 0.], [x as f64, d, 0.], 0xb6c5d3)
        }
        for y in (0..d as i64).step_by(500) {
            mesh.line([0., y as f64, 0.], [w, y as f64, 0.], 0xb6c5d3)
        }
        for x in [0., w] {
            for y in [0., d] {
                mesh.line([x, y, 0.], [x, y, h], 0x899caf);
                mesh.line([0., y, h], [w, y, h], 0x899caf)
            }
            mesh.line([x, 0., h], [x, d, h], 0x899caf)
        }
        let entry = t(&self.s["entry"]);
        let (base, end, high, c) = if let Some(row) = side(v, entry) {
            let x = if entry == "左側" { 0. } else { w };
            let y = n(&row[1]) as f64;
            (
                [x, y, 0.],
                [x, y + n(&row[2]) as f64, 0.],
                n(&row[3]) as f64,
                0x00866a,
            )
        } else {
            let x = n(&v["left"]) as f64;
            (
                [x, d, 0.],
                [x + n(&v["door"]) as f64, d, 0.],
                n(&v["high"]) as f64,
                0x2459eb,
            )
        };
        for p in [base, end] {
            mesh.block(p, [20., 20., high], c, c)
        }
        for z in [0., high] {
            mesh.block(
                [base[0], base[1], z],
                [
                    (end[0] - base[0]).max(20.),
                    (end[1] - base[1]).max(20.),
                    22.,
                ],
                c,
                c,
            )
        }
        for (bi, b) in arr(&v["blocks"]).iter().enumerate() {
            let (_, kind, bh_opt, _, _) = obstacle_info(v, bi);
            let bh = bh_opt.map(|hv| (hv as f64).min(h)).unwrap_or(h);
            let (fill, edge) = match kind.as_str() {
                "タイヤハウス" => (0xa0702a, 0x5c3c0e),
                "座席" => (0x6b5094, 0x3b2360),
                "棚" => (0x2b7a7c, 0x104749),
                "仕切り" => (0x4b5b6e, 0x223040),
                _ => (0x748397, 0x293d57),
            };
            mesh.block(
                [n(&b[0]) as f64, n(&b[1]) as f64, 0.],
                [n(&b[2]) as f64, n(&b[3]) as f64, bh],
                fill,
                edge,
            )
        }
        let a = units(&self.s);
        let mut tags = String::new();
        let mut labels = Vec::new();
        for bx in self.boxes() {
            let i = id(&bx["i"]);
            let u = &a[i];
            let r = n(&bx["r"]);
            let dims = size(u, r).map(|n| n as f64);
            let mut p = [n(&bx["x"]) as f64, n(&bx["y"]) as f64, 0.];
            let selected = self.active() == Some(i);
            if selected && self.playing {
                let f = if self.phase == 0 {
                    1. - self.path
                } else {
                    self.path
                };
                match entry {
                    "左側" => p[0] += (-dims[0] - p[0]) * f,
                    "右側" => p[0] += (w - p[0]) * f,
                    _ => p[1] += (d - p[1]) * f,
                }
            }
            let edge = if selected { 0xd15311 } else { 0x233d57 };
            mesh.block(p, dims, self.box_color(u, i, selected), edge);
            for g in arr(&u["handles"]).iter().chain(arr(&u["casters"])) {
                let pos = local(point(&g["p"]), u, r);
                let marker = std::array::from_fn(|j| p[j] + pos[j] - 30.);
                mesh.block(
                    marker,
                    [60.; 3],
                    if g["face"].is_null() {
                        0x1b2d41
                    } else {
                        0xffffff
                    },
                    edge,
                )
            }
            if self.labels && (a.len() <= 45 || selected) {
                let [x, y, _] = proj.project([p[0] + dims[0] / 2., p[1] + dims[1] / 2., dims[2]]);
                labels.push((!selected, x, y, t(&u["key"])));
            }
        }
        // Reserve the active label first. Keep crowded labels close to their anchors.
        labels.sort_by_key(|v| v.0);
        let mut placed: Vec<(f64, f64, f64)> = vec![];
        for (_, x, y, key) in labels {
            let half = key.len() as f64 * 4.1 + 5.;
            for dy in [0., -21., 21., -42., 42.] {
                let top = y + dy;
                if placed
                    .iter()
                    .any(|&(a, b, w)| (x - a).abs() < half + w && (top - b).abs() < 20.)
                {
                    continue;
                }
                placed.push((x, top, half));
                tags += &format!(
                    "<span style='left:{x:.1}px;top:{top:.1}px'>{}</span>",
                    esc(key)
                );
                break;
            }
        }
        gpu.render(&proj, mesh);
        html("#tags", &tags);
    }
    fn boxes(&self) -> Vec<&V> {
        let mut boxes = vec![];
        for (pos, x) in self.seq().iter().enumerate() {
            if let Some(p) = self.step {
                if self.phase == 0 && pos > p
                    || self.phase == 1 && (pos < p || pos == p && self.finished)
                {
                    continue;
                }
            }
            let i = id(x);
            let mut bx = box_for(self.current(), i);
            if let Some(d) = &self.drag {
                if d.item == Some(i) && d.moved {
                    bx = &d.bx
                }
            }
            boxes.push(bx)
        }
        boxes
    }
    pub fn hit(&self, x: f64, y: f64) -> Option<usize> {
        let proj = self.projection()?;
        let a = units(&self.s);
        self.boxes()
            .iter()
            .filter_map(|b| {
                let i = id(&b["i"]);
                let p = [n(&b["x"]) as f64, n(&b["y"]) as f64, 0.];
                proj.pick(x, y, p, size(&a[i], n(&b["r"])).map(|x| x as f64))
                    .map(|depth| (depth, i))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|p| p.1)
    }
    pub fn delta(&self, x: f64, y: f64) -> [f64; 2] {
        self.projection().map(|p| p.delta(x, y)).unwrap_or([0.; 2])
    }
    pub fn drop_point(&self, x: f64, y: f64) -> Option<[f64; 2]> {
        let area = find("#scene > canvas, #scene > svg")?.get_bounding_client_rect();
        let (x, y) = (x - area.left(), y - area.top());
        if !(0.0..=area.width()).contains(&x) || !(0.0..=area.height()).contains(&y) {
            return None;
        }
        if self.view == 0 {
            return Some(self.projection()?.floor(x, y));
        }
        // SVG preserveAspectRatio defaults to xMidYMid meet, including letterboxing.
        let (w, h, f) = self.svg_size();
        let scale = (area.width() / (w + 6 * f) as f64).min(area.height() / (h + 6 * f) as f64);
        let x = (x - area.width() / 2.) / scale + w as f64 / 2.;
        let y = (y - area.height() / 2.) / scale + h as f64 / 2.;
        Some(match self.view {
            1 => [x, y],
            2 => [n(&truck(&self.s)["w"]) as f64 / 2., x],
            _ => [x, n(&truck(&self.s)["d"]) as f64],
        })
    }
    fn svg_size(&self) -> (i64, i64, i64) {
        let [w, d, h] = size(truck(&self.s), 0);
        let (w, h) = match self.view {
            1 => (w, d),
            2 => (d, h),
            _ => (w, h),
        };
        (w, h, (w.max(h) / 42).max(1))
    }
    fn svg(&self) {
        let v = truck(&self.s);
        let (i, j) = match self.view {
            1 => (0, 1),
            2 => (1, 2),
            _ => (0, 2),
        };
        let (w, h, f) = self.svg_size();
        let entry = t(&self.s["entry"]);
        let mut s=format!("<svg viewBox='{} {} {} {}'><rect width='{w}' height='{h}' fill='#eef2f8' stroke='#485a75' stroke-width='12'/><g text-anchor='middle' font-size='{f}'><text x='{}' y='-{}'>{}　{w} mm</text><text x='{}' y='{}'>{}　{h} mm</text></g>",-3*f,-3*f,w+6*f,h+6*f,w/2,f,if j==1{"前方"}else{VIEWS[self.view]},w/2,h+f*2,if j==1{format!("{entry}開口　奥行")}else{"高さ".into()});
        for x in (500..w).step_by(500) {
            s += &format!("<path d='M{x} 0v{h}' stroke='#ccd5de' stroke-width='5'/>")
        }
        for b in arr(&v["blocks"]) {
            let x = n(&b[i]);
            let y = if j == 1 { n(&b[1]) } else { 0 };
            let width = n(&b[i + 2]);
            let height = if j == 1 { n(&b[3]) } else { h };
            s +=
                &format!("<rect x='{x}' y='{y}' width='{width}' height='{height}' fill='#8993a5'/>")
        }
        let a = units(&self.s);
        let mut boxes = self.boxes();
        boxes.sort_by_key(|b| {
            if self.view == 2 {
                n(&b["x"]) * if entry == "右側" { 1 } else { -1 }
            } else {
                n(&b["y"])
            }
        });
        for b in boxes {
            let k = id(&b["i"]);
            let u = &a[k];
            let r = n(&b["r"]);
            let d = size(u, r);
            let p = [n(&b["x"]), n(&b["y"]), 0];
            let x = p[i];
            let y = if j == 2 { h - d[j] } else { p[j] };
            s+=&format!("<g data-pick='{k}' data-do='pick:{k}' style='cursor:pointer'><rect x='{x}' y='{y}' width='{}' height='{}' fill='#{:06x}' stroke='{}' stroke-width='12'/>",d[i],d[j],self.box_color(u,k,false),if self.sel==Some(k){"#172133"}else{"white"});
            for g in arr(&u["handles"]).iter().chain(arr(&u["casters"])) {
                let q = local(point(&g["p"]), u, r);
                s += &format!(
                    "<circle cx='{}' cy='{}' r='32' stroke='#172133' stroke-width='9' fill='{}'/>",
                    p[i] + q[i] as i64,
                    if j == 2 {
                        h - q[j] as i64
                    } else {
                        p[j] + q[j] as i64
                    },
                    if g["face"].is_null() {
                        "#172133"
                    } else {
                        "white"
                    }
                )
            }
            if self.labels {
                let font = f
                    .min(d[j] / 2)
                    .min((d[i] * 14) / (10 * t(&u["key"]).len() as i64));
                s+=&format!("<text text-anchor='middle' x='{}' y='{}' font-size='{font}' fill='#172133'>{}</text>",x+d[i]/2,y+d[j]/2+font/3,e(&u["key"]))
            }
            s += "</g>"
        }
        if let Some(a) = side(v, entry) {
            if self.view == 1 {
                s += &format!(
                    "<path d='M{} {}v{}' stroke='#00866a' stroke-width='36'/>",
                    if entry == "右側" { w } else { 0 },
                    a[1],
                    a[2]
                )
            } else if self.view == 2 {
                s+=&format!("<rect x='{}' y='{}' width='{}' height='{}' fill='none' stroke='#00866a' stroke-width='24'/>",a[1],h-n(&a[3]),a[2],a[3])
            }
        } else if self.view == 3 {
            s+=&format!("<rect x='{}' y='{}' width='{}' height='{}' fill='none' stroke='#2f66cb' stroke-width='20' stroke-dasharray='55 30'/>",v["left"],h-n(&v["high"]),v["door"],v["high"])
        }
        html("#scene", &(s + "</svg>"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn floor_inverts_rotated_orthographic_projection() {
        let s = parse(SAMPLE).unwrap();
        for (yaw, pitch, zoom) in [(-0.958, 0.558, 1.), (1.1, 0.08, 0.3), (3.2, 1.56, 6.)] {
            let p = Camera { yaw, pitch, zoom }.project(truck(&s), 897., 545.);
            for point in [[0., 0., 0.], [1245., 3321., 0.], [2350., 6200., 0.]] {
                let [x, y, _] = p.project(point);
                let [a, b] = p.floor(x, y);
                assert!((a - point[0]).abs() < 1e-7 && (b - point[1]).abs() < 1e-7);
            }
        }
    }
}
