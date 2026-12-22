use super::*;
use planning::full;
use std::collections::HashMap;
use web_sys::PointerEvent;

const TRUCK_COLORS: [(&str, &str); 10] = [
    ("#146346", "#e6f7ef"),
    ("#1d4ed8", "#e8f0fe"),
    ("#66518c", "#f3ecfa"),
    ("#526117", "#f4f8dc"),
    ("#0e7490", "#e6f7fa"),
    ("#475569", "#eff3f7"),
    ("#0f766e", "#e6f7f5"),
    ("#4338ca", "#ecebff"),
    ("#6d28d9", "#f4edff"),
    ("#1e40af", "#e8efff"),
];

const ZONE_PRESETS: [(&str, &str, i64, i64, i64); 7] = [
    ("stage", "ステージ", 460, 220, 1),
    ("audience", "客席エリア", 520, 300, 0),
    ("foh", "FOH（PA卓）", 260, 200, 3),
    ("monitor", "モニター・袖", 150, 220, 2),
    ("power", "電源・アンプ", 180, 160, 2),
    ("dock", "搬入口（トラック着け）", 220, 200, 0),
    ("custom", "自由エリア", 240, 180, 0),
];

#[derive(Clone, PartialEq, Eq)]
pub enum VenueSel {
    Item(String),
    Zone(String),
}

pub enum VenueDragKind {
    Item(usize),
    ZoneMove(usize),
    ZoneResize(usize),
    PaletteCard(usize),
}

pub struct VenueDrag {
    pub pointer: i32,
    pub kind: VenueDragKind,
    pub origin: [f64; 2],
    pub start: [i64; 4],
    pub moved: bool,
}

pub struct VenueState {
    pub map_open: bool,
    pub setup_drag: Option<(i32, usize)>,
    pub sel: Option<VenueSel>,
    pub filter_active_only: bool,
    pub show_bg: bool,
    pub zoom: f64,
    pub query: String,
    pub drag: Option<VenueDrag>,
}

impl Default for VenueState {
    fn default() -> Self {
        Self {
            sel: None,
            map_open: false,
            setup_drag: None,
            filter_active_only: false,
            show_bg: true,
            zoom: 1.0,
            query: String::new(),
            drag: None,
        }
    }
}

pub(crate) fn truck_color(idx: usize) -> (&'static str, &'static str) {
    TRUCK_COLORS[idx % TRUCK_COLORS.len()]
}

fn dispatch_index(s: &V, did: &str) -> Option<usize> {
    arr(&s["dispatches"])
        .iter()
        .position(|d| t(&d["id"]) == did)
}

fn dispatch_label(s: &V, idx: usize) -> String {
    arr(&s["dispatches"])
        .get(idx)
        .map(|d| {
            let l = t(&d["label"]).trim();
            if l.is_empty() {
                format!("{}号車", idx + 1)
            } else {
                l.to_string()
            }
        })
        .unwrap_or_else(|| format!("{}号車", idx + 1))
}

fn kind_label(kind: &str) -> &'static str {
    ZONE_PRESETS
        .iter()
        .find(|p| p.0 == kind)
        .map(|p| p.1)
        .unwrap_or("自由エリア")
}

/// Computes deterministic per-placement item labels (e.g. "SP-1〜2") and 3D unit indices.
pub fn item_key_map(s: &V) -> HashMap<String, (String, usize, usize)> {
    let mut out = HashMap::new();
    let unit_order: Vec<String> = arr(&s["units"]).iter().map(|u| txt(&u["id"])).collect();
    let mut base_offset: HashMap<(usize, String), usize> = HashMap::new();
    for (d_idx, d) in arr(&s["dispatches"]).iter().enumerate() {
        let mut cursor = 0usize;
        for uid in &unit_order {
            base_offset.insert((d_idx, uid.clone()), cursor);
            cursor += d["q"].get(uid).map(n).unwrap_or(0).max(0) as usize;
        }
    }
    let mut counters: HashMap<(usize, String), i64> = HashMap::new();
    for it in arr(&s["venue_layout"]["items"]) {
        let iid = txt(&it["id"]);
        let uid = txt(&it["unit_id"]);
        let qty = n(&it["qty"]).max(1);
        let d_idx = dispatch_index(s, t(&it["dispatch_id"])).unwrap_or(0);
        let count = counters.entry((d_idx, uid.clone())).or_insert(0);
        let start = *count + 1;
        let end = *count + qty;
        *count = end;
        let label = if start == end {
            format!("{uid}-{start}")
        } else {
            format!("{uid}-{start}〜{end}")
        };
        let base = base_offset.get(&(d_idx, uid)).copied().unwrap_or(0);
        let unit_idx = base + (start - 1) as usize;
        out.insert(iid, (label, d_idx, unit_idx));
    }
    out
}

fn venue_used_for_unit(s: &V, uid: &str) -> i64 {
    let items = arr(&s["venue_layout"]["items"]);
    if items.is_empty() {
        arr(&s["dispatches"])
            .iter()
            .map(|d| d["q"].get(uid).map(n).unwrap_or(0))
            .sum()
    } else {
        items
            .iter()
            .filter(|it| t(&it["unit_id"]) == uid)
            .map(|it| n(&it["qty"]))
            .sum()
    }
}

fn venue_vb_h(vl: &V) -> f64 {
    let wm = n(&vl["width_m"]).max(1) as f64;
    let dm = n(&vl["depth_m"]).max(1) as f64;
    (1000.0 * dm / wm).clamp(420.0, 1200.0)
}

fn short_text(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else {
        format!(
            "{}…",
            s.chars()
                .take(max_chars.saturating_sub(1))
                .collect::<String>()
        )
    }
}

impl App {
    fn commit_venue(&mut self, mut s: V, sync_items: bool, zero_if_empty: bool) -> R {
        s["venue_layout"]["order_only"] = json!(false);
        let mut changed = vec![];
        if sync_items {
            if zero_if_empty && arr(&s["venue_layout"]["items"]).is_empty() {
                sync_active_dispatch(&mut s);
                let unit_ids: Vec<String> =
                    arr(&s["units"]).iter().map(|u| txt(&u["id"])).collect();
                let active = id(&s["active_dispatch"]);
                if let Some(dispatches) = s["dispatches"].as_array_mut() {
                    for (idx, d) in dispatches.iter_mut().enumerate() {
                        let had_any = unit_ids
                            .iter()
                            .any(|uid| d["q"].get(uid).map(n).unwrap_or(0) > 0);
                        if had_any {
                            let mut map = serde_json::Map::new();
                            for uid in &unit_ids {
                                map.insert(uid.clone(), json!(0));
                            }
                            d["q"] = V::Object(map);
                            d["choices"] = json!([]);
                            d["selected"] = json!(0);
                            changed.push(idx);
                        }
                    }
                }
                load_dispatch(&mut s, active)?;
            } else {
                changed = sync_venue_to_dispatches(&mut s)?;
            }
        }
        s["venue_pending"] = json!(true);
        let next = valid(s)?;
        self.venue_edit = None;
        self.invalidate_plan();
        self.s = next;
        self.dirty = true;
        self.render();
        if !changed.is_empty() {
            let names: Vec<String> = changed
                .iter()
                .map(|&i| dispatch_label(&self.s, i))
                .collect();
            toast(&format!(
                "{} の積載条件を更新しました。再計算してください",
                names.join("・")
            ));
        }
        Ok(())
    }

    pub fn venue_view(&self) -> String {
        let s = &self.s;
        let vl = &s["venue_layout"];
        let is_return = t(&vl["mode"]) == "return";
        let mode_title = if is_return {
            "撤収見取り図（優先順＝撤収・積込順）"
        } else {
            "会場設置見取り図（主軸・優先順＝荷降・設営順）"
        };
        let active_idx = id(&s["active_dispatch"]);
        let active_did = dispatch_id(s);
        let key_map = item_key_map(s);
        let items = arr(&vl["items"]);
        let zones = arr(&vl["zones"]);
        let bg = t(&vl["bg_image"]);
        let has_bg = !bg.is_empty();
        let opacity = n(&vl["bg_opacity"]);
        let wm = n(&vl["width_m"]);
        let dm = n(&vl["depth_m"]);

        // Truck summary strip across top
        let mut truck_strip = String::new();
        for (idx, d) in arr(&s["dispatches"]).iter().enumerate() {
            let (stroke, fill) = truck_color(idx);
            let lbl = dispatch_label(s, idx);
            let plate = dispatch_plate(s, d);
            let count: i64 = arr(&s["units"])
                .iter()
                .map(|u| d["q"].get(t(&u["id"])).map(n).unwrap_or(0))
                .sum();
            let sel = id(&d["selected"]);
            let choice = arr(&d["choices"]).get(sel).unwrap_or(&V::Null);
            let st_html = if count == 0 {
                "<span class='pill'>積荷 0 点</span>"
            } else if choice.is_null() {
                "<span class='notice'>3D 未計算</span>"
            } else if full(choice) {
                "<span class='pass'>3D 検証済</span>"
            } else {
                "<span class='bad'>要調整</span>"
            };
            let action_btn = if !self.viewer_only && count > 0 && choice.is_null() {
                btn(&format!("venueAutoPlan:{idx}"), "3D 自動配置 →", "compact")
            } else {
                btn(&format!("openDispatch:{idx}"), "3D を見る →", "compact")
            };
            truck_strip += &format!(
                "<div class='venue-truck-chip {}' style='--tc:{stroke};--tf:{fill}'>\
                  <span class='venue-truck-dot'></span>\
                  <div class='venue-truck-meta'><b>{}</b><small>{} · {count} 点</small></div>\
                  {st_html}\
                  {action_btn}\
                </div>",
                if idx == active_idx { "active" } else { "" },
                esc(&lbl),
                esc(plate)
            );
        }

        // Toolbar (Editor vs Viewer)
        let mut toolbar = String::new();
        if !self.viewer_only {
            let mut preset_btns = String::new();
            for (idx, (_, label, _, _, _)) in ZONE_PRESETS.iter().enumerate() {
                preset_btns += &btn(
                    &format!("venueAddZone:{idx}"),
                    &format!("＋ {label}"),
                    "compact",
                );
            }
            let bg_controls = if has_bg {
                format!(
                    "{}{}{}<label class='venue-inline-ctl'>透過 <input type='range' name='venueBgOpacity' min='10' max='100' value='{opacity}'></label>",
                    btn("venueUploadBg", "🖼 背景図面を変更", "compact"),
                    btn(
                        "venueToggleBg",
                        if self.venue.show_bg { "背景を隠す" } else { "背景を表示" },
                        "compact"
                    ),
                    btn("venueClearBg", "背景を削除", "compact"),
                )
            } else {
                btn(
                    "venueUploadBg",
                    "🖼 会場図面画像（JPG/PNG）を背景に敷く",
                    "compact",
                )
            };
            toolbar += &format!(
                "<div class='venue-toolbar'>\
                  <div class='venue-tool-row'>\
                    <span class='venue-tool-label'>ゾーン追加：</span>\
                    <div class='tools'>{preset_btns}</div>\
                  </div>\
                  <div class='venue-tool-row'>\
                    <div class='tools'>\
                      <label class='venue-inline-ctl'>会場幅(m) <input type='number' name='venueWidthM' min='1' max='500' value='{wm}' style='width:68px'></label>\
                      <label class='venue-inline-ctl'>奥行(m) <input type='number' name='venueDepthM' min='1' max='500' value='{dm}' style='width:68px'></label>\
                      {}\
                      {bg_controls}\
                      <input type='file' id='venueBgInput' accept='image/jpeg,image/png,image/webp' hidden>\
                      {}\
                    </div>\
                  </div>\
                </div>",
                btn("venueSaveDims", "サイズ反映", "compact") + &b("venueCancelEdit", "入力を取り消す"),
                btn("venuePopulate", "現在の配車から見取り図へ展開", "compact")
            );
        } else if has_bg {
            toolbar += &format!(
                "<div class='venue-toolbar'><div class='tools'>{}</div></div>",
                btn(
                    "venueToggleBg",
                    if self.venue.show_bg {
                        "背景図面を隠す"
                    } else {
                        "背景図面を表示"
                    },
                    "compact"
                )
            );
        }

        // View controls (Filter + Zoom)
        let filter_btn = btn(
            "venueFilterDispatch",
            if self.venue.filter_active_only {
                "全号車を表示"
            } else {
                "選択中の号車だけ強調"
            },
            if self.venue.filter_active_only {
                "primary compact"
            } else {
                "compact"
            },
        );
        let view_controls = format!(
            "<div class='tools'>{filter_btn}{}{}{}</div>",
            btn("venueZoomOut", "−", "compact"),
            btn(
                "venueZoomReset",
                &format!("{}%", (self.venue.zoom * 100.0).round() as i64),
                "compact"
            ),
            btn("venueZoomIn", "＋", "compact"),
        );

        // SVG Canvas
        let svg = self.venue_svg(&key_map, active_did, is_return);
        let zoom_pct = (self.venue.zoom * 100.0).round() as i64;

        // Right Sidebar: Inspector + Palette
        let inspector = self.venue_inspector(&key_map, is_return);
        let palette = if self.viewer_only {
            String::new()
        } else {
            self.venue_palette()
        };

        let hint = if self.viewer_only {
            "閲覧専用です。機材マーカーをタップすると詳細と「3D 積載図で確認」が表示されます。"
        } else {
            "ゾーン枠はドラッグで移動・右下角でサイズ変更できます。右の倉庫パレットから見取り図へドラッグ＆ドロップ（または「＋ 置く」）すると、各号車の積載数・設置場所・荷降ろし順へ自動反映されます。"
        };

        format!(
            "<section class='pad venue-summary-bar'>\
              <div class='bar'>\
                <div><h2>{mode_title}</h2><small>{hint}</small></div>\
                {view_controls}\
              </div>\
              <div class='venue-trucks-strip'>{truck_strip}</div>\
              {toolbar}\
            </section>\
            <div class='venue-layout'>\
              <section class='venue-canvas-card'>\
                <div class='venue-canvas-scroll'>\
                  <div class='venue-canvas-wrap' style='width:{zoom_pct}%'>\
                    {svg}\
                  </div>\
                </div>\
                <div class='venue-canvas-foot bar'>\
                  <small>会場目安：{wm} m × {dm} m　ゾーン {} 件　配置マーカー {} 件</small>\
                  {}\
                </div>\
              </section>\
              <aside class='venue-side'>\
                {inspector}\
                {palette}\
              </aside>\
            </div>\
            <div id='venueGhost' hidden></div>",
            zones.len(),
            items.len(),
            b("print", "印刷 / PDF保存")
        )
    }

    fn venue_svg(
        &self,
        key_map: &HashMap<String, (String, usize, usize)>,
        active_did: &str,
        is_return: bool,
    ) -> String {
        let s = &self.s;
        let vl = &s["venue_layout"];
        let vb_h = venue_vb_h(vl);
        let sy = |y: i64| (y as f64) * vb_h / 1000.0;
        let bg = t(&vl["bg_image"]);
        let op = (n(&vl["bg_opacity"]) as f64 / 100.0).clamp(0.05, 1.0);
        let mut svg = format!(
            "<svg id='venueSvg' viewBox='0 0 1000 {vb_h:.1}' data-vbh='{vb_h:.2}' xmlns='http://www.w3.org/2000/svg'>\
              <defs>\
                <pattern id='vgrid' width='50' height='{:.2}' patternUnits='userSpaceOnUse'>\
                  <path d='M 50 0 L 0 0 0 {:.2}' fill='none' stroke='#d8e2ef' stroke-width='0.9'/>\
                </pattern>\
              </defs>\
              <rect width='1000' height='{vb_h:.1}' fill='#f9fbfe'/>\
              <rect width='1000' height='{vb_h:.1}' fill='url(#vgrid)'/>",
            vb_h / 20.0,
            vb_h / 20.0
        );
        if self.venue.show_bg && !bg.is_empty() {
            svg += &format!(
                "<image href='{}' x='0' y='0' width='1000' height='{vb_h:.1}' preserveAspectRatio='xMidYMid meet' opacity='{op:.2}' pointer-events='none'/>",
                esc(bg)
            );
        }

        // Zones
        for (idx, z) in arr(&vl["zones"]).iter().enumerate() {
            let zid = t(&z["id"]);
            let x = n(&z["x"]) as f64;
            let y = sy(n(&z["y"]));
            let w = n(&z["w"]) as f64;
            let h = sy(n(&z["h"]));
            let color = t(&z["color"]);
            let name = t(&z["name"]);
            let prio = n(&z["priority"]);
            let zdid = t(&z["dispatch_id"]);
            let selected = matches!(&self.venue.sel, Some(VenueSel::Zone(id)) if id == zid);
            let dimmed = self.venue.filter_active_only && !zdid.is_empty() && zdid != active_did;
            let dash = if t(&z["kind"]) == "audience" {
                "8 5"
            } else {
                "none"
            };
            let sw = if selected { 3.5 } else { 2.0 };
            let prio_txt = if prio > 0 {
                format!(" {}順{}", if is_return { "撤収" } else { "設営" }, prio)
            } else {
                String::new()
            };
            let truck_txt = if let Some(di) = dispatch_index(s, zdid) {
                format!(" · {}号車", di + 1)
            } else {
                String::new()
            };
            let header_text = format!("{name}{prio_txt}{truck_txt}");
            let resize_grip = if self.viewer_only {
                String::new()
            } else {
                format!(
                    "<rect class='vresize' data-vresize='{idx}' x='{:.1}' y='{:.1}' width='16' height='16' rx='4' fill='{color}' stroke='#ffffff' stroke-width='1.5'/>",
                    x + w - 16.0,
                    y + h - 16.0
                )
            };
            let zone_click = if self.viewer_only {
                format!(" data-do='venueSelectZone:{idx}'")
            } else {
                String::new()
            };
            svg += &format!(
                "<g class='vzone {} {}' data-vzone='{idx}'{zone_click}>\
                  <rect class='vzone-rect' x='{x:.1}' y='{y:.1}' width='{w:.1}' height='{h:.1}' rx='10' fill='{color}1c' stroke='{color}' stroke-width='{sw}' stroke-dasharray='{dash}'/>\
                  <rect class='vzone-tag' x='{:.1}' y='{:.1}' width='{:.1}' height='24' rx='6' fill='{color}'/>\
                  <text class='vzone-lbl' x='{:.1}' y='{:.1}' fill='#ffffff' font-size='12' font-weight='700'>{}</text>\
                  {resize_grip}\
                </g>",
                if selected { "selected" } else { "" },
                if dimmed { "dimmed" } else { "" },
                x + 6.0,
                y + 6.0,
                ((header_text.chars().count() as f64) * 11.0 + 18.0).min((w - 12.0).max(52.0)),
                x + 14.0,
                y + 22.0,
                esc(&short_text(&header_text, 24)),
            );
        }

        // Empty hint
        if arr(&vl["zones"]).is_empty() && arr(&vl["items"]).is_empty() {
            svg += &format!(
                "<text x='500' y='{:.1}' text-anchor='middle' fill='#64748b' font-size='16' font-weight='600'>{}</text>",
                vb_h / 2.0,
                if self.viewer_only {
                    "この案件には会場見取り図が登録されていません"
                } else {
                    "上のボタンでゾーンを追加、または「現在の配車から見取り図へ展開」を押してください"
                }
            );
        }

        // Equipment items
        for (idx, it) in arr(&vl["items"]).iter().enumerate() {
            let iid = t(&it["id"]);
            let uid = t(&it["unit_id"]);
            let qty = n(&it["qty"]);
            let cx = n(&it["x"]) as f64;
            let cy = sy(n(&it["y"]));
            let did = t(&it["dispatch_id"]);
            let prio = n(&it["priority"]);
            let note = t(&it["note"]).trim();
            let (key_lbl, d_idx, _) = key_map
                .get(iid)
                .cloned()
                .unwrap_or_else(|| (format!("{uid}×{qty}"), 0, 0));
            let (stroke, fill) = truck_color(d_idx);
            let selected = matches!(&self.venue.sel, Some(VenueSel::Item(id)) if id == iid);
            let dimmed = self.venue.filter_active_only && did != active_did;
            let sw = if selected { 3.5 } else { 2.0 };
            let uname = arr(&s["units"])
                .iter()
                .find(|u| t(&u["id"]) == uid)
                .map(|u| t(&u["name"]))
                .unwrap_or(uid);
            let sub = if note.is_empty() { uname } else { note };
            let prio_badge = if prio > 0 {
                format!(
                    "<circle cx='48' cy='-20' r='11' fill='#112038' stroke='#ffffff' stroke-width='1.5'/>\
                     <text x='48' y='-16' text-anchor='middle' fill='#ffffff' font-size='11' font-weight='800'>{prio}</text>"
                )
            } else {
                String::new()
            };
            let item_click = if self.viewer_only {
                format!(" data-do='venueSelectItem:{idx}'")
            } else {
                String::new()
            };
            svg += &format!(
                "<g class='vitem {} {}' data-vitem='{idx}'{item_click} transform='translate({cx:.1},{cy:.1})'>\
                  <rect x='-52' y='-22' width='104' height='44' rx='10' fill='{fill}' stroke='{stroke}' stroke-width='{sw}'/>\
                  <rect x='-52' y='-22' width='22' height='16' rx='5' fill='{stroke}'/>\
                  <text x='-41' y='-10' text-anchor='middle' fill='#ffffff' font-size='10' font-weight='800'>{}号</text>\
                  <text x='8' y='-4' text-anchor='middle' fill='#112038' font-size='12' font-weight='800'>{}</text>\
                  <text x='0' y='13' text-anchor='middle' fill='#334764' font-size='10.5' font-weight='600'>{}</text>\
                  {prio_badge}\
                </g>",
                if selected { "selected" } else { "" },
                if dimmed { "dimmed" } else { "" },
                d_idx + 1,
                esc(&short_text(&key_lbl, 11)),
                esc(&short_text(sub, 10)),
            );
        }

        svg + "</svg>"
    }

    fn venue_inspector(
        &self,
        key_map: &HashMap<String, (String, usize, usize)>,
        is_return: bool,
    ) -> String {
        let s = &self.s;
        let vl = &s["venue_layout"];
        let prio_title = if is_return {
            "撤収優先順（1＝先に積む、0＝指定なし）"
        } else {
            "設営優先順（1＝先に降ろす、0＝指定なし）"
        };

        if let Some(VenueSel::Item(ref sel_id)) = self.venue.sel {
            if let Some((idx, it)) = arr(&vl["items"])
                .iter()
                .enumerate()
                .find(|(_, x)| t(&x["id"]) == sel_id)
            {
                let uid = t(&it["unit_id"]);
                let qty = n(&it["qty"]);
                let did = t(&it["dispatch_id"]);
                let zid = t(&it["zone_id"]);
                let prio = n(&it["priority"]);
                let note = t(&it["note"]);
                let u = arr(&s["units"])
                    .iter()
                    .find(|x| t(&x["id"]) == uid)
                    .unwrap_or(&V::Null);
                let (key_lbl, d_idx, _) = key_map
                    .get(sel_id)
                    .cloned()
                    .unwrap_or_else(|| (format!("{uid}×{qty}"), 0, 0));
                let (stroke, _) = truck_color(d_idx);
                let truck_lbl = dispatch_label(s, d_idx);
                let plate = arr(&s["dispatches"])
                    .get(d_idx)
                    .map(|d| dispatch_plate(s, d))
                    .unwrap_or("");
                let zone_name = arr(&vl["zones"])
                    .iter()
                    .find(|z| t(&z["id"]) == zid)
                    .map(|z| t(&z["name"]))
                    .unwrap_or("エリア外");

                if self.viewer_only {
                    return format!(
                        "<section class='pad venue-inspector' style='border-top:4px solid {stroke}'>\
                          <div class='bar'><h3>{}　{}</h3>{}</div>\
                          <div class='venue-detail-list'>\
                            <div><small>担当号車・車番</small><b>{}（{}）</b></div>\
                            <div><small>設置エリア・数量</small><b>{} · {qty} 点（{} kg）</b></div>\
                            <div><small>{}</small><b>{}</b></div>\
                            {}\
                          </div>\
                          <div class='tools' style='margin-top:10px'>{}</div>\
                        </section>",
                        esc(&key_lbl),
                        e(&u["name"]),
                        btn("venueClearSel", "×", "compact"),
                        esc(&truck_lbl),
                        esc(plate),
                        esc(zone_name),
                        kg(n(&u["g"]) * qty),
                        if is_return { "撤収優先順" } else { "設営優先順" },
                        if prio > 0 { format!("第 {prio} 優先") } else { "指定なし".into() },
                        if note.is_empty() {
                            String::new()
                        } else {
                            format!("<div><small>メモ</small><b>{}</b></div>", esc(note))
                        },
                        btn(&format!("venueJump3d:{idx}"), "3D 積載図でこの機材を見る →", "primary")
                    );
                }

                let stock = n(&u["stock"]);
                let used = venue_used_for_unit(s, uid);
                let max_for_item = (stock - used + qty).clamp(1, 300);
                let dispatch_opts = arr(&s["dispatches"]).iter().enumerate().map(|(i, d)| {
                    (
                        txt(&d["id"]),
                        format!("{}（{}）", dispatch_label(s, i), dispatch_plate(s, d)),
                    )
                });
                let zone_opts = std::iter::once((String::new(), "エリア指定なし".into())).chain(
                    arr(&vl["zones"])
                        .iter()
                        .map(|z| (txt(&z["id"]), txt(&z["name"]))),
                );
                return format!(
                    "<section class='pad venue-inspector' style='border-top:4px solid {stroke}'>\
                      <div class='bar'><h3>{} · {}</h3>{}</div>\
                      <small>{} kg/点 · 在庫残 {} / {stock}</small>\
                      <div class='venue-qty-row'>\
                        <span>数量：</span>\
                        {}\
                        <input type='number' name='vItemQty' min='1' max='{max_for_item}' value='{qty}' style='width:72px'>\
                        {}\
                      </div>\
                      <div class='venue-prop-form'>\
                        {}\
                        {}\
                        <label>{prio_title}<input type='number' name='vItemPrio' min='0' max='300' value='{prio}'></label>\
                        <label>配置メモ（例：ステージ下手）<input type='text' name='vItemNote' maxlength='120' value='{}'></label>\
                      </div>\
                      <div class='tools' style='margin-top:10px'>\
                        {}\
                        {}\
                        {}\
                      </div>\
                    </section>",
                    esc(&key_lbl),
                    e(&u["name"]),
                    btn("venueClearSel", "×", "compact"),
                    kg(n(&u["g"])),
                    stock - used,
                    btn("venueItemDec", "−1", "compact"),
                    btn("venueItemInc", "＋1", "compact"),
                    label("担当号車", options("vItemDispatch", did, dispatch_opts)),
                    label("設置エリア", options("vItemZone", zid, zone_opts)),
                    esc(note),
                    btn("venueSaveItem", "変更を反映", "primary compact") + &b("venueCancelEdit", "入力を取り消す"),
                    btn(&format!("venueJump3d:{idx}"), "3D へ →", "compact"),
                    btn("venueDeleteItem", "倉庫へ戻す", "compact bad-btn"),
                );
            }
        }

        if let Some(VenueSel::Zone(ref sel_id)) = self.venue.sel {
            if let Some((_, z)) = arr(&vl["zones"])
                .iter()
                .enumerate()
                .find(|(_, x)| t(&x["id"]) == sel_id)
            {
                let name = t(&z["name"]);
                let kind = t(&z["kind"]);
                let did = t(&z["dispatch_id"]);
                let prio = n(&z["priority"]);
                let color = t(&z["color"]);
                let in_zone: Vec<String> = arr(&vl["items"])
                    .iter()
                    .filter(|it| t(&it["zone_id"]) == sel_id)
                    .map(|it| {
                        let k = key_map
                            .get(t(&it["id"]))
                            .map(|(l, _, _)| l.as_str())
                            .unwrap_or(t(&it["unit_id"]));
                        format!("{}（{}点）", esc(k), n(&it["qty"]))
                    })
                    .collect();

                if self.viewer_only {
                    let tlabel = dispatch_index(s, did)
                        .map(|i| dispatch_label(s, i))
                        .unwrap_or_else(|| "指定なし".into());
                    return format!(
                        "<section class='pad venue-inspector' style='border-top:4px solid {color}'>\
                          <div class='bar'><h3>{}</h3>{}</div>\
                          <div class='venue-detail-list'>\
                            <div><small>種別・優先順</small><b>{} · {}</b></div>\
                            <div><small>既定号車</small><b>{}</b></div>\
                            <div><small>このエリアの機材（{} 件）</small><b>{}</b></div>\
                          </div>\
                        </section>",
                        esc(name),
                        btn("venueClearSel", "×", "compact"),
                        kind_label(kind),
                        if prio > 0 { format!("第 {prio} 優先") } else { "指定なし".into() },
                        esc(&tlabel),
                        in_zone.len(),
                        if in_zone.is_empty() {
                            "なし".into()
                        } else {
                            in_zone.join("、")
                        }
                    );
                }

                let dispatch_opts =
                    std::iter::once((String::new(), "指定なし（選択中の号車）".into())).chain(
                        arr(&s["dispatches"]).iter().enumerate().map(|(i, d)| {
                            (
                                txt(&d["id"]),
                                format!("{}（{}）", dispatch_label(s, i), dispatch_plate(s, d)),
                            )
                        }),
                    );
                let kind_opts = ZONE_PRESETS
                    .iter()
                    .map(|(k, l, _, _, _)| (k.to_string(), l.to_string()));
                return format!(
                    "<section class='pad venue-inspector' style='border-top:4px solid {color}'>\
                      <div class='bar'><h3>ゾーン設定：{}</h3>{}</div>\
                      <small>このエリア内の配置：{} 件</small>\
                      <div class='venue-prop-form'>\
                        <label>ゾーン名<input type='text' name='vZoneName' maxlength='60' value='{}'></label>\
                        {}\
                        {}\
                        <label>{prio_title}<input type='number' name='vZonePrio' min='0' max='99' value='{prio}'></label>\
                      </div>\
                      <div class='tools' style='margin-top:10px'>\
                        {}\
                        {}\
                        {}\
                      </div>\
                    </section>",
                    esc(name),
                    btn("venueClearSel", "×", "compact"),
                    in_zone.len(),
                    esc(name),
                    label("種別", options("vZoneKind", kind, kind_opts)),
                    label("既定の担当号車", options("vZoneDispatch", did, dispatch_opts)),
                    btn("venueSaveZone", "ゾーンを更新", "primary compact") + &b("venueCancelEdit", "入力を取り消す"),
                    btn("venueApplyZoneToItems", "エリア内機材へ一括適用", "compact"),
                    btn("venueDeleteZone", "ゾーン削除", "compact bad-btn"),
                );
            }
        }

        format!(
            "<section class='pad venue-inspector'>\
              <h3>見取り図ガイド</h3>\
              <p class='hint-box'>{}</p>\
            </section>",
            if self.viewer_only {
                "見取り図上の機材マーカーまたはゾーンをタップすると、担当号車・車番・設置順・メモを確認できます。"
            } else {
                "1. 上のボタンでゾーンを追加・調整します。<br>2. 下の倉庫在庫パレットから機材をドラッグ＆ドロップ（または「＋ 置く」）します。<br>3. 号車ごとの数量と荷降ろし順が自動反映されるので、そのまま「3D 自動配置」へ進めます。"
            }
        )
    }

    pub fn venue_palette(&self) -> String {
        let mut html = format!(
            "<section class='pad venue-palette'>\
              <div class='bar'><h3>倉庫在庫パレット</h3><small>見取り図へ D&D / 配置</small></div>\
              <input type='search' name='venuePaletteQuery' aria-label='保有機材を検索' value='{}' placeholder='名称・ID・設置場所で検索' style='width:100%;margin:8px 0'>\
              <div id='venuePaletteCards'>{}</div>\
            </section>",
            esc(&self.venue.query),
            self.venue_palette_cards()
        );
        html.push_str("");
        html
    }

    pub fn venue_palette_cards(&self) -> String {
        let query = self.venue.query.trim().to_lowercase();
        let mut out = String::new();
        for (i, u) in arr(&self.s["units"]).iter().enumerate() {
            if !["id", "name", "zone"]
                .iter()
                .any(|k| t(&u[*k]).to_lowercase().contains(&query))
            {
                continue;
            }
            let uid = t(&u["id"]);
            let stock = n(&u["stock"]);
            let used = venue_used_for_unit(&self.s, uid);
            let remaining = (stock - used).max(0);
            let disabled = remaining == 0;
            let badge = if remaining == 0 {
                "在庫なし".into()
            } else {
                format!("残 {remaining} / {stock}")
            };
            out += &format!(
                "<article class='stock-card' data-vcard='{i}' aria-disabled='{disabled}'>\
                  <b>{} · {}</b>\
                  <small>{} kg · {}</small>\
                  <div class='bar'><strong>{badge}</strong><button class='compact' data-do='venueAddItem:{i}' {}>＋ 置く</button></div>\
                </article>",
                e(&u["name"]),
                e(&u["id"]),
                kg(n(&u["g"])),
                if t(&u["zone"]).is_empty() {
                    "設置場所未定".into()
                } else {
                    e(&u["zone"])
                },
                if disabled { "disabled" } else { "" }
            );
        }
        if out.is_empty() {
            out += "<small>該当する機材がありません</small>";
        }
        out
    }

    // --- Actions ---

    pub fn venue_select_item(&mut self, idx: usize) -> R {
        if let Some(it) = arr(&self.s["venue_layout"]["items"]).get(idx) {
            self.venue.sel = Some(VenueSel::Item(txt(&it["id"])));
            self.render();
        }
        Ok(())
    }

    pub fn venue_select_zone(&mut self, idx: usize) -> R {
        if let Some(z) = arr(&self.s["venue_layout"]["zones"]).get(idx) {
            self.venue.sel = Some(VenueSel::Zone(txt(&z["id"])));
            self.render();
        }
        Ok(())
    }

    pub fn venue_jump_3d(&mut self, idx: usize) -> R {
        let items = arr(&self.s["venue_layout"]["items"]);
        let it = items.get(idx).ok_or("機材が見つかりません")?;
        let key_map = item_key_map(&self.s);
        let (_, d_idx, unit_idx) = key_map
            .get(t(&it["id"]))
            .cloned()
            .ok_or("積載情報が見つかりません")?;
        let mut s = self.s.clone();
        switch_dispatch(&mut s, d_idx)?;
        let next = valid(s)?;
        self.show_dispatch(next, 0, self.dirty);
        if unit_idx < units(&self.s).len() && !self.current().is_null() {
            self.sel = Some(unit_idx);
        }
        self.render();
        Ok(())
    }

    pub fn venue_auto_plan(&mut self, d_idx: usize) -> R {
        self.require_editor()?;
        let mut s = self.s.clone();
        switch_dispatch(&mut s, d_idx)?;
        let next = valid(s)?;
        self.show_dispatch(next, 0, self.dirty);
        self.calculate(vec![])
    }

    pub fn venue_add_zone(&mut self, preset_idx: usize) -> R {
        self.require_editor()?;
        let (kind, name, w, h, prio) = ZONE_PRESETS
            .get(preset_idx)
            .copied()
            .unwrap_or(ZONE_PRESETS[6]);
        let mut s = self.s.clone();
        let count = arr(&s["venue_layout"]["zones"]).len();
        need(count < 40, "ゾーンは最大 40 件までです")?;
        let x = ((80 + (count as i64 * 45) % 400).min(1000 - w)).max(0);
        let y = ((60 + (count as i64 * 55) % 450).min(1000 - h)).max(0);
        let zid = new_id();
        let default_did = if matches!(kind, "audience" | "dock") {
            String::new()
        } else {
            dispatch_id(&s).to_string()
        };
        s["venue_layout"]["zones"]
            .as_array_mut()
            .unwrap()
            .push(json!({
                "id": zid,
                "name": name,
                "kind": kind,
                "x": x,
                "y": y,
                "w": w,
                "h": h,
                "priority": prio,
                "dispatch_id": default_did,
                "color": zone_default_color(kind)
            }));
        self.venue.sel = Some(VenueSel::Zone(zid));
        self.commit_venue(s, false, false)?;
        toast(&format!("「{name}」ゾーンを追加しました"));
        Ok(())
    }

    pub fn venue_populate(&mut self) -> R {
        self.require_editor()?;
        let populate = |app: &mut App| {
            let mut s = app.s.clone();
            populate_venue_from_dispatches(&mut s)?;
            app.venue.sel = None;
            app.commit_venue(s, false, false)?;
            toast("現在の配車から見取り図へ展開しました");
            Ok(())
        };
        if !arr(&self.s["venue_layout"]["items"]).is_empty() {
            self.ask(
                "現在の見取り図の機材配置を、各号車の配車内容から作り直しますか？",
                "配置を作り直す",
                populate,
            )
        } else {
            populate(self)
        }
    }

    pub fn venue_add_item_at(&mut self, unit_idx: usize, pt: Option<(i64, i64)>) -> R {
        self.require_editor()?;
        let mut s = self.s.clone();
        let u = arr(&s["units"])
            .get(unit_idx)
            .cloned()
            .ok_or("機材が見つかりません")?;
        let uid = txt(&u["id"]);
        let stock = n(&u["stock"]);
        let used = venue_used_for_unit(&s, &uid);
        need(used < stock, "保有在庫の残数がありません")?;
        need(
            arr(&s["venue_layout"]["items"]).len() < 300,
            "見取り図の配置マーカーは最大 300 件までです",
        )?;

        // Determine target position & zone
        let (x, y, zone) = if let Some((px, py)) = pt {
            let cx = px.clamp(25, 975);
            let cy = py.clamp(25, 975);
            (cx, cy, find_zone_at(&s, cx, cy))
        } else {
            let target_zone = match &self.venue.sel {
                Some(VenueSel::Zone(zid)) => arr(&s["venue_layout"]["zones"])
                    .iter()
                    .find(|z| t(&z["id"]) == zid)
                    .cloned(),
                _ => arr(&s["venue_layout"]["zones"]).first().cloned(),
            };
            let existing = arr(&s["venue_layout"]["items"]).len() as i64;
            if let Some(z) = target_zone {
                let zx = n(&z["x"]);
                let zy = n(&z["y"]);
                let zw = n(&z["w"]);
                let zh = n(&z["h"]);
                let ox = ((existing % 4) - 1) * 55;
                let oy = ((existing / 4) % 3) * 45;
                let cx = (zx + zw / 2 + ox).clamp(zx + 30, (zx + zw - 30).max(zx + 30));
                let cy = (zy + zh / 2 + oy).clamp(zy + 35, (zy + zh - 25).max(zy + 35));
                (cx.clamp(25, 975), cy.clamp(25, 975), Some(z))
            } else {
                (
                    (200 + (existing * 75) % 600).clamp(25, 975),
                    (200 + ((existing / 6) * 80) % 600).clamp(25, 975),
                    None,
                )
            }
        };

        let (zid, did, prio) = if let Some(z) = zone {
            let zd = t(&z["dispatch_id"]);
            let did = if zd.is_empty() {
                dispatch_id(&s).to_string()
            } else {
                zd.to_string()
            };
            let p = if n(&z["priority"]) > 0 {
                n(&z["priority"])
            } else {
                n(&u["rank"][1]).clamp(0, 99)
            };
            (txt(&z["id"]), did, p)
        } else {
            (
                String::new(),
                dispatch_id(&s).to_string(),
                n(&u["rank"][1]).clamp(0, 99),
            )
        };

        let d_used: i64 = arr(&s["venue_layout"]["items"])
            .iter()
            .filter(|it| t(&it["dispatch_id"]) == did)
            .map(|it| n(&it["qty"]))
            .sum();
        need(d_used < 300, "1台あたり上限 300 点です")?;

        let iid = new_id();
        s["venue_layout"]["items"]
            .as_array_mut()
            .unwrap()
            .push(json!({
                "id": iid,
                "unit_id": uid,
                "qty": 1,
                "x": x,
                "y": y,
                "zone_id": zid,
                "dispatch_id": did,
                "priority": prio.clamp(0, 99),
                "note": ""
            }));
        self.venue.sel = Some(VenueSel::Item(iid));
        self.commit_venue(s, true, false)
    }

    pub fn venue_item_delta(&mut self, delta: i64) -> R {
        self.require_editor()?;
        let Some(VenueSel::Item(ref sel_id)) = self.venue.sel else {
            return Ok(());
        };
        let mut s = self.s.clone();
        let Some(pos) = arr(&s["venue_layout"]["items"])
            .iter()
            .position(|it| t(&it["id"]) == sel_id)
        else {
            return Ok(());
        };
        let cur_qty = n(&s["venue_layout"]["items"][pos]["qty"]);
        let uid = txt(&s["venue_layout"]["items"][pos]["unit_id"]);
        let did = txt(&s["venue_layout"]["items"][pos]["dispatch_id"]);
        let next_qty = cur_qty + delta;
        if next_qty <= 0 {
            return self.venue_delete_item();
        }
        let stock = arr(&s["units"])
            .iter()
            .find(|u| t(&u["id"]) == uid)
            .map(|u| n(&u["stock"]))
            .unwrap_or(0);
        let used = venue_used_for_unit(&s, &uid);
        need(used + delta <= stock, "保有在庫を超えています")?;
        let d_used: i64 = arr(&s["venue_layout"]["items"])
            .iter()
            .filter(|it| t(&it["dispatch_id"]) == did)
            .map(|it| n(&it["qty"]))
            .sum();
        need(d_used + delta <= 300, "1台あたり上限 300 点です")?;
        s["venue_layout"]["items"][pos]["qty"] = json!(next_qty);
        self.commit_venue(s, true, false)
    }

    pub fn venue_save_item(&mut self) -> R {
        self.require_editor()?;
        let Some(VenueSel::Item(ref sel_id)) = self.venue.sel else {
            return Ok(());
        };
        let mut s = self.s.clone();
        let Some(pos) = arr(&s["venue_layout"]["items"])
            .iter()
            .position(|it| t(&it["id"]) == sel_id)
        else {
            return Ok(());
        };
        let qty = int("vItemQty")?;
        let prio = int("vItemPrio")?;
        let did = input("vItemDispatch");
        let zid = input("vItemZone");
        let note = input("vItemNote");
        need((1..=300).contains(&qty), "数量は 1〜300 で指定してください")?;
        need(
            (0..=300).contains(&prio),
            "優先順は 0〜300 で指定してください",
        )?;
        s["venue_layout"]["items"][pos]["qty"] = json!(qty);
        s["venue_layout"]["items"][pos]["priority"] = json!(prio);
        s["venue_layout"]["items"][pos]["dispatch_id"] = json!(did);
        s["venue_layout"]["items"][pos]["zone_id"] = json!(zid);
        s["venue_layout"]["items"][pos]["note"] = json!(note);
        self.commit_venue(s, true, false)?;
        toast("配置マーカーを更新しました");
        Ok(())
    }

    pub fn venue_delete_item(&mut self) -> R {
        self.require_editor()?;
        let Some(VenueSel::Item(ref sel_id)) = self.venue.sel.clone() else {
            return Ok(());
        };
        let mut s = self.s.clone();
        s["venue_layout"]["items"]
            .as_array_mut()
            .unwrap()
            .retain(|it| t(&it["id"]) != sel_id);
        self.venue.sel = None;
        self.commit_venue(s, true, true)
    }

    pub fn venue_save_zone(&mut self) -> R {
        self.require_editor()?;
        let Some(VenueSel::Zone(ref sel_id)) = self.venue.sel else {
            return Ok(());
        };
        let mut s = self.s.clone();
        let Some(pos) = arr(&s["venue_layout"]["zones"])
            .iter()
            .position(|z| t(&z["id"]) == sel_id)
        else {
            return Ok(());
        };
        let name = input("vZoneName");
        let kind = input("vZoneKind");
        let did = input("vZoneDispatch");
        let prio = int("vZonePrio")?;
        need(!name.trim().is_empty(), "ゾーン名を入力してください")?;
        need(
            (0..=99).contains(&prio),
            "優先順は 0〜99 で指定してください",
        )?;
        s["venue_layout"]["zones"][pos]["name"] = json!(name.trim());
        s["venue_layout"]["zones"][pos]["kind"] = json!(&kind);
        s["venue_layout"]["zones"][pos]["color"] = json!(zone_default_color(&kind));
        s["venue_layout"]["zones"][pos]["dispatch_id"] = json!(did);
        s["venue_layout"]["zones"][pos]["priority"] = json!(prio);
        self.commit_venue(s, true, false)?;
        toast("ゾーン設定を更新しました");
        Ok(())
    }

    pub fn venue_apply_zone_to_items(&mut self) -> R {
        self.require_editor()?;
        let Some(VenueSel::Zone(ref sel_id)) = self.venue.sel else {
            return Ok(());
        };
        let mut s = self.s.clone();
        let Some(z) = arr(&s["venue_layout"]["zones"])
            .iter()
            .find(|z| t(&z["id"]) == sel_id)
            .cloned()
        else {
            return Ok(());
        };
        let zdid = txt(&z["dispatch_id"]);
        let zprio = n(&z["priority"]);
        let mut count = 0usize;
        if let Some(items) = s["venue_layout"]["items"].as_array_mut() {
            for it in items {
                if t(&it["zone_id"]) == sel_id {
                    if !zdid.is_empty() {
                        it["dispatch_id"] = json!(&zdid);
                    }
                    if zprio > 0 {
                        it["priority"] = json!(zprio);
                    }
                    count += 1;
                }
            }
        }
        need(count > 0, "このエリア内に配置された機材はありません")?;
        self.commit_venue(s, true, false)?;
        toast(&format!(
            "エリア内 {count} 件の機材へ号車・優先順を反映しました"
        ));
        Ok(())
    }

    pub fn venue_delete_zone(&mut self) -> R {
        self.require_editor()?;
        let Some(VenueSel::Zone(ref sel_id)) = self.venue.sel.clone() else {
            return Ok(());
        };
        let mut s = self.s.clone();
        s["venue_layout"]["zones"]
            .as_array_mut()
            .unwrap()
            .retain(|z| t(&z["id"]) != sel_id);
        if let Some(items) = s["venue_layout"]["items"].as_array_mut() {
            for it in items {
                if t(&it["zone_id"]) == sel_id {
                    it["zone_id"] = json!("");
                }
            }
        }
        self.venue.sel = None;
        self.commit_venue(s, true, false)?;
        toast("ゾーンを削除しました");
        Ok(())
    }

    pub fn venue_save_dims(&mut self) -> R {
        self.require_editor()?;
        let wm = int("venueWidthM")?;
        let dm = int("venueDepthM")?;
        need(
            (1..=500).contains(&wm) && (1..=500).contains(&dm),
            "会場サイズは 1〜500 m で指定してください",
        )?;
        let mut s = self.s.clone();
        s["venue_layout"]["width_m"] = json!(wm);
        s["venue_layout"]["depth_m"] = json!(dm);
        self.commit_venue(s, false, false)?;
        toast("会場サイズを更新しました");
        Ok(())
    }

    pub fn venue_set_opacity(&mut self, value: i64) -> R {
        self.require_editor()?;
        let op = value.clamp(10, 100);
        self.s["venue_layout"]["bg_opacity"] = json!(op);
        self.dirty = true;
        if let Some(img) = find("#venueSvg image") {
            let _ = img.set_attribute("opacity", &format!("{:.2}", op as f64 / 100.0));
        }
        Ok(())
    }

    pub fn venue_upload_bg_trigger(&self) -> R {
        self.require_editor()?;
        if let Some(el) = find("#venueBgInput") {
            let input: web_sys::HtmlInputElement = el.unchecked_into();
            input.set_value("");
            input.click();
        }
        Ok(())
    }

    pub fn venue_load_bg(&mut self, target: Element) -> R {
        self.require_editor()?;
        let input: web_sys::HtmlInputElement = target.unchecked_into();
        let Some(file) = input.files().and_then(|f| f.get(0)) else {
            return Ok(());
        };
        input.set_value("");
        let bridge = js_sys::Reflect::get(&win(), &"loadformVenue".into()).map_err(js_error)?;
        let func: js_sys::Function = js_sys::Reflect::get(&bridge, &"compressImage".into())
            .map_err(js_error)?
            .dyn_into()
            .map_err(js_error)?;
        let promise: js_sys::Promise = func
            .call1(&bridge, &file)
            .map_err(js_error)?
            .dyn_into()
            .map_err(js_error)?;
        let gen = self.generation;
        toast("会場図面画像を軽量化しています…");
        wasm_bindgen_futures::spawn_local(async move {
            let res = wasm_bindgen_futures::JsFuture::from(promise).await;
            event(move |a| {
                if a.generation != gen || a.viewer_only {
                    return Ok(());
                }
                let data_url = res
                    .map_err(|err| {
                        let msg = prop(&err, "message");
                        if msg.is_empty() {
                            "会場図面画像を読み込めませんでした".into()
                        } else {
                            msg
                        }
                    })?
                    .as_string()
                    .ok_or("画像データが不正です")?;
                let kb = (data_url.len() as f64 * 0.75 / 1024.0).round() as i64;
                let mut s = a.s.clone();
                s["venue_layout"]["bg_image"] = json!(data_url);
                a.venue.show_bg = true;
                a.commit_venue(s, false, false)?;
                toast(&format!(
                    "背景図面を読み込みました（約 {kb} KB に圧縮済み）"
                ));
                Ok(())
            });
        });
        Ok(())
    }

    pub fn venue_clear_bg(&mut self) -> R {
        self.require_editor()?;
        let mut s = self.s.clone();
        s["venue_layout"]["bg_image"] = json!("");
        self.commit_venue(s, false, false)?;
        toast("背景図面を削除しました");
        Ok(())
    }

    // --- Pointer Direct Manipulation on #venueSvg ---

    fn venue_drop_point(&self, cx: f64, cy: f64) -> Option<(i64, i64)> {
        let svg = find("#venueSvg")?;
        let r = svg.get_bounding_client_rect();
        if r.width() <= 0.0 || r.height() <= 0.0 {
            return None;
        }
        if cx < r.left() || cx > r.right() || cy < r.top() || cy > r.bottom() {
            return None;
        }
        let nx = ((cx - r.left()) / r.width() * 1000.0)
            .round()
            .clamp(0.0, 1000.0) as i64;
        let ny = ((cy - r.top()) / r.height() * 1000.0)
            .round()
            .clamp(0.0, 1000.0) as i64;
        Some((nx, ny))
    }

    pub fn venue_cancel_drag(&mut self) {
        self.venue.drag = None;
        if let Some(g) = find("#venueGhost") {
            let _ = g.set_attribute("hidden", "");
        }
        if let Some(svg) = find("#venueSvg") {
            let _ = svg.remove_attribute("data-drop");
        }
    }

    pub fn venue_pointer(&mut self, ev: PointerEvent) -> R<bool> {
        if self.page != 9 || self.viewer_only || self.venue_edit.is_some() {
            return Ok(false);
        }
        let cx = ev.client_x() as f64;
        let cy = ev.client_y() as f64;
        let ty = ev.type_();

        if ty == "pointerdown" {
            if self.venue.drag.is_some() || ev.button() != 0 {
                return Ok(false);
            }
            let Some(target) = element(&ev) else {
                return Ok(false);
            };
            // Palette card drag (mouse only; touch uses button)
            if ev.pointer_type() == "mouse" {
                if let Some(card) = target
                    .closest("[data-vcard][aria-disabled=false]")
                    .ok()
                    .flatten()
                {
                    if target.closest("button").ok().flatten().is_some() {
                        return Ok(false);
                    }
                    let u_idx = card
                        .get_attribute("data-vcard")
                        .and_then(|v| v.parse::<usize>().ok())
                        .ok_or("機材不正")?;
                    let u = self.s["units"].get(u_idx).ok_or("機材不正")?;
                    ev.prevent_default();
                    let _ = card.set_pointer_capture(ev.pointer_id());
                    self.venue.drag = Some(VenueDrag {
                        pointer: ev.pointer_id(),
                        kind: VenueDragKind::PaletteCard(u_idx),
                        origin: [cx, cy],
                        start: [0; 4],
                        moved: false,
                    });
                    if let Some(ghost) = find("#venueGhost") {
                        ghost.set_text_content(Some(&format!(
                            "{} · {}",
                            t(&u["name"]),
                            t(&u["id"])
                        )));
                        let _ = ghost.set_attribute(
                            "style",
                            &format!("left:{}px;top:{}px", cx + 12., cy + 12.),
                        );
                        let _ = ghost.remove_attribute("hidden");
                    }
                    return Ok(true);
                }
            }
            // Resize handle
            if let Some(handle) = target.closest("[data-vresize]").ok().flatten() {
                let z_idx = handle
                    .get_attribute("data-vresize")
                    .and_then(|v| v.parse::<usize>().ok())
                    .ok_or("ゾーン不正")?;
                let z = &self.s["venue_layout"]["zones"][z_idx];
                ev.prevent_default();
                let _ = handle.set_pointer_capture(ev.pointer_id());
                self.venue.drag = Some(VenueDrag {
                    pointer: ev.pointer_id(),
                    kind: VenueDragKind::ZoneResize(z_idx),
                    origin: [cx, cy],
                    start: [n(&z["x"]), n(&z["y"]), n(&z["w"]), n(&z["h"])],
                    moved: false,
                });
                return Ok(true);
            }
            // Equipment item drag
            if let Some(node) = target.closest("[data-vitem]").ok().flatten() {
                let i_idx = node
                    .get_attribute("data-vitem")
                    .and_then(|v| v.parse::<usize>().ok())
                    .ok_or("配置不正")?;
                let it = &self.s["venue_layout"]["items"][i_idx];
                ev.prevent_default();
                let _ = node.set_pointer_capture(ev.pointer_id());
                self.venue.drag = Some(VenueDrag {
                    pointer: ev.pointer_id(),
                    kind: VenueDragKind::Item(i_idx),
                    origin: [cx, cy],
                    start: [n(&it["x"]), n(&it["y"]), 0, 0],
                    moved: false,
                });
                return Ok(true);
            }
            // Zone move drag
            if let Some(node) = target.closest("[data-vzone]").ok().flatten() {
                let z_idx = node
                    .get_attribute("data-vzone")
                    .and_then(|v| v.parse::<usize>().ok())
                    .ok_or("ゾーン不正")?;
                let z = &self.s["venue_layout"]["zones"][z_idx];
                ev.prevent_default();
                let _ = node.set_pointer_capture(ev.pointer_id());
                self.venue.drag = Some(VenueDrag {
                    pointer: ev.pointer_id(),
                    kind: VenueDragKind::ZoneMove(z_idx),
                    origin: [cx, cy],
                    start: [n(&z["x"]), n(&z["y"]), n(&z["w"]), n(&z["h"])],
                    moved: false,
                });
                return Ok(true);
            }
            return Ok(false);
        }

        let Some(mut drag) = self.venue.drag.take() else {
            return Ok(false);
        };
        if ev.pointer_id() != drag.pointer {
            self.venue.drag = Some(drag);
            return Ok(false);
        }
        if ty == "pointercancel" {
            self.venue_cancel_drag();
            self.render();
            return Ok(true);
        }

        let dx = cx - drag.origin[0];
        let dy = cy - drag.origin[1];
        let thresh = if ev.pointer_type() == "touch" {
            8.0
        } else {
            4.0
        };
        if !drag.moved && dx.hypot(dy) >= thresh {
            drag.moved = true;
        }

        if let VenueDragKind::PaletteCard(u_idx) = drag.kind {
            let pt = self.venue_drop_point(cx, cy);
            if ty == "pointermove" {
                if let Some(ghost) = find("#venueGhost") {
                    let _ = ghost
                        .set_attribute("style", &format!("left:{}px;top:{}px", cx + 12., cy + 12.));
                }
                if let Some(svg) = find("#venueSvg") {
                    if pt.is_some() {
                        let _ = svg.set_attribute("data-drop", "");
                    } else {
                        let _ = svg.remove_attribute("data-drop");
                    }
                }
                self.venue.drag = Some(drag);
            } else {
                self.venue_cancel_drag();
                if ty == "pointerup" {
                    if let Some(point) = pt {
                        self.venue_add_item_at(u_idx, Some(point))?;
                    }
                }
            }
            return Ok(true);
        }

        let Some(svg) = find("#venueSvg") else {
            return Ok(true);
        };
        let rect = svg.get_bounding_client_rect();
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            return Ok(true);
        }
        let ndx = (dx / rect.width() * 1000.0).round() as i64;
        let ndy = (dy / rect.height() * 1000.0).round() as i64;
        let vb_h = venue_vb_h(&self.s["venue_layout"]);

        if ty == "pointermove" {
            if drag.moved {
                match drag.kind {
                    VenueDragKind::Item(i_idx) => {
                        let nx = (drag.start[0] + ndx).clamp(20, 980);
                        let ny = (drag.start[1] + ndy).clamp(20, 980);
                        if let Some(node) = find(&format!("[data-vitem='{i_idx}']")) {
                            let _ = node.set_attribute(
                                "transform",
                                &format!("translate({nx:.1},{:.1})", ny as f64 * vb_h / 1000.0),
                            );
                        }
                    }
                    VenueDragKind::ZoneMove(z_idx) => {
                        let [sx, sy0, sw, sh] = drag.start;
                        let nx = (sx + ndx).clamp(0, 1000 - sw);
                        let ny = (sy0 + ndy).clamp(0, 1000 - sh);
                        if let Some(node) = find(&format!("[data-vzone='{z_idx}']")) {
                            let tx = (nx - sx) as f64;
                            let tty = (ny - sy0) as f64 * vb_h / 1000.0;
                            let _ = node.set_attribute(
                                "transform",
                                &format!("translate({tx:.1},{tty:.1})"),
                            );
                        }
                    }
                    VenueDragKind::ZoneResize(z_idx) => {
                        let [sx, sy0, sw, sh] = drag.start;
                        let nw = (sw + ndx).clamp(60, 1000 - sx);
                        let nh = (sh + ndy).clamp(60, 1000 - sy0);
                        if let Some(rect_el) = find(&format!("[data-vzone='{z_idx}'] .vzone-rect"))
                        {
                            let _ = rect_el.set_attribute("width", &format!("{nw:.1}"));
                            let _ = rect_el.set_attribute(
                                "height",
                                &format!("{:.1}", nh as f64 * vb_h / 1000.0),
                            );
                        }
                        if let Some(grip) = find(&format!("[data-vresize='{z_idx}']")) {
                            let _ =
                                grip.set_attribute("x", &format!("{:.1}", (sx + nw) as f64 - 16.0));
                            let _ = grip.set_attribute(
                                "y",
                                &format!("{:.1}", (sy0 + nh) as f64 * vb_h / 1000.0 - 16.0),
                            );
                        }
                    }
                    VenueDragKind::PaletteCard(_) => {}
                }
            }
            self.venue.drag = Some(drag);
            return Ok(true);
        }

        // pointerup
        if !drag.moved {
            match drag.kind {
                VenueDragKind::Item(i_idx) => self.venue_select_item(i_idx)?,
                VenueDragKind::ZoneMove(z_idx) | VenueDragKind::ZoneResize(z_idx) => {
                    self.venue_select_zone(z_idx)?
                }
                VenueDragKind::PaletteCard(_) => {}
            }
            return Ok(true);
        }

        let mut s = self.s.clone();
        match drag.kind {
            VenueDragKind::Item(i_idx) => {
                let nx = (drag.start[0] + ndx).clamp(20, 980);
                let ny = (drag.start[1] + ndy).clamp(20, 980);
                let zid = find_zone_at(&s, nx, ny)
                    .map(|z| txt(&z["id"]))
                    .unwrap_or_default();
                let iid = txt(&s["venue_layout"]["items"][i_idx]["id"]);
                s["venue_layout"]["items"][i_idx]["x"] = json!(nx);
                s["venue_layout"]["items"][i_idx]["y"] = json!(ny);
                s["venue_layout"]["items"][i_idx]["zone_id"] = json!(zid);
                self.venue.sel = Some(VenueSel::Item(iid));
                self.commit_venue(s, true, false)?;
            }
            VenueDragKind::ZoneMove(z_idx) => {
                let [sx, sy0, sw, sh] = drag.start;
                let nx = (sx + ndx).clamp(0, 1000 - sw);
                let ny = (sy0 + ndy).clamp(0, 1000 - sh);
                let zid = txt(&s["venue_layout"]["zones"][z_idx]["id"]);
                s["venue_layout"]["zones"][z_idx]["x"] = json!(nx);
                s["venue_layout"]["zones"][z_idx]["y"] = json!(ny);
                self.venue.sel = Some(VenueSel::Zone(zid));
                self.commit_venue(s, false, false)?;
            }
            VenueDragKind::ZoneResize(z_idx) => {
                let [sx, sy0, sw, sh] = drag.start;
                let nw = (sw + ndx).clamp(60, 1000 - sx);
                let nh = (sh + ndy).clamp(60, 1000 - sy0);
                let zid = txt(&s["venue_layout"]["zones"][z_idx]["id"]);
                s["venue_layout"]["zones"][z_idx]["w"] = json!(nw);
                s["venue_layout"]["zones"][z_idx]["h"] = json!(nh);
                self.venue.sel = Some(VenueSel::Zone(zid));
                self.commit_venue(s, false, false)?;
            }
            VenueDragKind::PaletteCard(_) => {}
        }
        Ok(true)
    }
}
