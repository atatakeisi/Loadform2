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
pub fn number(k: &str) -> bool {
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
            | "floor_h"
    )
}
pub fn fields(tr: bool) -> Vec<(&'static str, &'static str)> {
    let mut list = COMMON.to_vec();
    list.extend_from_slice(if tr { &VEHICLE } else { &UNIT });
    list
}
pub fn blank(tr: bool) -> V {
    let mut v = if tr {
        json!({
            "blocks": [],
            "obstacle_meta": [],
            "side": [],
            "vehicle_kind": "未設定",
            "rear_door": "",
            "floor_h": 0,
            "ceiling_note": "",
            "dim_note": "",
            "payload_note": "",
            "plate_records": []
        })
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
pub const PRESET_LABELS: [&str; 7] = [
    "ハイエース標準（バン）",
    "ハイエースロング（バン）",
    "キャラバン標準（バン）",
    "軽バン",
    "2tボックス",
    "2tウイング",
    "4tボックス",
];
pub fn preset_truck(idx: usize) -> V {
    let mut v = blank(true);
    v["preset_used"] = json!(true);
    match idx {
        0 => {
            v["vehicle_kind"] = json!("バン");
            v["name"] = json!("ハイエース標準（参考値・要実測）");
            v["w"] = json!(1520);
            v["d"] = json!(3000);
            v["h"] = json!(1320);
            v["left"] = json!(90);
            v["door"] = json!(1340);
            v["high"] = json!(1220);
            v["max"] = json!(1000000);
            v["rear_door"] = json!("跳ね上げ");
            v["floor_h"] = json!(620);
            v["payload_note"] = json!("乗員・燃料・工具を含めた残りの積載可能重量に注意してください");
            v["dim_note"] = json!("タイヤハウス間幅は約 1160 mm 目安。内張り・架装により変わります");
            v["side"] = json!([["L", 350, 950, 1180], ["R", 350, 950, 1180]]);
            v["blocks"] = json!([[0, 1750, 180, 700], [1340, 1750, 180, 700]]);
            v["obstacle_meta"] = json!([
                {"name": "左タイヤハウス", "kind": "タイヤハウス", "h": 320, "stackable": true, "foldable": false},
                {"name": "右タイヤハウス", "kind": "タイヤハウス", "h": 320, "stackable": true, "foldable": false}
            ]);
        }
        1 => {
            v["vehicle_kind"] = json!("バン");
            v["name"] = json!("ハイエースロング（参考値・要実測）");
            v["w"] = json!(1700);
            v["d"] = json!(3540);
            v["h"] = json!(1560);
            v["left"] = json!(90);
            v["door"] = json!(1520);
            v["high"] = json!(1450);
            v["max"] = json!(1000000);
            v["rear_door"] = json!("跳ね上げ");
            v["floor_h"] = json!(620);
            v["payload_note"] = json!("乗員・燃料・架装重量を差し引いて確認してください");
            v["side"] = json!([["L", 400, 1000, 1300], ["R", 400, 1000, 1300]]);
            v["blocks"] = json!([[0, 2100, 180, 720], [1520, 2100, 180, 720]]);
            v["obstacle_meta"] = json!([
                {"name": "左タイヤハウス", "kind": "タイヤハウス", "h": 320, "stackable": true, "foldable": false},
                {"name": "右タイヤハウス", "kind": "タイヤハウス", "h": 320, "stackable": true, "foldable": false}
            ]);
        }
        2 => {
            v["vehicle_kind"] = json!("バン");
            v["name"] = json!("キャラバン標準（参考値・要実測）");
            v["w"] = json!(1520);
            v["d"] = json!(3050);
            v["h"] = json!(1325);
            v["left"] = json!(85);
            v["door"] = json!(1350);
            v["high"] = json!(1230);
            v["max"] = json!(1000000);
            v["rear_door"] = json!("跳ね上げ");
            v["floor_h"] = json!(620);
            v["payload_note"] = json!("乗員・燃料を含めた残り積載量を確認してください");
            v["side"] = json!([["L", 350, 950, 1180], ["R", 350, 950, 1180]]);
            v["blocks"] = json!([[0, 1800, 180, 700], [1340, 1800, 180, 700]]);
            v["obstacle_meta"] = json!([
                {"name": "左タイヤハウス", "kind": "タイヤハウス", "h": 320, "stackable": true, "foldable": false},
                {"name": "右タイヤハウス", "kind": "タイヤハウス", "h": 320, "stackable": true, "foldable": false}
            ]);
        }
        3 => {
            v["vehicle_kind"] = json!("軽バン");
            v["name"] = json!("軽バン（参考値・要実測）");
            v["w"] = json!(1320);
            v["d"] = json!(1900);
            v["h"] = json!(1240);
            v["left"] = json!(60);
            v["door"] = json!(1200);
            v["high"] = json!(1160);
            v["max"] = json!(350000);
            v["rear_door"] = json!("跳ね上げ");
            v["floor_h"] = json!(650);
            v["payload_note"] = json!("軽バンは最大積載量 350 kg 以下が多く、2名乗車時はさらに余裕が減ります");
            v["side"] = json!([["L", 250, 650, 1080], ["R", 250, 650, 1080]]);
        }
        4 => {
            v["vehicle_kind"] = json!("ボックス車");
            v["name"] = json!("2tボックス（参考値・要実測）");
            v["w"] = json!(1780);
            v["d"] = json!(3100);
            v["h"] = json!(2050);
            v["left"] = json!(25);
            v["door"] = json!(1730);
            v["high"] = json!(1980);
            v["max"] = json!(2000000);
            v["rear_door"] = json!("観音開き");
            v["floor_h"] = json!(850);
        }
        5 => {
            v["vehicle_kind"] = json!("ウイング車");
            v["name"] = json!("2tウイング（参考値・要実測）");
            v["w"] = json!(2080);
            v["d"] = json!(4300);
            v["h"] = json!(2150);
            v["left"] = json!(25);
            v["door"] = json!(2030);
            v["high"] = json!(2080);
            v["max"] = json!(2000000);
            v["rear_door"] = json!("観音開き");
            v["floor_h"] = json!(900);
            v["side"] = json!([["L", 100, 4100, 2050], ["R", 100, 4100, 2050]]);
        }
        _ => {
            v["vehicle_kind"] = json!("ボックス車");
            v["name"] = json!("4tボックス（参考値・要実測）");
            v["w"] = json!(2350);
            v["d"] = json!(6200);
            v["h"] = json!(2350);
            v["left"] = json!(25);
            v["door"] = json!(2300);
            v["high"] = json!(2250);
            v["max"] = json!(3000000);
            v["rear_door"] = json!("観音開き");
            v["floor_h"] = json!(1050);
        }
    }
    v
}
pub fn measure_guide_svg() -> &'static str {
    "<details class='measure-guide'><summary>📏 寸法の測り方ガイド（荷室長・幅・高・後部開口・タイヤハウス間幅）</summary>\
      <p style='margin:6px 0'>カタログの最大値ではなく、<strong>内張り・出っ張りの内側で実際に機材が入る有効寸法</strong>を巻尺で測ってください。</p>\
      <svg viewBox='0 0 700 220' role='img' aria-label='荷室寸法の測り方図解' style='width:100%;max-width:680px;height:auto;background:#f8fbff;border:1px solid #d4e0f0;border-radius:8px'>\
        <rect x='24' y='28' width='290' height='152' rx='8' fill='#e8f1fd' stroke='#1d4ed8' stroke-width='2'/>\
        <text x='169' y='20' text-anchor='middle' fill='#13233e' font-size='12' font-weight='800'>上から見た図（荷室長・幅・タイヤハウス間）</text>\
        <rect x='24' y='118' width='36' height='46' fill='#8a5a10' opacity='0.75'/>\
        <rect x='278' y='118' width='36' height='46' fill='#8a5a10' opacity='0.75'/>\
        <text x='169' y='52' text-anchor='middle' fill='#1d4ed8' font-size='11' font-weight='700'>← 荷室幅（内張り間の有効幅 w）→</text>\
        <line x1='30' y1='60' x2='308' y2='60' stroke='#1d4ed8' stroke-width='1.5' stroke-dasharray='4 3'/>\
        <text x='169' y='145' text-anchor='middle' fill='#8a5a10' font-size='11' font-weight='700'>← タイヤハウス間幅 →</text>\
        <line x1='62' y1='152' x2='276' y2='152' stroke='#8a5a10' stroke-width='1.5'/>\
        <text x='169' y='198' text-anchor='middle' fill='#14532d' font-size='11' font-weight='700'>前（運転席側）→ 後（バックドア側）＝ 荷室長（奥行 d）</text>\
        <line x1='24' y1='78' x2='24' y2='110' stroke='#14532d' stroke-width='5'/>\
        <text x='32' y='98' fill='#14532d' font-size='10' font-weight='700'>側面スライドドア</text>\
        <rect x='370' y='28' width='290' height='152' rx='8' fill='#eef2f7' stroke='#334155' stroke-width='2'/>\
        <text x='515' y='20' text-anchor='middle' fill='#13233e' font-size='12' font-weight='800'>後ろから見た図（後部開口幅・開口高・床面高）</text>\
        <rect x='396' y='48' width='238' height='118' fill='#dbeafe' stroke='#2256cf' stroke-width='2'/>\
        <text x='515' y='88' text-anchor='middle' fill='#1d4ed8' font-size='11.5' font-weight='700'>← 後部開口幅（ゴム枠の内側 door）→</text>\
        <text x='515' y='118' text-anchor='middle' fill='#1d4ed8' font-size='11.5' font-weight='700'>↕ 後部開口高（床〜上枠 high）</text>\
        <text x='515' y='148' text-anchor='middle' fill='#475569' font-size='10.5'>※ 荷室高(h)は室内天井の最も低い部分</text>\
        <line x1='370' y1='194' x2='660' y2='194' stroke='#64748b' stroke-width='2'/>\
        <text x='515' y='210' text-anchor='middle' fill='#475569' font-size='11' font-weight='700'>地面〜荷室床面 ＝ 床面の高さ（floor_h）</text>\
      </svg>\
    </details>"
}
pub fn block(a: &V) -> String {
    block_with_meta(a, None)
}
pub fn block_with_meta(a: &V, meta: Option<&V>) -> String {
    let bname = meta.map(|m| t(&m["name"])).unwrap_or("");
    let bkind = meta
        .map(|m| t(&m["kind"]))
        .filter(|s| !s.is_empty())
        .unwrap_or("その他");
    let bh = meta
        .and_then(|m| m.get("h"))
        .and_then(V::as_i64)
        .map(|v| v.to_string())
        .unwrap_or_default();
    let bstack = if meta.is_some_and(|m| m["stackable"] == true) {
        "可"
    } else {
        "不可"
    };
    let bfold = if meta.is_some_and(|m| m["foldable"] == true) {
        "倒せる"
    } else {
        "固定"
    };
    let mut s = "<div class='form block-row'>".to_owned();
    s += &label(
        "名称（例：左タイヤハウス）",
        format!(
            "<input name='blockName' type='text' maxlength='60' value='{}' placeholder='例：左タイヤハウス'>",
            esc(bname)
        ),
    );
    s += &label("種類", select("blockKind", bkind, &OBSTACLE_KINDS));
    for (i, title) in ["左から X mm", "前から Y mm", "幅 mm", "奥行 mm"]
        .into_iter()
        .enumerate()
    {
        s += &label(title, field(&format!("block{i}"), txt(&a[i]), "number"))
    }
    s += &label(
        "高さ mm（空欄＝不明・安全側判定）",
        format!(
            "<input name='blockH' type='number' min='1' max='100000' value='{}' placeholder='不明'>",
            esc(&bh)
        ),
    );
    s += &label("上載せ判断", select("blockStack", bstack, &["不可", "可"]));
    s += &label("座席可倒", select("blockFold", bfold, &["固定", "倒せる"]));
    s + &b("removeBlock", "この障害物を外す") + "</div>"
}
pub fn plate_record_row(rec: &V) -> String {
    let p = t(&rec["plate"]);
    let own = t(&rec["ownership"]);
    let own = if OWNERSHIPS.contains(&own) {
        own
    } else {
        "自社"
    };
    let depot = t(&rec["depot"]);
    let note = t(&rec["note"]);
    format!(
        "<div class='form plate-rec-row'>\
          <label>実車の車番<input name='prPlate' maxlength='40' value='{}' placeholder='例：品川 400 あ 11-11'></label>\
          {}\
          <label>保管場所<input name='prDepot' maxlength='60' value='{}' placeholder='例：本社倉庫'></label>\
          <label>注意事項<input name='prNote' maxlength='120' value='{}' placeholder='例：ETCあり・冬タイヤ'></label>\
          {}\
        </div>",
        esc(p),
        label("所有区分", select("prOwn", own, &OWNERSHIPS)),
        esc(depot),
        esc(note),
        b("removePlateRecord", "外す")
    )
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
            "車両（トラック・バン）と登録車番"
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
                actions += &btn("page:3", "次は車両（トラック・バン）・車番を確認 →", "primary");
                "一覧の「保有総数」に会社で保有する全数を入力します。案件ごとの必要数は「フェス・機材選出」で指定します。".into()
            } else {
                actions += &btn("catalogSave", "データを確定保存して格納 →", "primary");
                "トラックだけでなくハイエース等のバン・ワゴン・軽バンも登録できます。「新規登録」または「詳細」で車両の型・寸法・実車の車番を入力し、確定保存してください。".into()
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
        let tr = self.page == 3;
        let trucks_len = arr(&self.inventory["trucks"]).len();
        let total_plates: usize = arr(&self.inventory["trucks"])
            .iter()
            .map(|t| registered(t).count())
            .sum();
        let at_limit = tr && trucks_len >= MAX_TRUCK_TYPES;
        let mut s = format!(
            "<section><div class='head bar'><h2>{}</h2><div class='tools'>",
            if self.page == 2 {
                "機材一覧"
            } else {
                "車両（トラック・バン）の型と登録車番"
            }
        );
        for (k, title) in [
            ("add", if tr { "＋ 車両を新規登録" } else { "新規登録" }),
            ("csv", "CSV 出力"),
            ("importcsv", "CSV 取込"),
            ("template", "ひな形"),
        ] {
            if !self.catalog_locked() || k == "csv" {
                if k == "add" && at_limit {
                    s += "<button type='button' disabled title='車両の型は最大300種類までです'>上限300種類に到達</button>";
                } else if k == "add" && tr {
                    s += &btn(k, title, "primary");
                } else {
                    s += &b(k, title)
                }
            }
        }
        s += "</div></div>";
        if tr {
            let warn = if trucks_len >= MAX_TRUCK_TYPES {
                " <span class='bad'>上限（300種類）に達しています</span>"
            } else if total_plates >= 30 {
                " <span class='notice'>登録台数が多いため下の検索・車種絞り込みをご利用ください</span>"
            } else {
                ""
            };
            s += &format!(
                "<div class='limits-strip'>\
                  <strong>上限と目安：</strong>車両の型 <b>{trucks_len} / 300 種類</b>｜登録車番 <b>{total_plates} 台</b>（1種類あたり最大 100 台・元表ファイル上限 8 MB）｜1案件で使える台数 <b>最大 10 台</b>{warn}\
                </div>"
            );
        }
        s += &format!(
            "<div class='tools pad'><input id='filter' type='search' placeholder='{}'>",
            if tr {
                "車両名・車種区分・車番・保管場所で検索"
            } else {
                "ID・名称・メーカー検索"
            }
        );
        if tr {
            let kind_opts = std::iter::once(("".to_owned(), "すべての車種区分".to_owned())).chain(
                VEHICLE_KINDS
                    .iter()
                    .map(|k| ((*k).to_owned(), (*k).to_owned())),
            );
            s += &label("車種区分", options("kindFilter", "", kind_opts));
            let sort_opts = [
                ("name", "名称順"),
                ("vehicle_kind", "車種区分順"),
                ("max", "最大積載量順"),
                ("fleet_count", "保管台数順"),
                ("id", "ID順"),
            ]
            .into_iter()
            .map(|(k, l)| (k.to_owned(), l.to_owned()));
            s += &label("並び順", options("sort", &self.sort, sort_opts));
        } else {
            s += &label(
                "並び順",
                options(
                    "sort",
                    &self.sort,
                    fields(false)
                        .into_iter()
                        .map(|(k, title)| (k.into(), title.into())),
                ),
            );
        }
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
        let kind_filter = if tr { input("kindFilter") } else { String::new() };
        let key = self.sort.as_str();
        list.sort_by(|(_, u), (_, v)| {
            if key == "vehicle_kind" {
                vehicle_kind(u).cmp(vehicle_kind(v))
            } else if number(key) {
                n(&u[key]).cmp(&n(&v[key]))
            } else {
                t(&u[key]).cmp(t(&v[key]))
            }
        });
        let q = search.to_lowercase();
        let mut rows = String::new();
        for (i, u) in list {
            if tr && !kind_filter.is_empty() && vehicle_kind(u) != kind_filter {
                continue;
            }
            if !q.is_empty() {
                let basic = fields(tr)
                    .into_iter()
                    .any(|(k, _)| txt(&u[k]).to_lowercase().contains(&q));
                let extra = tr
                    && (vehicle_kind(u).to_lowercase().contains(&q)
                        || registered(u).any(|p| p.to_lowercase().contains(&q))
                        || arr(&u["plate_records"]).iter().any(|r| {
                            t(&r["depot"]).to_lowercase().contains(&q)
                                || t(&r["note"]).to_lowercase().contains(&q)
                        }));
                if !basic && !extra {
                    continue;
                }
            }
            let quantity = if tr {
                format!(
                    "<b>{}</b> 台<small>車番 {} 件</small>",
                    u["fleet_count"],
                    registered(u).count()
                )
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
                let plates_vec: Vec<&str> = registered(u).collect();
                let plate_disp = if plates_vec.is_empty() {
                    "車番未登録".into()
                } else if plates_vec.len() <= 3 {
                    plates_vec.join(" / ")
                } else {
                    format!(
                        "{} 他 {} 台",
                        plates_vec[..2].join(" / "),
                        plates_vec.len() - 2
                    )
                };
                let sides: Vec<&str> = arr(&u["side"])
                    .iter()
                    .filter_map(|x| match t(&x[0]) {
                        "L" => Some(if is_van_like(u) { "左スライド" } else { "左開口" }),
                        "R" => Some(if is_van_like(u) { "右スライド" } else { "右開口" }),
                        _ => None,
                    })
                    .collect();
                let obs_count = arr(&u["blocks"]).len();
                let door_info = if t(&u["rear_door"]).is_empty() {
                    format!("後部開口 {}×{} mm", u["door"], u["high"])
                } else {
                    format!("後部{} {}×{} mm", t(&u["rear_door"]), u["door"], u["high"])
                };
                let extra_tags = format!(
                    "{}{}{}",
                    door_info,
                    if sides.is_empty() {
                        String::new()
                    } else {
                        format!("・{}", sides.join("／"))
                    },
                    if obs_count > 0 {
                        format!("・障害物 {obs_count} 件")
                    } else {
                        String::new()
                    }
                );
                format!(
                    "{}<small>{}</small>",
                    esc(&plate_disp),
                    esc(&extra_tags)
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
                    if tr && arr(&self.inventory["trucks"]).len() >= MAX_TRUCK_TYPES {
                        String::new()
                    } else {
                        b(&format!("copy:{i}"), "複製")
                    }
                )
            };
            if tr {
                let kind_badge = format!("<span class='pill'>{}</span>", esc(vehicle_kind(u)));
                let floor = if n(&u["floor_h"]) > 0 {
                    format!("<small>床面高 {} mm</small>", u["floor_h"])
                } else {
                    String::new()
                };
                rows += &format!(
                    "<tr><td><b>{}</b> {kind_badge}<small>ID: {}</small></td><td class='stock-cell'>{quantity}</td><td>{} × {} × {} mm{floor}</td><td>{} kg</td><td>{specs}</td>{actions}</tr>",
                    e(&u["name"]),
                    e(&u["id"]),
                    u["w"],
                    u["d"],
                    u["h"],
                    kg(n(&u["max"]))
                );
            } else {
                rows += &format!("<tr><td>{}<small>{}</small></td><td class='stock-cell'>{quantity}</td><td>{}<small>{} {}</small></td><td>{} × {} × {}</td><td>{}</td><td>{specs}</td>{actions}</tr>",e(&u["id"]),e(&u["name"]),e(&u["type"]),e(&u["maker"]),e(&u["variant"]),u["w"],u["d"],u["h"],kg(n(&u["g"])));
            }
        }
        let action = if self.catalog_locked() { "" } else { "|操作" };
        if tr {
            if rows.is_empty() {
                rows = "<tr><td colspan='6'>条件に一致する車両はありません。検索語や車種区分を見直してください。</td></tr>".into();
            }
            table(
                &format!("車両の型・車種区分|保管・車番数|荷室（幅×奥行×高）|最大積載量|実車の車番・開口・障害物{action}"),
                rows,
            )
        } else {
            table(
                &format!("ID・名称|保有総数|型・メーカー|幅 × 奥行 × 高さ mm|重量 kg|仕様{action}"),
                rows,
            )
        }
    }
    fn next_truck_id(&self) -> String {
        let existing: std::collections::HashSet<&str> = arr(&self.inventory["trucks"])
            .iter()
            .chain(arr(&self.s["trucks"]).iter())
            .map(|tr| t(&tr["id"]))
            .collect();
        for num in 1..=999 {
            let cand = format!("V{num:02}");
            if !existing.contains(cand.as_str()) {
                return cand;
            }
        }
        format!("V{}", new_id().chars().take(6).collect::<String>())
    }
    fn render_truck_modal(&mut self, mode: &str) -> R {
        let u = &self.draft;
        let kind = vehicle_kind(u);
        let rear_door = t(&u["rear_door"]);
        let floor_h = n(&u["floor_h"]);
        let preset_btns: String = PRESET_LABELS
            .iter()
            .enumerate()
            .map(|(idx, lbl)| b(&format!("applyPreset:{idx}"), lbl))
            .collect();
        let preset_warn = if u["preset_used"] == true {
            "<div id='presetWarn' class='edition-draft-note' role='alert'><strong>⚠ 代表的な型の参考値を入れています。</strong>実車寸法は年式・架装・座席・内張りで変わります。必ず実測して修正してください（メーカー公称値を確定値として扱わないでください）。</div>"
        } else {
            "<div id='presetWarn' class='hint-box'>代表的な型から初期値を入れて、あとから実測値に直すこともできます。実車寸法は年式・架装・座席・内張りで変わるため必ず実測してください。</div>"
        };
        let plates_text = arr(&u["plates"]).iter().map(e).collect::<Vec<_>>().join("\n");
        let mut plate_rec_html = String::new();
        for rec in arr(&u["plate_records"]) {
            plate_rec_html += &plate_record_row(rec);
        }
        let mut side_html = String::new();
        for (key, name) in [("L", "左側（スライドドア／ウイング）"), ("R", "右側（スライドドア／ウイング）")] {
            let rows = arr(&u["side"])
                .iter()
                .filter(|x| x[0] == key)
                .collect::<Vec<_>>();
            need(rows.len() <= 1, "同じ側に複数の開口があり編集できません")?;
            let a = rows.first().copied().unwrap_or(&V::Null);
            side_html += "<div class='wing-row form'>";
            side_html += &label(
                name,
                select(
                    &format!("use{key}"),
                    if a.is_null() { "無" } else { "有" },
                    &["無", "有"],
                ),
            );
            for (j, title) in ["前端から mm", "開口幅 mm", "開口高 mm"]
                .into_iter()
                .enumerate()
            {
                side_html += &label(title, field(&format!("{key}{j}"), n(&a[j + 1]), "number"))
            }
            let step = if key == "L" { "step_l" } else { "step_r" };
            side_html += &label("段差 mm（任意）", field(step, txt(&u[step]), "number"));
            side_html += "</div>";
        }
        let mut blocks_html = String::new();
        let meta_arr = arr(&u["obstacle_meta"]);
        for (bi, a) in arr(&u["blocks"]).iter().enumerate() {
            blocks_html += &block_with_meta(a, meta_arr.get(bi));
        }
        let id_input = if mode == "edit" {
            format!("<input name='id' readonly value='{}'>", e(&u["id"]))
        } else {
            field("id", txt(&u["id"]), "text")
        };
        let body = format!(
            "<div class='vehicle-wizard'>\
              <section class='vw-step'>\
                <h3><span class='vw-num'>1</span>車種区分を選ぶ</h3>\
                <div class='form'>{}</div>\
                <small>※ 車種区分は見た目と案内のためです。積載計算には下の荷室寸法・開口・障害物・最大積載量を使います。</small>\
              </section>\
              <section class='vw-step'>\
                <h3><span class='vw-num'>2</span>車両の型名を入れる</h3>\
                <div class='form'>{}</div>\
              </section>\
              <section class='vw-step'>\
                <h3><span class='vw-num'>3</span>荷室・開口・積載量を入れる（代表型から初期値も可）</h3>\
                <div class='preset-bar'><small>代表的な型から参考値を入れる：</small><div class='tools'>{preset_btns}</div></div>\
                {preset_warn}\
                {}\
                <div class='form' style='margin-top:10px'>{}{}{}{}{}{}{}{}{}{}{}{}</div>\
              </section>\
              <section class='vw-step'>\
                <h3><span class='vw-num'>4</span>実車の車番を登録する（同じ型で最大 100 台まで）</h3>\
                <p style='margin:4px 0 8px'><small>同じ型のバンやトラックを車番違いで複数台登録できます。1行に1台ずつ入力してください。</small></p>\
                <div class='form'>\
                  {}\
                  {}\
                  <label style='grid-column:1/-1'>登録車番リスト（1行に1台・最大100件）<textarea name='plates' rows='3' placeholder='例：\n品川 400 あ 11-11\n品川 400 あ 22-22'>{plates_text}</textarea></label>\
                </div>\
                <details style='margin-top:8px'><summary>実車ごとの詳細（所有／レンタル・保管場所・メモ）</summary>\
                  <div id='plateRecords' style='margin-top:8px'>{plate_rec_html}</div>\
                  <div style='margin-top:6px'>{}</div>\
                </details>\
              </section>\
              <section class='vw-step'>\
                <h3><span class='vw-num'>5</span>側面スライドドア・ウイング開口 ＆ 障害物（タイヤハウス・座席・棚・仕切り）</h3>\
                {side_html}\
                <h4 style='margin:12px 0 6px'>障害物（最大 100 件・高さ不明は安全側で天井まで干渉扱い）</h4>\
                <div class='tools' style='margin-bottom:8px'>{}{}{}{}</div>\
                <div id='blocks'>{blocks_html}</div>\
              </section>\
              <section class='vw-step'>\
                <h3><span class='vw-num'>6</span>確認図（荷室・後部開口）と入力値の照合</h3>\
                <div id='diagram'></div>\
              </section>\
              <details class='advanced-fields'><summary>詳細管理項目（内部ID・型ID・根拠・確認日・備考）</summary>\
                <div class='form' style='margin-top:8px'>{}{}{}{}{}</div>\
              </details>\
            </div>",
            label("車種区分", select("vehicle_kind", kind, &VEHICLE_KINDS)),
            label(
                "車両の型名（例：ハイエース標準ボディ、2tボックス）",
                format!(
                    "<input name='name' type='text' value='{}' placeholder='例：ハイエース標準ボディ'>",
                    e(&u["name"])
                )
            ),
            measure_guide_svg(),
            label("荷室幅（有効幅 w）mm", field("w", txt(&u["w"]), "number")),
            label("荷室長（奥行 d）mm", field("d", txt(&u["d"]), "number")),
            label("荷室高（有効高 h）mm", field("h", txt(&u["h"]), "number")),
            label("後部開口幅（door）mm", field("door", txt(&u["door"]), "number")),
            label("後部開口高（high）mm", field("high", txt(&u["high"]), "number")),
            label("開口左端（left）mm", field("left", txt(&u["left"]), "number")),
            label("後部ドアの開き方", select("rear_door", rear_door, &REAR_DOORS)),
            label("床面の高さ mm（任意）", field("floor_h", floor_h, "number")),
            label(
                "最大積載量 kg",
                field("max", kg(n(&u["max"])).replace(',', ""), "number")
            ),
            label(
                "乗員・燃料を含めた残り積載量の注意（任意）",
                field("payload_note", txt(&u["payload_note"]), "text")
            ),
            label(
                "有効寸法と最大寸法の補足（任意）",
                field("dim_note", txt(&u["dim_note"]), "text")
            ),
            label(
                "天井や壁の張り出し（任意）",
                field("ceiling_note", txt(&u["ceiling_note"]), "text")
            ),
            label("代表車番（任意）", field("plate", txt(&u["plate"]), "text")),
            label("事務所保管台数（1〜100台）", field("fleet_count", txt(&u["fleet_count"]), "number")),
            b("addPlateRecord", "＋ 実車の詳細行を追加"),
            b("addPresetBlock:0", "＋ 左タイヤハウス"),
            b("addPresetBlock:1", "＋ 右タイヤハウス"),
            b("addPresetBlock:2", "＋ 2列目座席"),
            b("addBlock", "＋ 自由な障害物を追加"),
            label("車両内部ID（自動採番・英数字）", id_input),
            label("管理用型ID（任意）", field("type", txt(&u["type"]), "text")),
            label("実測・確認の根拠（任意）", field("evidence", txt(&u["evidence"]), "text")),
            label("確認日（任意）", field("verified", txt(&u["verified"]), "text")),
            label("その他注意事項（任意）", field("notes", txt(&u["notes"]), "text")),
        );
        modal(
            "元表管理｜車両（トラック・バン）の型と実車車番",
            body,
            b("close", "キャンセル") + &btn("commit", "元表の下書きに反映", "primary"),
        );
        self.diagram();
        Ok(())
    }
    pub fn apply_vehicle_preset(&mut self, idx: usize) -> R {
        self.require_editor()?;
        let cur_id = input("id");
        let cur_plates = input("plates");
        let cur_plate = input("plate");
        let mut p = preset_truck(idx);
        p["id"] = json!(if cur_id.is_empty() {
            self.next_truck_id()
        } else {
            cur_id
        });
        p["plate"] = json!(cur_plate);
        if !cur_plates.is_empty() {
            let list: Vec<&str> = cur_plates
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect();
            p["fleet_count"] = json!(list.len().clamp(1, 100));
            p["plates"] = json!(list);
        }
        let mode = if self.original.is_some() { "edit" } else { "add" };
        self.draft = p;
        self.render_truck_modal(mode)?;
        toast("代表的な型の参考値を入れました。実車で寸法を測って修正してください");
        Ok(())
    }
    pub fn add_preset_block(&self, kind_idx: usize) -> R {
        let list = el("#blocks");
        need(list.child_element_count() < 100, "障害物は100件までです")?;
        let w = int("w").unwrap_or(1520).clamp(300, 100000);
        let d = int("d").unwrap_or(3000).clamp(500, 100000);
        let (coords, meta) = match kind_idx {
            0 => (
                json!([0, (d * 55 / 100).min(d - 500).max(0), 180.min(w / 4), 700.min(d / 3)]),
                json!({"name": "左タイヤハウス", "kind": "タイヤハウス", "h": 320, "stackable": true, "foldable": false}),
            ),
            1 => {
                let bw = 180.min(w / 4);
                (
                    json!([w - bw, (d * 55 / 100).min(d - 500).max(0), bw, 700.min(d / 3)]),
                    json!({"name": "右タイヤハウス", "kind": "タイヤハウス", "h": 320, "stackable": true, "foldable": false}),
                )
            }
            _ => (
                json!([0, 0, w, 600.min(d / 3)]),
                json!({"name": "2列目座席", "kind": "座席", "h": null, "stackable": false, "foldable": true}),
            ),
        };
        list.insert_adjacent_html("beforeend", &block_with_meta(&coords, Some(&meta)))
            .map_err(js_error)?;
        self.diagram();
        Ok(())
    }
    pub fn edit(&mut self, mode: &str, i: usize) -> R {
        let tr = self.page == 3;
        if tr && mode != "edit" {
            need(
                arr(&self.inventory["trucks"]).len() < MAX_TRUCK_TYPES,
                "車両の型は最大 300 種類までです",
            )?;
        }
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
                u["id"] = json!(self.next_truck_id());
                u["type"] = json!("VEH");
                u["plate"] = json!("");
                u["plates"] = json!([]);
                u["plate_records"] = json!([]);
                u["fleet_count"] = json!(1);
            } else {
                u["q"] = json!(0)
            }
        }
        if tr {
            self.draft = u;
            return self.render_truck_modal(mode);
        }
        let mut s = "<div class='form'>".to_owned();
        for (k, title) in fields(false) {
            let val = if k == "g" {
                kg(n(&u[k])).replace(',', "")
            } else {
                txt(&u[k])
            };
            let content = if k == "id" && mode == "edit" {
                format!("<input name='id' readonly value='{}'>", esc(&val))
            } else {
                field(k, val, if number(k) { "number" } else { "text" })
            };
            s += &label(title, content)
        }
        s += "</div><div id='diagram'></div>";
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
        s += "</div>";
        self.draft = u;
        modal(
            "元表管理｜機材詳細・保有総数",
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
        if self.page == 3 || find(".vehicle-wizard").is_some() {
            let (blocks, metas) = read_blocks_and_meta().unwrap_or_default();
            let mut s = format!(
                "<div class='truck-plan'><svg class='diagram' viewBox='0 0 {w} {d}'><rect width='{w}' height='{d}' fill='#e3edfa'/>"
            );
            for key in ["L", "R"] {
                if input(&format!("use{key}")) == "有" {
                    s += &format!(
                        "<path d='M{} {}v{}' stroke='#14532d' stroke-width='70'/>",
                        if key == "L" { 0. } else { w },
                        dim(&format!("{key}0")),
                        dim(&format!("{key}1"))
                    )
                }
            }
            for (idx, a) in blocks.iter().enumerate() {
                let kind = metas
                    .get(idx)
                    .map(|m| t(&m["kind"]))
                    .unwrap_or("その他");
                let fill = match kind {
                    "タイヤハウス" => "#8a5a10",
                    "座席" => "#593483",
                    "棚" => "#086568",
                    "仕切り" => "#334155",
                    _ => "#555555",
                };
                s += &format!(
                    "<rect x='{}' y='{}' width='{}' height='{}' fill='{fill}' opacity='0.82'/>",
                    a[0], a[1], a[2], a[3]
                )
            }
            let high = dim("high");
            s += &format!(
                "</svg><svg class='diagram' viewBox='0 0 {w} {h}'><rect width='{w}' height='{h}' fill='#dde6f0'/><rect x='{}' y='{}' width='{}' height='{high}' fill='#2f66cb'/>",
                dim("left"),
                h - high,
                dim("door")
            );
            for (idx, a) in blocks.iter().enumerate() {
                let bh = metas
                    .get(idx)
                    .and_then(|m| m.get("h"))
                    .and_then(V::as_i64)
                    .map(|v| (v as f64).min(h))
                    .unwrap_or(h);
                s += &format!(
                    "<rect x='{}' y='{}' width='{}' height='{bh}' fill='#8a5a10' opacity='0.45'/>",
                    a[0],
                    h - bh,
                    a[2]
                );
            }
            let kind_lbl = input("vehicle_kind");
            let max_lbl = input("max");
            let plate_cnt = input("plates")
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .count();
            let summary = format!(
                "<p class='hint-box' style='margin-top:8px'><b>入力値まとめ：</b>車種区分 {}｜荷室 {} × {} × {} mm｜後部開口 {} × {} mm｜最大積載量 {} kg｜登録車番 {} 台｜障害物 {} 件</p>",
                esc(if kind_lbl.is_empty() { "未設定" } else { &kind_lbl }),
                w as i64,
                d as i64,
                h as i64,
                dim("door") as i64,
                high as i64,
                esc(&max_lbl),
                plate_cnt,
                blocks.len()
            );
            s += &format!("</svg></div>{summary}");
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
            if t(&u["id"]).trim().is_empty() {
                u["id"] = json!(format!("V{}", new_id().chars().take(6).collect::<String>()));
            }
            if t(&u["type"]).trim().is_empty() {
                u["type"] = json!("VEH");
            }
            let vk = input("vehicle_kind");
            if vk.is_empty() || vk == "未設定" {
                u.as_object_mut().unwrap().remove("vehicle_kind");
            } else {
                u["vehicle_kind"] = json!(vk);
            }
            let rd = input("rear_door");
            if rd.is_empty() {
                u.as_object_mut().unwrap().remove("rear_door");
            } else {
                u["rear_door"] = json!(rd);
            }
            let fh = input("floor_h").parse::<i64>().unwrap_or(0);
            if fh > 0 {
                u["floor_h"] = json!(fh);
            } else {
                u.as_object_mut().unwrap().remove("floor_h");
            }
            for note_key in ["ceiling_note", "dim_note", "payload_note"] {
                let nv = input(note_key);
                if nv.is_empty() {
                    u.as_object_mut().unwrap().remove(note_key);
                } else {
                    u[note_key] = json!(nv);
                }
            }
            let recs = read_plate_records()?;
            if !recs.is_empty() {
                let mut plist: Vec<String> = arr(&u["plates"]).iter().map(txt).collect();
                for r in &recs {
                    let rp = t(&r["plate"]).trim();
                    if !rp.is_empty() && !plist.iter().any(|x| plate_key(x) == plate_key(rp)) {
                        plist.push(rp.to_owned());
                    }
                }
                need(plist.len() <= MAX_PLATES_PER_TYPE, "登録車番は1種類あたり100件までです")?;
                u["plates"] = json!(plist);
                u["plate_records"] = json!(recs);
            } else {
                u.as_object_mut().unwrap().remove("plate_records");
            }
            if arr(&u["plates"]).len() > n(&u["fleet_count"]).max(0) as usize {
                u["fleet_count"] = json!(arr(&u["plates"]).len().min(MAX_PLATES_PER_TYPE));
            }
            let mut sides = arr(&u["side"])
                .iter()
                .filter(|v| !matches!(t(&v[0]), "L" | "R"))
                .cloned()
                .collect::<Vec<_>>();
            for (key, name) in [("L", "左側"), ("R", "右側")] {
                let step = if key == "L" { "step_l" } else { "step_r" };
                u.as_object_mut().unwrap().remove(step);
                if input(&format!("use{key}")) == "有" {
                    if !input(step).is_empty() {
                        let height = int(step)?;
                        need(
                            (0..=100000).contains(&height),
                            "段差は0以上の整数で入力してください",
                        )?;
                        u[step] = json!(height);
                    }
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
            let (blocks, metas) = read_blocks_and_meta()?;
            u["blocks"] = json!(blocks);
            if metas.is_empty() {
                u.as_object_mut().unwrap().remove("obstacle_meta");
            } else {
                u["obstacle_meta"] = json!(metas);
            }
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
            need(list.len() < MAX_TRUCK_TYPES, "マスターは最大300件までです")?;
            list.push(v)
        }
        self.change_inventory(s)
    }
}
pub fn read_blocks_and_meta() -> R<(Vec<V>, Vec<V>)> {
    let Some(container) = find("#blocks") else {
        return Ok((vec![], vec![]));
    };
    let nodes = container.query_selector_all(".block-row").unwrap();
    let mut rows = vec![];
    let mut metas = vec![];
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
                    .map_err(|_| "障害物の位置・幅・奥行を整数 mm で入力してください")?,
            )
        }
        rows.push(json!(vals));
        let bname = row
            .query_selector("[name=blockName]")
            .ok()
            .flatten()
            .map(|e| prop(&e, "value").trim().to_owned())
            .unwrap_or_default();
        let bkind = row
            .query_selector("[name=blockKind]")
            .ok()
            .flatten()
            .map(|e| prop(&e, "value").trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "その他".into());
        let bh_raw = row
            .query_selector("[name=blockH]")
            .ok()
            .flatten()
            .map(|e| prop(&e, "value").trim().to_owned())
            .unwrap_or_default();
        let bh = if bh_raw.is_empty() {
            V::Null
        } else {
            json!(bh_raw
                .parse::<i64>()
                .map_err(|_| "障害物の高さは整数 mm または空欄にしてください")?)
        };
        let bstack = row
            .query_selector("[name=blockStack]")
            .ok()
            .flatten()
            .is_some_and(|e| prop(&e, "value") == "可");
        let bfold = row
            .query_selector("[name=blockFold]")
            .ok()
            .flatten()
            .is_some_and(|e| prop(&e, "value") == "倒せる");
        metas.push(json!({
            "name": bname,
            "kind": bkind,
            "h": bh,
            "stackable": bstack,
            "foldable": bfold
        }));
    }
    Ok((rows, metas))
}
fn read_plate_records() -> R<Vec<V>> {
    let Some(container) = find("#plateRecords") else {
        return Ok(vec![]);
    };
    let nodes = container.query_selector_all(".plate-rec-row").unwrap();
    let mut out = vec![];
    for i in 0..nodes.length() {
        let row: Element = nodes.get(i).unwrap().unchecked_into();
        let get = |name: &str| {
            row.query_selector(&format!("[name={name}]"))
                .ok()
                .flatten()
                .map(|e| prop(&e, "value").trim().to_owned())
                .unwrap_or_default()
        };
        let plate = get("prPlate");
        let own = get("prOwn");
        let depot = get("prDepot");
        let note = get("prNote");
        if plate.is_empty() && depot.is_empty() && note.is_empty() {
            continue;
        }
        out.push(json!({
            "plate": plate,
            "ownership": if OWNERSHIPS.contains(&own.as_str()) { own } else { "自社".into() },
            "depot": depot,
            "note": note
        }));
    }
    Ok(out)
}
