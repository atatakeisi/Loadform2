use super::*;
use master::{blank, fields};
use std::collections::HashSet;
fn csv(rows: Vec<Vec<String>>) -> R<String> {
    let mut writer = csv::WriterBuilder::new()
        .terminator(csv::Terminator::CRLF)
        .from_writer(vec![]);
    for row in rows {
        writer
            .write_record(row.into_iter().map(|s| {
                if s.trim_start().starts_with(['=', '+', '-', '@']) || s.starts_with(['\t', '\r']) {
                    format!("'{s}")
                } else {
                    s
                }
            }))
            .map_err(|err| err.to_string())?
    }
    Ok(format!(
        "\u{feff}{}",
        String::from_utf8(writer.into_inner().map_err(|err| err.to_string())?)
            .unwrap()
            .trim_end_matches("\r\n")
    ))
}
fn keys(tr: bool) -> &'static [&'static str] {
    if tr {
        &[
            "id", "name", "w", "d", "h", "max", "left", "door", "high", "plate",
        ]
    } else {
        &["id", "name", "w", "d", "h", "g", "stock"]
    }
}
impl App {
    pub fn import(&mut self, s: &str) -> R {
        need(matches!(self.page, 2 | 3), "マスター画面を開いてください")?;
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(false)
            .flexible(true)
            .from_reader(s.trim_start_matches('\u{feff}').as_bytes());
        let mut rows = vec![];
        for row in reader.records() {
            let row = row.map_err(|e| e.to_string())?;
            need(
                rows.len() < 301 && row.len() <= 100,
                "CSV は300行・100列まで",
            )?;
            rows.push(row.iter().map(str::to_string).collect::<Vec<_>>())
        }
        need(rows.len() >= 2, "データ行がありません")?;
        self.source = rows;
        let head = &self.source[0];
        let mut body="<p>新規追加のみ。寸法は mm、重量は単位を指定。出力と同名の補足列は自動で読み込みます。車輪・取っ手・回転許可・障害物・ウイング開口は詳細で登録してください。</p><div class='form'>".to_string();
        body += &label("重量単位", select("massUnit", "g", &["g", "kg"]));
        for (i, &k) in keys(self.page == 3).iter().enumerate() {
            let index = head
                .iter()
                .position(|x| x == k)
                .map_or("-1".into(), |x| x.to_string());
            body += &label(
                k,
                options(
                    &format!("column{i}"),
                    &index,
                    std::iter::once(("-1".into(), "選択".into())).chain(
                        head.iter()
                            .enumerate()
                            .map(|(j, x)| (j.to_string(), x.to_string())),
                    ),
                ),
            )
        }
        modal(
            "CSV 新規追加・列対応",
            body + "</div><div id='preview'></div>",
            b("preview", "プレビュー") + &btn("accept", "正常行を追加", "primary"),
        );
        self.csv_preview();
        Ok(())
    }
    pub fn csv_preview(&mut self) {
        let tr = self.page == 3;
        let head = &self.source[0];
        let mut seen = arr(&self.inventory[self.list_key()])
            .iter()
            .map(|x| txt(&x["id"]))
            .collect::<HashSet<_>>();
        let columns = fields(tr)
            .into_iter()
            .map(|(k, _)| {
                let idx = if let Some(i) = keys(tr).iter().position(|x| *x == k) {
                    input(&format!("column{i}")).parse().ok()
                } else {
                    head.iter().position(|x| x == k)
                };
                (k, idx)
            })
            .collect::<Vec<_>>();
        let unit = input("massUnit");
        self.imports.clear();
        let mut rows = String::new();
        for (i, row) in self.source[1..].iter().enumerate() {
            let mut u = blank(tr);
            for &(k, idx) in &columns {
                if let Some(raw) = idx.and_then(|j| row.get(j)) {
                    u[k] = if k == "plates" {
                        parse(raw).unwrap_or(V::Null)
                    } else if u[k].is_number() {
                        let x = if matches!(k, "g" | "max") && unit == "kg" {
                            grams(raw.trim()).ok()
                        } else {
                            raw.trim().parse::<i64>().ok()
                        };
                        json!(x)
                    } else if matches!(k, "name" | "id" | "plate") {
                        json!(raw.trim())
                    } else {
                        json!(raw)
                    }
                }
            }
            let result = master_ok(&u, tr)
                .and_then(|_| need(seen.len() < 300, "登録上限300件"))
                .and_then(|_| need(seen.insert(txt(&u["id"])), "ID 重複・既存は更新しません"));
            if result.is_ok() {
                self.imports.push(u.clone())
            }
            rows+=&format!("<tr><td>{}</td><td>{}</td><td>{}</td><td>{} × {} × {}</td><td>{}</td><td>{}</td></tr>",i+2,e(&u["id"]),e(&u["name"]),u["w"],u["d"],u["h"],kg(n(&u[if tr{"max"}else{"g"}])).replace(',',""),esc(&result.err().unwrap_or("追加".into())))
        }
        html("#preview", &table("行|ID|名称|寸法|kg|結果", rows))
    }
    pub fn accept(&mut self) -> R {
        self.csv_preview();
        need(!self.imports.is_empty(), "追加可能行なし")?;
        let mut s = self.inventory.clone();
        s[self.list_key()]
            .as_array_mut()
            .unwrap()
            .extend(self.imports.clone());
        self.change_inventory(s)
    }
    pub fn export(&self, kind: &str) -> R {
        let s = &self.s;
        let tr = self.page == 3;
        let file = |prefix: &str, ext: &str| {
            format!(
                "{}_{}_{}_v{}.{}",
                prefix,
                t(&s["name"]).chars().take(22).collect::<String>(),
                active_plate(s).chars().take(22).collect::<String>(),
                s["version"],
                ext
            )
            .replace(|c: char| c.is_control() || "\\/:*?\"<>|".contains(c), "_")
        };
        let strings = |row: &str| row.split('|').map(str::to_owned).collect::<Vec<_>>();
        match kind {
            "export" => download(
                &file("loadform", "json"),
                &serde_json::to_string_pretty(s).unwrap(),
            ),
            "order" => {
                let mut rows = vec![strings(
                    "順番|ID|名称|X mm|Y mm|回転 °|kg|注意|工程|案件|車両|車番|版|未積載|検証|区分",
                )];
                let r = &self.current()["report"];
                let list = units(s);
                for mut row in self.order_rows() {
                    row.extend([
                        if self.phase == 0 {
                            "積込".into()
                        } else {
                            "荷降".into()
                        },
                        txt(&s["name"]),
                        txt(&s["vehicle"]),
                        active_plate(s).into(),
                        txt(&s["version"]),
                        arr(&r["missing"])
                            .iter()
                            .map(|i| t(&list[id(i)]["key"]))
                            .collect::<Vec<_>>()
                            .join(" "),
                        txt(&r["checks"]),
                        NOTICE.into(),
                    ]);
                    rows.push(row)
                }
                download(
                    &file(
                        if self.phase == 0 {
                            "steps_積込"
                        } else {
                            "steps_荷降"
                        },
                        "csv",
                    ),
                    &csv(rows)?,
                )
            }
            "template" => download(
                if tr {
                    "truck-template.csv"
                } else {
                    "template.csv"
                },
                &csv(vec![
                    keys(tr).iter().map(|s| s.to_string()).collect(),
                    strings(if tr {
                        "TRUCK01|架空車両|2350|6200|2350|3000000|25|2300|2250|例-01"
                    } else {
                        "EQ01|機材|400|500|600|10000|1"
                    }),
                ])?,
            ),
            _ => {
                let mut rows = vec![fields(tr)
                    .iter()
                    .map(|x| x.0.to_string())
                    .chain(["注記".into()])
                    .collect()];
                for x in arr(&self.inventory[self.list_key()]) {
                    rows.push(
                        fields(tr)
                            .iter()
                            .map(|a| txt(&x[a.0]))
                            .chain([NOTICE.into()])
                            .collect(),
                    )
                }
                download(
                    &file(if tr { "truck" } else { "master" }, "csv"),
                    &csv(rows)?,
                )
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escaped() {
        assert_eq!(
            csv(vec![vec!["=1".into(), "a,b".into()]]).unwrap(),
            "\u{feff}'=1,\"a,b\""
        )
    }
}
