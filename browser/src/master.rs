use super::*;
const COMMON: [(&str, &str); 9] = [
    ("id", "ID"),
    ("type", "型 ID"),
    ("name", "名称"),
    ("w", "幅 mm"),
    ("d", "奥行 mm"),
    ("h", "高さ mm"),
    ("notes", "注意事項"),
    ("evidence", "根拠"),
    ("verified", "確認日"),
];
const UNIT: [(&str, &str); 9] = [
    ("variant", "運搬仕様"),
    ("category", "分類"),
    ("maker", "メーカー"),
    ("model", "型番"),
    ("method", "取扱方法"),
    ("g", "総重量 kg"),
    ("stock", "保有総数（在庫）"),
    ("zone", "標準設置場所"),
    ("group", "標準荷降組"),
];
const VEHICLE: [(&str, &str); 7] = [
    ("plate", "代表車番（任意）"),
    ("fleet_count", "事務所保管台数（台）"),
    ("plates", "登録車番リスト（改行区切り）"),
    ("max", "最大積載量 kg"),
    ("left", "開口左端 mm"),
    ("door", "後部開口幅 mm"),
    ("high", "後部開口高 mm"),
];
const DETAILS: [(&str, &str); 4] = [
    ("rot", "許可回転 [0,1,2,3] × 90°"),
    ("com", "重心 [x,y,z] または null"),
    ("ties", "固定点 [[x,y,z]]"),
    ("fragile", "注意面"),
];
const FACES: [&str; 6] = ["L", "R", "F", "B", "U", "T"];
fn number(k: &str) -> bool {
    matches!(
        k,
        "w" | "d"
            | "h"
            | "g"
            | "max"
            | "stock"
            | "left"
            | "door"
            | "high"
            | "group"
            | "fleet_count"
    )
}
pub fn fields(tr: bool) -> Vec<(&'static str, &'static str)> {
    let mut list = COMMON.to_vec();
    list.extend_from_slice(if tr { &VEHICLE } else { &UNIT });
    list
}
pub fn blank(tr: bool) -> V {
    let mut v = if tr {
        json!({"blocks":[],"side":[]})
    } else {
        json!({"rot":[0],"mode":["自由","自由"],"rank":[1,1],"q":0,"com":null,"ties":[],"fragile":[],"casters":[],"handles":[]})
    };
    for (k, _) in fields(tr) {
        v[k] = if number(k) { json!(0) } else { json!("") }
    }
    v["revision"] = json!(1);
    v["type"] = json!("CSV");
    if tr {
        v["fleet_count"] = json!(1);
        v.as_object_mut().unwrap().remove("plates");
    } else {
        v["category"] = json!("未分類");
        v["variant"] = json!("未確認");
        v["method"] = json!("未確認");
        v["group"] = json!(1)
    }
    v
}
pub fn block(a: &V) -> String {
    let mut s = "<div class='form block-row'>".to_owned();
    for (i, title) in ["左から X", "前から Y", "幅", "奥行"]
        .into_iter()
        .enumerate()
    {
        s += &label(title, field(&format!("block{i}"), txt(&a[i]), "number"))
    }
    s + &b("removeBlock", "この障害物を外す") + "</div>"
}
impl App {
    pub fn list_key(&self) -> &'static str {
        if self.page == 3 {
            "trucks"
        } else {
            "units"
        }
    }
    pub fn catalog_status(&self) -> String {
        if !self.catalog_ready {
            return "元表の読み込みを確認中".into();
        }
        if self.catalog_locked() {
            return format!("第{}版・格納済み（閲覧専用）", self.catalog_revision);
        }
        if self.inventory_dirty() {
            return "編集中・未保存の変更あり".into();
        }
        if self.revising_catalog {
            return format!("第{}版から作成した下書き", self.catalog_revision);
        }
        "初回入力・架空サンプル".into()
    }
    pub fn catalog_intro(&self) -> String {
        let units = arr(&self.inventory["units"]);
        let total: i64 = units.iter().map(|u| n(&u["stock"])).sum();
        let cars: usize = arr(&self.inventory["trucks"])
            .iter()
            .map(|t| registered(t).count())
            .sum();
        let locked = self.catalog_locked();
        let status = self.catalog_status();
        let title = if self.page == 2 {
            "機材の保有総数"
        } else {
            "トラックと登録車番"
        };
        let mut actions = String::new();
        let hint = if locked {
            actions += &b("catalogRevise", "変更する・新版を作る");
            actions += &b(
                "catalogImport",
                if self.initial_demo() {
                    "デモに取り込む"
                } else {
                    "現在の案件へ取り込む"
                },
            );
            actions += &if self.initial_demo() {
                btn("festival", "新しいフェスを作る →", "primary")
            } else {
                btn("page:10", "案件の機材選出へ →", "primary")
            };
            let place = if is_master_app() {
                "このMacの「書類」内の Loadform2 フォルダ"
            } else {
                "このブラウザ内"
            };
            format!("保存先　{place}。変更は新版に記録します。既存の案件には自動で反映されません。")
        } else {
            if self.revising_catalog {
                actions += &b("catalogCancel", "新版の編集を取り消す");
            }
            if self.page == 2 {
                actions += &b("catalogSave", "データを確定保存して格納");
                actions += &btn("page:3", "次はトラック・車番を確認 →", "primary");
                "一覧の「保有総数」に会社で保有する全数を入力します。案件ごとの必要数は「フェス・機材選出」で指定します。".into()
            } else {
                actions += &btn("catalogSave", "データを確定保存して格納 →", "primary");
                "「詳細」で保管台数・車番・荷室寸法を入力します。確定保存すると機材とトラックが一緒に格納されます。".into()
            }
        };
        let dev = history::device_name();
        let meta_info = if self.confirmed_catalog.is_some() {
            let upd_time = if self.catalog_meta.updated_at.is_empty() {
                "記録なし".into()
            } else {
                relay::readable_jst(&self.catalog_meta.updated_at)
            };
            let upd_dev = if self.catalog_meta.device_name.is_empty() {
                dev.clone()
            } else {
                self.catalog_meta.device_name.clone()
            };
            format!(
                "<span>更新日時 <b>{}</b></span><span>更新端末 <b>{}</b></span>",
                esc(&upd_time),
                esc(&upd_dev)
            )
        } else {
            "<span>最終更新 <b>未確定</b></span>".into()
        };
        let transfer_out_btn = if self.confirmed_catalog.is_some() && !self.inventory_dirty() {
            b("catalogTransferOut", "元表を別の端末へ移す")
        } else {
            "<button type='button' disabled>元表を別の端末へ移す</button>".into()
        };
        let transfer_in_btn = if !self.inventory_dirty() && self.catalog_ready && !self.catalog_busy {
            b("catalogTransferIn", "別の端末の元表を受け取る")
        } else {
            "<button type='button' disabled>別の端末の元表を受け取る</button>".into()
        };
        let web_key_notice = if !is_master_app() {
            "<div class='prep-key-note'><strong>スタッフへ指示を送る前の準備（Web版 PC・iPad）：</strong>この端末から初めてスタッフ用リンクを送るには、管理者から受け取った「発行キーファイル」または発行キーの貼り付けが必要です。案件を作る前に端末の「ファイル」等へ用意しておいてください（LINE 等では送らないでください）。</div>"
        } else {
            ""
        };
        let origin_block = if self.sample_mode {
            format!(
                "<div><b>見本お試しモードの元表（端末名：<span>{}</span>）</b><small>ここでの変更・確定は見本専用です。自分の元表や通常案件には一切影響しません。</small></div>",
                esc(&dev)
            )
        } else if self.confirmed_catalog.is_some() {
            format!(
                "<div><b>この端末が元表の大元です</b>（端末名：<span>{}</span>｜第{}版）<small>元表はこの端末内にだけあります。別のPC・iPadには自動で移りません。案件の引き継ぎコードでは元表は移りません。</small></div>",
                esc(&dev),
                self.catalog_revision
            )
        } else {
            format!(
                "<div><b>元表はまだ確定保存されていません</b>（端末名：<span>{}</span>）<small>理由：この端末に確定済みの元表がまだありません。数量と車番を確認し、「データを確定保存して格納」を押すと、この端末が元表の大元になります。</small></div>",
                esc(&dev)
            )
        };
        let origin_tools = if self.sample_mode {
            String::new()
        } else {
            format!(
                "<div class='tools'>{}{transfer_out_btn}{transfer_in_btn}</div>",
                b("catalogRenameDevice", "端末名を変更")
            )
        };
        format!(
            "<section class='pad inventory-intro'>\
              <div class='bar'><div><h1>{title}</h1><span id='catalogState' class='{}'>{status}</span></div><div class='tools'>{actions}</div></div>\
              <p>{hint}</p>\
              <div class='catalog-counts'><span>機材 <b>{}</b> 種類</span><span>総保有数 <b id='stockTotal'>{total}</b> 点</span><span>登録車番 <b>{cars}</b> 台</span>{meta_info}</div>\
              <div class='catalog-origin-bar {}'>\
                <div class='bar'>\
                  {origin_block}\
                  {origin_tools}\
                </div>\
                <input type='file' id='catalogFileInput' accept='.json' hidden>\
              </div>\
              {web_key_notice}\
              <div id='catalogError' class='error' role='alert'></div>\
            </section>",
            if locked { "pass" } else { "pill" },
            units.len(),
            if self.confirmed_catalog.is_some() || self.sample_mode {
                ""
            } else {
                "origin-unconfirmed"
            },
        )
    }
    pub fn stock_input(&mut self, input: &Element, index: usize) -> R {
        self.require_editor()?;
        need(
            self.page == 2 && self.catalog_ready && !self.catalog_locked() && !self.catalog_busy,
            "元表を編集できません",
        )?;
        let raw = prop(input, "value");
        // A single edit can produce several input events. Compare to the value
        // originally rendered, so typing 120 does not create three revisions.
        let original = prop(input, "defaultValue")
            .parse::<i64>()
            .map_err(|_| "元の保有総数が不正です")?;
        let revision = input
            .get_attribute("data-revision")
            .and_then(|v| v.parse::<i64>().ok())
            .ok_or("機材の版を確認してください")?;
        let value = raw
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|v| (0..=100000).contains(v));
        let _ = input.set_attribute(
            "aria-invalid",
            if value.is_none() { "true" } else { "false" },
        );
        if let Some(value) = value {
            let u = self.inventory["units"]
                .get_mut(index)
                .ok_or("機材が見つかりません")?;
            if n(&u["stock"]) != value {
                u["stock"] = json!(value);
                u["revision"] = json!(revision + i64::from(original != value));
                self.inventory_edited = true;
            }
        }
        let invalid = find("[data-stock][aria-invalid=true]").is_some();
        let status = if invalid {
            "保有総数の入力を確認してください".into()
        } else {
            self.catalog_status()
        };
        text("#catalogState", &status);
        text("#roleBar", &format!("事務所マスター｜元表管理｜{status}"));
        let total: i64 = arr(&self.inventory["units"])
            .iter()
            .map(|u| n(&u["stock"]))
            .sum();
        text(
            "#stockTotal",
            &if invalid {
                "—".into()
            } else {
                total.to_string()
            },
        );
        text(
            "#catalogError",
            if invalid {
                "保有総数は 0〜100000 の整数で入力してください。"
            } else {
                ""
            },
        );
        Ok(())
    }
    pub fn master(&self) -> String {
        let mut s = format!(
            "<section><div class='head bar'><h2>{}</h2><div class='tools'>",
            if self.page == 2 {
                "機材一覧"
            } else {
                "トラック一覧"
            }
        );
        for (k, title) in [
            ("add", "新規登録"),
            ("csv", "CSV 出力"),
            ("importcsv", "CSV 取込"),
            ("template", "ひな形"),
        ] {
            if !self.catalog_locked() || k == "csv" {
                s += &b(k, title)
            }
        }
        s+="</div></div><div class='tools pad'><input id='filter' placeholder='ID・名称・メーカー検索'>";
        s += &label(
            "並び順",
            options(
                "sort",
                &self.sort,
                fields(self.page == 3)
                    .into_iter()
                    .map(|(k, title)| (k.into(), title.into())),
            ),
        );
        s += "</div><div id='sheet'>";
        s += &self.sheet("");
        s + "</div></section>"
    }
    pub fn sheet(&self, search: &str) -> String {
        self.make_sheet(search, self.page == 3)
    }
    fn make_sheet(&self, search: &str, tr: bool) -> String {
        let mut list = arr(&self.inventory[if tr { "trucks" } else { "units" }])
            .iter()
            .enumerate()
            .collect::<Vec<_>>();
        let key = self.sort.as_str();
        list.sort_by(|(_, u), (_, v)| {
            if number(key) {
                n(&u[key]).cmp(&n(&v[key]))
            } else {
                t(&u[key]).cmp(t(&v[key]))
            }
        });
        let mut rows = String::new();
        for (i, u) in list {
            if !fields(tr)
                .into_iter()
                .any(|(k, _)| txt(&u[k]).to_lowercase().contains(&search.to_lowercase()))
            {
                continue;
            }
            let quantity = if tr {
                format!("<b>{}</b> 台", u["fleet_count"])
            } else if self.catalog_locked() {
                format!("<b>{}</b> 点", u["stock"])
            } else {
                let disabled = if self.catalog_ready && !self.catalog_busy {
                    ""
                } else {
                    "disabled"
                };
                format!("<input class='stock-input' data-stock='{i}' data-revision='{}' aria-label='{} {} の保有総数' inputmode='numeric' autocomplete='off' value='{}' {disabled}> 点<small>0〜100000 の整数</small>",u["revision"],e(&u["id"]),e(&u["name"]),u["stock"])
            };
            let specs = if tr {
                format!(
                    "{}<small>開口 {} × {} mm　{}</small>",
                    esc(&registered(u).collect::<Vec<_>>().join(" / ")),
                    u["door"],
                    u["high"],
                    e(&u["side"])
                )
            } else {
                format!(
                    "{}<small>取っ手 {} / 車輪 {}</small>",
                    e(&u["zone"]),
                    arr(&u["handles"]).len(),
                    arr(&u["casters"]).len()
                )
            };
            let actions = if self.catalog_locked() {
                String::new()
            } else {
                format!(
                    "<td>{}{}</td>",
                    b(&format!("edit:{i}"), "詳細"),
                    b(&format!("copy:{i}"), "複製")
                )
            };
            rows += &format!("<tr><td>{}<small>{}</small></td><td class='stock-cell'>{quantity}</td><td>{}<small>{} {}</small></td><td>{} × {} × {}</td><td>{}</td><td>{specs}</td>{actions}</tr>",e(&u["id"]),e(&u["name"]),e(&u["type"]),e(&u["maker"]),e(&u[if tr{"plate"}else{"variant"}]),u["w"],u["d"],u["h"],kg(n(&u[if tr{"max"}else{"g"}])));
        }
        let count = if tr { "保管台数" } else { "保有総数" };
        let action = if self.catalog_locked() { "" } else { "|操作" };
        table(
            &format!("ID・名称|{count}|型・メーカー|幅 × 奥行 × 高さ mm|重量 kg|仕様{action}"),
            rows,
        )
    }
    pub fn edit(&mut self, mode: &str, i: usize) -> R {
        let tr = self.page == 3;
        self.original = (mode == "edit").then_some(i);
        let mut u = if mode == "add" {
            blank(tr)
        } else {
            self.inventory[self.list_key()][i].clone()
        };
        if mode != "edit" {
            for k in ["id", "name", "evidence", "verified"] {
                u[k] = json!("")
            }
            u["revision"] = json!(0);
            if tr {
                u["plate"] = json!("");
                u["plates"] = json!([]);
                u["fleet_count"] = json!(1)
            } else {
                u["q"] = json!(0)
            }
        }
        let mut s = "<div class='form'>".to_owned();
        for (k, title) in fields(tr) {
            let val = if matches!(k, "g" | "max") {
                kg(n(&u[k])).replace(',', "")
            } else {
                txt(&u[k])
            };
            let content = if k == "plates" {
                let list = arr(&u[k]).iter().map(e).collect::<Vec<_>>().join("\n");
                format!("<textarea name='plates' rows='3' placeholder='品川 100 あ 10-01'>{list}</textarea>")
            } else if k == "id" && mode == "edit" {
                format!("<input name='id' readonly value='{}'>", esc(&val))
            } else {
                field(k, val, if number(k) { "number" } else { "text" })
            };
            s += &label(title, content)
        }
        s += "</div><div id='diagram'></div>";
        if tr {
            s += "<h3>ウイング開口</h3>";
            for (key, name) in [("L", "左側"), ("R", "右側")] {
                let rows = arr(&u["side"])
                    .iter()
                    .filter(|x| x[0] == key)
                    .collect::<Vec<_>>();
                need(rows.len() <= 1, "同じ側に複数の開口があり編集できません")?;
                let a = rows.first().copied().unwrap_or(&V::Null);
                s += "<div class='wing-row form'>";
                s += &label(
                    name,
                    select(
                        &format!("use{key}"),
                        if a.is_null() { "無" } else { "有" },
                        &["無", "有"],
                    ),
                );
                for (j, title) in ["前端から mm", "開口長 mm", "高さ mm"]
                    .into_iter()
                    .enumerate()
                {
                    s += &label(title, field(&format!("{key}{j}"), n(&a[j + 1]), "number"))
                }
                s += "</div>"
            }
            s += "<h3>障害物</h3><div id='blocks'>";
            for a in arr(&u["blocks"]) {
                s += &block(a)
            }
            s += "</div>";
            s += &b("addBlock", "障害物を追加")
        } else {
            s += "<div class='tools'>";
            s += &b("grip", "取っ手追加");
            s += &b("wheel", "車輪追加");
            s += &b("mirror", "左右反転コピー");
            s += &select("pointKind", "取っ手", &["取っ手", "車輪"]);
            s += "</div><div id='parts'></div><div class='form'>";
            for (k, title) in DETAILS {
                s += &format!(
                    "<label>{title}<textarea name='{k}'>{}</textarea></label>",
                    esc(&u[k].to_string())
                )
            }
            s += "</div>"
        }
        self.draft = u;
        modal(
            if tr {
                "元表管理｜トラック・車番の詳細"
            } else {
                "元表管理｜機材詳細・保有総数"
            },
            s,
            btn("commit", "元表の下書きに反映", "primary"),
        );
        self.parts();
        self.diagram();
        Ok(())
    }
    fn parts(&self) {
        let mut s = String::new();
        for (k, prefix, title) in [("handles", "h", "取っ手"), ("casters", "c", "車輪")] {
            for (i, g) in arr(&self.draft[k]).iter().enumerate() {
                let base = format!("{prefix}{i}");
                s += &format!("<h3>{title} {}</h3><div class='form'>", i + 1);
                for (j, x) in ["x", "y", "z"].iter().enumerate() {
                    s += &label(x, field(&format!("{base}{x}"), &g["p"][j], "number"))
                }
                if k == "handles" {
                    s += &label("面", select(&format!("{base}face"), t(&g["face"]), &FACES));
                    s += &label(
                        "工程",
                        select(
                            &format!("{base}phase"),
                            t(&g["phase"]),
                            &["積込", "荷降", "両方"],
                        ),
                    );
                    for (a, l) in [("radius", "半径"), ("reach", "奥行")] {
                        s += &label(l, field(&format!("{base}{a}"), &g[a], "number"))
                    }
                } else {
                    s += &label(
                        "旋回",
                        field(&format!("{base}swivel"), &g["swivel"], "number"),
                    );
                    s += &label(
                        "ロック",
                        select(
                            &format!("{base}lock"),
                            if g["lock"] == true { "有" } else { "無" },
                            &["無", "有"],
                        ),
                    )
                }
                s += &b(
                    &format!("{}:{i}", if prefix == "h" { "dropH" } else { "dropC" }),
                    "外す",
                );
                s += "</div>"
            }
        }
        html("#parts", &s)
    }
    pub fn diagram(&self) {
        let dim = |k: &str| int(k).unwrap_or(0).clamp(1, 100000) as f64;
        let (w, d, h) = (dim("w"), dim("d"), dim("h"));
        if self.page == 3 {
            let mut s=format!("<div class='truck-plan'><svg class='diagram' viewBox='0 0 {w} {d}'><rect width='{w}' height='{d}' fill='#e3edfa'/>");
            for key in ["L", "R"] {
                if input(&format!("use{key}")) == "有" {
                    s += &format!(
                        "<path d='M{} {}v{}' stroke='#00866a' stroke-width='70'/>",
                        if key == "L" { 0. } else { w },
                        dim(&format!("{key}0")),
                        dim(&format!("{key}1"))
                    )
                }
            }
            for a in read_blocks().unwrap_or_default() {
                s += &format!(
                    "<rect x='{}' y='{}' width='{}' height='{}' fill='#555'/>",
                    a[0], a[1], a[2], a[3]
                )
            }
            let high = dim("high");
            s+=&format!("</svg><svg class='diagram' viewBox='0 0 {w} {h}'><rect width='{w}' height='{h}' fill='#dde6f0'/><rect x='{}' y='{}' width='{}' height='{high}' fill='#2f66cb'/></svg></div>",dim("left"),h-high,dim("door"));
            html("#diagram", &s);
            return;
        }
        let mut s="<small>面をクリックして取っ手・車輪を追加</small><svg class='diagram' viewBox='0 0 720 156'>".to_owned();
        for (i, name) in ["左", "右", "前", "後", "底", "上"].iter().enumerate() {
            let width = if i < 2 { d } else { w };
            let height = if i < 4 { h } else { d };
            let scale = 108. / width.max(height);
            let x = (i * 120 + 4) as f64;
            s+=&format!("<text x='{x}' y='18'>{name}</text><rect data-face='{i}' x='{x}' y='30' width='{}' height='{}' fill='#a8c2e8' stroke='#315685'/>",width*scale,height*scale);
            for g in arr(&self.draft["handles"])
                .iter()
                .filter(|g| g["face"] == FACES[i])
                .chain(arr(&self.draft["casters"]).iter().filter(|_| i == 4))
            {
                let p = &g["p"];
                let px = x + n(&p[usize::from(i < 2)]) as f64 * scale;
                let py = 30.
                    + if i < 4 {
                        h - n(&p[2]) as f64
                    } else {
                        n(&p[1]) as f64
                    } * scale;
                s+=&format!("<circle pointer-events='none' cx='{px}' cy='{py}' r='4' fill='{}' stroke='#223'/>",if g["face"].is_null(){"#223"}else{"white"})
            }
        }
        html("#diagram", &(s + "</svg>"))
    }
    fn sync(&mut self) -> R {
        let tr = self.page == 3;
        let u = &mut self.draft;
        for (k, _) in fields(tr) {
            u[k] = if k == "plates" {
                json!(input(k)
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .collect::<Vec<_>>())
            } else if matches!(k, "g" | "max") {
                json!(grams(&input(k))?)
            } else if number(k) {
                json!(int(k)?)
            } else {
                json!(input(k))
            }
        }
        if tr {
            let mut sides = arr(&u["side"])
                .iter()
                .filter(|v| !matches!(t(&v[0]), "L" | "R"))
                .cloned()
                .collect::<Vec<_>>();
            for (key, name) in [("L", "左側"), ("R", "右側")] {
                if input(&format!("use{key}")) == "有" {
                    sides.push(json!([
                        key,
                        int(&format!("{key}0"))?,
                        int(&format!("{key}1"))?,
                        int(&format!("{key}2"))?
                    ]));
                    let mut test = u.clone();
                    test["side"] = json!(sides);
                    need(side(&test, name).is_some(), "開口寸法を確認してください")?
                }
            }
            u["side"] = json!(sides);
            u["blocks"] = json!(read_blocks()?);
            return Ok(());
        }
        for (key, prefix) in [("handles", "h"), ("casters", "c")] {
            for (i, g) in u[key].as_array_mut().unwrap().iter_mut().enumerate() {
                let name = |k: &str| format!("{prefix}{i}{k}");
                for (j, ax) in ["x", "y", "z"].iter().enumerate() {
                    g["p"][j] = json!(int(&name(ax))?)
                }
                if key == "handles" {
                    for k in ["phase", "face"] {
                        g[k] = json!(input(&name(k)))
                    }
                    for k in ["radius", "reach"] {
                        g[k] = json!(int(&name(k))?)
                    }
                } else {
                    g["lock"] = json!(input(&name("lock")) == "有");
                    g["swivel"] = json!(int(&name("swivel"))?)
                }
            }
        }
        Ok(())
    }
    pub fn point(&mut self, action: &str, i: usize, x: f64, y: f64) -> R {
        self.sync()?;
        let u = &mut self.draft;
        let [w, d, h] = size(u, 0).map(|x| x as f64);
        need(
            w.min(d).min(h) > 0. && w.max(d).max(h) <= 100000.,
            "寸法を先に入力してください",
        )?;
        match action {
            "dropH" | "dropC" => {
                u[if action == "dropH" {
                    "handles"
                } else {
                    "casters"
                }]
                .as_array_mut()
                .unwrap()
                .remove(i);
            }
            "mirror" => {
                let mut capped = false;
                for key in ["handles", "casters"] {
                    let list = u[key].as_array_mut().unwrap();
                    for mut g in list.clone() {
                        g["p"][0] = json!((w as i64).saturating_sub(n(&g["p"][0])));
                        if matches!(t(&g["face"]), "L" | "R") {
                            g["face"] = json!(if g["face"] == "L" { "R" } else { "L" })
                        }
                        if !list.iter().any(|v| v["p"] == g["p"]) {
                            if list.len() >= 16 {
                                capped = true;
                                break;
                            }
                            list.push(g)
                        }
                    }
                }
                if capped {
                    toast("上限16件に達したため一部を省略しました")
                }
            }
            _ => {
                let wheel = action == "wheel" || action == "face" && input("pointKind") == "車輪";
                let f = match action {
                    "grip" => 3,
                    "wheel" => 4,
                    _ => i,
                };
                need(!wheel || f == 4, "車輪は底面を選択してください")?;
                let p = [
                    if f < 2 { f as f64 * w } else { x * w },
                    if f < 2 {
                        x * d
                    } else if f < 4 {
                        (f - 2) as f64 * d
                    } else {
                        y * d
                    },
                    if f < 4 {
                        h * (1. - y)
                    } else {
                        (f - 4) as f64 * h
                    },
                ]
                .map(|a| a.round() as i64);
                let list = u[if wheel { "casters" } else { "handles" }]
                    .as_array_mut()
                    .unwrap();
                need(list.len() < 16, "16件までです")?;
                list.push(if wheel {
                    json!({"p":p,"swivel":60,"lock":false})
                } else {
                    json!({"p":p,"face":FACES[f],"radius":75,"reach":110,"phase":"両方"})
                })
            }
        }
        self.parts();
        self.diagram();
        Ok(())
    }
    pub fn commit(&mut self) -> R {
        self.sync()?;
        let mut v = self.draft.clone();
        if self.page == 2 {
            for (k, _) in DETAILS {
                v[k] = parse(&input(k))?
            }
        }
        v["revision"] = json!(n(&v["revision"]) + 1);
        let mut s = self.inventory.clone();
        let list = s[self.list_key()].as_array_mut().unwrap();
        if let Some(i) = self.original {
            list[i] = v
        } else {
            list.push(v)
        }
        self.change_inventory(s)
    }
}
fn read_blocks() -> R<Vec<V>> {
    let nodes = el("#blocks").query_selector_all(".block-row").unwrap();
    let mut rows = vec![];
    for i in 0..nodes.length() {
        let row: Element = nodes.get(i).unwrap().unchecked_into();
        let mut vals = vec![];
        for j in 0..4 {
            let x = row
                .query_selector(&format!("[name=block{j}]"))
                .unwrap()
                .unwrap();
            vals.push(
                prop(&x, "value")
                    .parse::<i64>()
                    .map_err(|_| "障害物の値を入力してください")?,
            )
        }
        rows.push(json!(vals))
    }
    Ok(rows)
}
