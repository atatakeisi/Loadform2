mod cover;
mod dom;
mod exchange;
mod field;
mod graphics;
mod history;
mod interaction;
mod master;
mod model;
mod palette;
mod planning;
mod relay;
mod settings;
mod setup_order;
mod venue;
mod view;
mod workflow;
use dom::*;
use graphics::{Camera, Gpu};
use model::*;
use serde_json::{json, Value as V};
use std::cell::RefCell;
use view::{PHASE, TABS, VIEWS};
use wasm_bindgen::prelude::*;
use web_sys::{Element, Event};
thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
type Approval = Box<dyn FnOnce(&mut App) -> R>;
struct App {
    approval: Option<Approval>,
    s: V,
    page: usize,
    view: usize,
    phase: usize,
    step: Option<usize>,
    sel: Option<usize>,
    dirty: bool,
    modified: bool,
    saving: bool,
    saved_version: Option<(String, i64)>,
    catalog_busy: bool,
    revising_catalog: bool,
    catalog_revision: u32,
    catalog_meta: CatalogMeta,
    pending_transfer: Option<(V, CatalogMeta)>,
    sample_mode: bool,
    sample_hist: Vec<V>,
    demo_id: String,
    inventory: V,
    inventory_edited: bool,
    confirmed_catalog: Option<V>,
    catalog_ready: bool,
    venue_edit: Option<&'static str>,
    editor: bool,
    grouped: bool,
    palette_open: bool,
    palette_query: String,
    card_drag: Option<(i32, usize)>,
    labels: bool,
    undo: Vec<(V, Option<usize>)>,
    hist: Vec<V>,
    draft: V,
    original: Option<usize>,
    sort: String,
    source: Vec<Vec<String>>,
    imports: Vec<V>,
    worker: Option<planning::Search>,
    gpu: Option<Gpu>,
    camera: Camera,
    drag: Option<interaction::Drag>,
    flow: bool,
    paused: bool,
    playing: bool,
    finished: bool,
    path: f64,
    last_tick: f64,
    last_action: String,
    field: field::FieldState,
    other_fields: std::collections::HashMap<String, field::FieldState>,
    generation: u64,
    viewer_only: bool,
    record_checks: bool,
    draft_checks: std::collections::HashSet<String>,
    field_master: bool,
    master_dir: String,
    local_files: Vec<V>,
    local_failures: Vec<V>,
    relay: relay::RelayState,
    venue: venue::VenueState,
}
impl App {
    fn new(s: V) -> Self {
        Self {
            approval: None,
            demo_id: txt(&s["case_id"]),
            inventory: catalog(&s),
            inventory_edited: false,
            confirmed_catalog: None,
            catalog_ready: false,
            venue_edit: None,
            s,
            page: 8,
            view: 0,
            phase: 0,
            step: None,
            sel: None,
            dirty: false,
            modified: false,
            saving: false,
            saved_version: None,
            catalog_busy: false,
            revising_catalog: false,
            catalog_revision: 0,
            catalog_meta: CatalogMeta::default(),
            pending_transfer: None,
            sample_mode: false,
            sample_hist: vec![],
            editor: false,
            grouped: false,
            palette_open: false,
            palette_query: String::new(),
            card_drag: None,
            labels: true,
            undo: vec![],
            hist: vec![],
            draft: V::Null,
            original: None,
            sort: "id".into(),
            source: vec![],
            imports: vec![],
            worker: None,
            gpu: None,
            camera: Camera::new(false),
            drag: None,
            flow: false,
            paused: false,
            playing: false,
            finished: false,
            path: 0.,
            last_tick: 0.,
            last_action: String::new(),
            field: field::FieldState::default(),
            other_fields: Default::default(),
            generation: 0,
            viewer_only: false,
            record_checks: false,
            draft_checks: Default::default(),
            field_master: false,
            master_dir: String::new(),
            local_files: vec![],
            local_failures: vec![],
            relay: relay::RelayState::default(),
            venue: venue::VenueState::default(),
        }
    }
    fn require_editor(&self) -> R {
        need(!self.viewer_only, "子機モードでは変更できません")
    }
    fn detach_session(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.relay = relay::RelayState::default();
    }
    fn reset_fields(&mut self) {
        self.field.reset();
        for field in self.other_fields.values_mut() {
            field.reset();
        }
        self.other_fields.clear();
    }
    fn invalidate_plan(&mut self) {
        if self.viewer_only {
            self.detach_session();
        }
        self.reset_fields();
    }
    fn replace(&mut self, s: V, page: usize, dirty: bool) {
        if self.viewer_only || self.relay.case_id != t(&s["case_id"]) {
            self.detach_session();
            self.venue.sel = None;
        }
        self.venue.drag = None;
        self.venue.map_open = false;
        self.venue_edit = None;
        self.reset_fields();
        self.show_dispatch(s, page, dirty);
    }
    fn show_dispatch(&mut self, s: V, page: usize, dirty: bool) {
        if dispatch_id(&self.s) != dispatch_id(&s) {
            self.other_fields.insert(
                dispatch_id(&self.s).to_owned(),
                std::mem::take(&mut self.field),
            );
            self.field = self
                .other_fields
                .remove(dispatch_id(&s))
                .unwrap_or_default();
        }
        self.worker = None;
        self.undo.clear();
        self.reset_step();
        self.sel = None;
        if self.page != page && !self.viewer_only {
            win().scroll_to_with_x_and_y(0., 0.);
        }
        self.page = page;
        self.field.missing_alert.clear();
        self.camera = Camera::new(s["entry"] == "右側");
        self.s = s;
        self.dirty = dirty;
        self.modified = false;
        self.last_action.clear();
        self.restore_progress();
        close()
    }
    // WKWebView can dismiss a JavaScript confirm without presenting it.
    // Keep the pending operation separate from the buttons and consume it once.
    fn ask(&mut self, message: &str, label: &str, run: impl FnOnce(&mut App) -> R + 'static) -> R {
        if !is_master_app() {
            return if win().confirm_with_message(message).map_err(js_error)? {
                run(self)
            } else {
                Ok(())
            };
        }
        self.ask_in_app("操作の確認", message, label, run)
    }
    fn ask_in_app(
        &mut self,
        title: &str,
        message: &str,
        label: &str,
        run: impl FnOnce(&mut App) -> R + 'static,
    ) -> R {
        self.require_editor()?;
        need(!dialog().open(), "先に開いている画面を閉じてください")?;
        modal(
            title,
            format!("<p class='confirm-message'>{}</p>", esc(message)),
            b("close", "キャンセル") + &btn("approve", label, "primary"),
        );
        need(
            dialog().open(),
            "確認画面を開けませんでした。操作は実行していません",
        )?;
        self.approval = Some(Box::new(run));
        Ok(())
    }
    fn open(&mut self, v: V) -> R {
        self.open_snapshot(v, false)
    }
    fn open_snapshot(&mut self, v: V, history: bool) -> R {
        self.require_editor()?;
        let next = import_snapshot(v)?;
        let apply = move |app: &mut App| {
            app.saved_version = history.then(|| (txt(&next["case_id"]), n(&next["version"])));
            app.replace(next, 8, false);
            app.render();
            Ok(())
        };
        if self.dirty {
            self.ask("未保存の作業を置き換えますか？", "置き換えて開く", apply)
        } else {
            apply(self)
        }
    }
    fn catalog_locked(&self) -> bool {
        self.confirmed_catalog.is_some() && !self.revising_catalog
    }
    fn change_inventory(&mut self, data: V) -> R {
        self.require_editor()?;
        need(!self.catalog_locked(), "格納済みの元表は変更できません")?;
        need(
            self.catalog_ready && !self.catalog_busy,
            "元表の読み込み・保存中です",
        )?;
        self.inventory = load_catalog(data)?;
        self.inventory_edited = true;
        close();
        self.render();
        toast("元表を編集中です。「データを確定保存」で次のフェスに使えます");
        Ok(())
    }
    fn action(&mut self, key: &str, target: &Element) -> R {
        let (a, index) = key.split_once(':').unwrap_or((key, "0"));
        let i = index.parse::<usize>().unwrap_or_default();
        if self.worker.is_some() && a != "stop" {
            return Err("探索を中断してから操作してください".into());
        }
        if self.viewer_only {
            if matches!(
                a,
                "fieldVerifyVisual"
                    | "fieldVerifyPhoto"
                    | "fieldCamera"
                    | "fieldToggle"
                    | "fieldComplete"
            ) {
                need(!self.date_pending(), "日付を指揮者に確認してください")?;
                need(self.staff_checks(), "閲覧専用の指示書です")?;
                self.check_write_allowed()?;
            }
            if !self.relay.blocked.is_empty() && !matches!(a, "sessionOpen" | "close") {
                return Err("現場リンクを確認してください".into());
            }
            let allowed = match a {
                "page" => matches!(i, 8 | 9 | 0 | 6 | 7),
                "phase" => i < 2,
                "view" => i < VIEWS.len(),
                "pick" => i < units(&self.s).len(),
                "close"
                | "openDispatch"
                | "selectDispatch"
                | "axes"
                | "labels"
                | "listMode"
                | "next"
                | "prev"
                | "jump"
                | "all"
                | "flow"
                | "play"
                | "plus"
                | "minus"
                | "reset"
                | "print"
                | "order"
                | "fieldCamera"
                | "fieldDateConfirm"
                | "fieldVerifyVisual"
                | "fieldVerifyPhoto"
                | "fieldResetGate"
                | "fieldToggle"
                | "fieldFilter"
                | "fieldComplete"
                | "fieldExport"
                | "fieldHelp"
                | "sessionOpen"
                | "relayPollNow"
                | "dismissNotice"
                | "venueSelectItem"
                | "venueSelectZone"
                | "venueClearSel"
                | "venueFilterDispatch"
                | "venueToggleBg"
                | "venueZoomIn"
                | "venueZoomOut"
                | "venueZoomReset"
                | "venueJump3d" => true,
                _ => false,
            };
            need(allowed, "子機モードでは変更できません")?;
        }
        if matches!(self.page, 2 | 3) && !dialog().open() {
            need(!self.catalog_busy, "元表の処理が終わるまでお待ちください")?;
            if a != "catalogCancel" {
                if let Some(invalid) = find("[data-stock][aria-invalid=true]") {
                    let _ = invalid.unchecked_ref::<web_sys::HtmlElement>().focus();
                    return Err("保有総数は 0〜100000 の整数で入力してください".into());
                }
            }
        }
        if a == "close" && self.approval.take().is_some() {
            close();
            toast("キャンセルしました。変更はありません");
            return Ok(());
        }
        if a == "approve" {
            self.require_editor()?;
            need(
                dialog().open() && find("dialog .confirm-message").is_some(),
                "確認画面を開き直してください",
            )?;
            let run = self.approval.take().ok_or("確認済みです")?;
            close();
            return run(self);
        }
        if !self.viewer_only {
            if matches!(
                a,
                "edit" | "copy" | "add" | "commit" | "importcsv" | "catalogSave"
            ) {
                need(
                    matches!(self.page, 2 | 3) && !self.catalog_locked() && !self.catalog_busy,
                    "格納済みの元表は変更できません。新版を作成してください",
                )?;
            }
            if self.relay.busy && !matches!(a, "close") {
                return Err("中継の処理が完了するまでお待ちください".into());
            }
            if let Some(commit) = self.venue_edit {
                if a == "venueCancelEdit" {
                    self.venue_edit = None;
                    self.render();
                    return Ok(());
                }
                if matches!(a, "checkMap" | "backToGuide") {
                    el(&format!("[data-do='{commit}']")).scroll_into_view();
                    return Ok(());
                }
                if a != commit {
                    if a == "page" {
                        let (key, target) = (key.to_owned(), target.clone());
                        return self.ask(
                            "見取り図の未反映の入力を破棄して移動しますか？",
                            "破棄して移動",
                            move |app| {
                                app.venue_edit = None;
                                app.action(&key, &target)
                            },
                        );
                    }
                    return Err("先に見取り図の編集欄で変更を反映してください".into());
                }
            }
            if self.page == 10 && self.modified && matches!(a, "page" | "duplicate" | "truckSetup")
            {
                let (key, target) = (key.to_owned(), target.clone());
                return self.apply_selection_then(false, move |app| app.action(&key, &target));
            }
        }
        if self.modified
            && matches!(
                a,
                "page"
                    | "new"
                    | "duplicate"
                    | "returnTrip"
                    | "openDispatch"
                    | "selectDispatch"
                    | "addDispatch"
            )
        {
            if matches!(a, "duplicate" | "returnTrip") {
                self.apply(false)?
            } else {
                let (key, target) = (key.to_owned(), target.clone());
                return self.ask(
                    "編集中の条件を破棄しますか？",
                    "破棄して続ける",
                    move |app| {
                        app.modified = false;
                        app.action(&key, &target)
                    },
                );
            }
        }
        match a {
            "festival" => return self.catalog_action("festival"),
            "truckSetup" => {
                let mut s = self.s.clone();
                switch_dispatch(&mut s, i)?;
                self.show_dispatch(valid(s)?, 1, self.dirty);
            }
            "stageSelection" if self.page == 10 => return self.guide_selection(),
            "setupMode" if self.page == 9 => {
                self.venue.map_open = !self.venue.map_open;
                self.venue.sel = None;
                win().scroll_to_with_x_and_y(0., 0.);
            }
            "setupUp" => return self.move_setup(i, i.saturating_sub(1)),
            "setupDown" => return self.move_setup(i, i.saturating_add(1)),
            "checkMap" => return self.confirm_map(),
            "backToGuide" => {
                win().scroll_to_with_x_and_y(0., 0.);
                return Ok(());
            }
            "showHistory" if matches!(self.page, 5 | 8) => {
                if self.page == 8 {
                    self.action("page:5", target)?;
                }
                if let Some(section) = find("#macHistory, #hist") {
                    section.scroll_into_view();
                }
                return Ok(());
            }
            "page" => {
                if i == 10 && !self.viewer_only && self.initial_demo() {
                    if self.confirmed_catalog.is_some() && !self.inventory_dirty() {
                        return self.catalog_action("festival");
                    }
                    self.page = 2;
                    self.render();
                    toast("初めに機材・車両のデータを確定保存してください");
                    return Ok(());
                }
                self.modified = false;
                self.reset_step();
                self.page = i;
                self.venue.map_open = false;
                win().scroll_to_with_x_and_y(0., 0.);
                if i == 5 {
                    history::refresh(false)
                }
            }
            "close" => {
                close();
                return Ok(());
            }
            "save" => return self.save(),
            "open" => {
                let list = if self.sample_mode {
                    &self.sample_hist
                } else {
                    &self.hist
                };
                let saved = list.get(i).ok_or("履歴なし")?["s"].clone();
                return self.open_snapshot(saved, true);
            }
            "removeVersion" => return self.remove(i),
            "sample" => return self.open(parse(SAMPLE)?),
            "restore" | "importcsv" => {
                upload(if a == "restore" { "json" } else { "csv" });
                return Ok(());
            }
            "export" | "order" | "csv" | "template" => return self.export(a),
            "new" | "catalogSave" | "catalogImport" => return self.catalog_action(a),
            "catalogRenameDevice" => return self.catalog_rename_device(),
            "catalogSaveDeviceName" => return self.catalog_save_device_name(),
            "catalogTransferOut" => return self.catalog_transfer_out(),
            "catalogTransferIn" => return self.catalog_transfer_in(),
            "catalogPickFile" => return self.catalog_pick_file(),
            "catalogAcceptIncoming" => return self.catalog_accept_incoming(),
            "catalogMergeApply" => return self.catalog_merge_apply(),
            "duplicate" => {
                let mut s = self.s.clone();
                s["version"] = json!(1);
                s["case_id"] = json!(new_id());
                s["name"] = json!(format!("{} 複製", t(&s["name"])));
                self.replace(valid(s)?, 8, true);
                toast("案件を複製しました。表紙で案件名を確認してください")
            }
            "returnTrip" => {
                let next = make_return_trip(&self.s)?;
                self.replace(next, 0, true);
                toast("撤収便（帰り）を作成しました。同型トラックならそのまま使用できます（車両変更時は再計算してください）");
            }
            "setSpacing" => {
                let mm = self.preview().ok_or("試算する割合を確認してください")?;
                set_value("[name=spacing]", &mm.to_string());
                self.mark();
                return Ok(());
            }
            "addRule" => {
                let rules = el(&format!("#rules{i}"));
                need(rules.child_element_count() < 100, "100組まで")?;
                rules
                    .insert_adjacent_html("beforeend", &self.rule(&V::Null))
                    .map_err(js_error)?;
                self.mark();
                return Ok(());
            }
            "removeRule" => {
                target.closest(".order-rule").unwrap().unwrap().remove();
                self.mark();
                return Ok(());
            }
            "applyOnly" => self.apply(true)?,
            "apply" => {
                self.apply(false)?;
                win().scroll_to_with_x_and_y(0., 0.);
                return self.calculate(vec![]);
            }
            "run" => return self.calculate(vec![]),
            "stop" => {
                self.finish_search(true);
                return Ok(());
            }
            "useTruck" => {
                let mut s = self.s.clone();
                s["vehicle"] = json!(input("switchTruck"));
                let active = id(&s["active_dispatch"]);
                s["dispatches"][active]["plate"] = json!(input("dispatchPlate"));
                s["entry"] = json!(input("switchEntry"));
                if s == self.s {
                    close();
                    return Ok(());
                }
                s["choices"] = json!([]);
                s["selected"] = json!(0);
                let next = valid(s)?;
                self.remember();
                self.s = next;
                self.camera = Camera::new(self.s["entry"] == "右側");
                return self.calculate(vec![]);
            }
            "undo" => {
                if let Some((mut s, sel)) = self.undo.pop() {
                    self.invalidate_plan();
                    s["version"] = self.s["version"].clone();
                    self.s = s;
                    self.sel = sel;
                    self.dirty = true;
                    self.reset_step();
                    self.camera = Camera::new(self.s["entry"] == "右側");
                    self.last_action = "直前の操作を取り消して元の配置に戻しました".into();
                }
            }
            "choose" => {
                self.invalidate_plan();
                self.s["selected"] = json!(i);
                sync_active_dispatch(&mut self.s);
                self.undo.clear();
                self.reset_step();
                self.sel = None;
                self.dirty = true;
                self.last_action = format!("配置候補 {} を表示しました", i + 1);
                close()
            }
            "openDispatch" | "selectDispatch" => {
                let mut s = self.s.clone();
                switch_dispatch(&mut s, i)?;
                let next = valid(s)?;
                let target_page = if a == "openDispatch" { 0 } else { self.page };
                self.show_dispatch(next, target_page, self.dirty);
                if a == "openDispatch" {
                    win().scroll_to_with_x_and_y(0., 0.);
                    let _ = el("output").set_attribute("hidden", "");
                }
            }
            "dispatchUp" => {
                let mut s = self.s.clone();
                if i > 0 {
                    move_dispatch(&mut s, i, i - 1)?;
                    let next = valid(s)?;
                    let keep_page = self.page;
                    if keep_page == 10 {
                        return self.update_fleet(next);
                    }
                    self.show_dispatch(next, keep_page, true);
                    toast("号車順を変更しました（車番・積荷はそのまま維持されます）");
                }
            }
            "dispatchDown" => {
                let mut s = self.s.clone();
                if i + 1 < arr(&s["dispatches"]).len() {
                    move_dispatch(&mut s, i, i + 1)?;
                    let next = valid(s)?;
                    let keep_page = self.page;
                    if keep_page == 10 {
                        return self.update_fleet(next);
                    }
                    self.show_dispatch(next, keep_page, true);
                    toast("号車順を変更しました（車番・積荷はそのまま維持されます）");
                }
            }
            "openPendingModal" => return self.open_pending_dispatch_modal(),
            "commitPendingDispatch" => return self.commit_pending_dispatch(),
            "openRentalModal" => return self.open_rental_modal(None),
            "rentalPreset" => return self.open_rental_modal(Some(i)),
            "commitRentalDispatch" => return self.commit_rental_dispatch(),
            "promoteRental" => return self.promote_rental_to_catalog(i),
            "applyPreset" => return self.apply_vehicle_preset(i),
            "addPresetBlock" => return self.add_preset_block(i),
            "addPlateRecord" => {
                let list = el("#plateRecords");
                need(list.child_element_count() < 100, "実車詳細は100件までです")?;
                list.insert_adjacent_html("beforeend", &master::plate_record_row(&json!({})))
                    .map_err(js_error)?;
                return Ok(());
            }
            "removePlateRecord" => {
                if let Ok(Some(row)) = target.closest(".plate-rec-row") {
                    row.remove();
                }
                return Ok(());
            }
            "addDispatch" => {
                let mut s = self.s.clone();
                add_dispatch(&mut s)?;
                let next = valid(s)?;
                self.replace(next, 1, true);
                toast("新しい号車を追加しました");
            }
            "removeDispatch" => {
                self.require_editor()?;
                need(
                    self.page == 1 && selected_dispatches(&self.s).len() > 1,
                    "最後の1台は削除できません。先に別の車両を追加してください",
                )?;
                let cur = id(&self.s["active_dispatch"]);
                let mut message = removal_message(&self.s, cur);
                if self.modified {
                    message.push_str("\n編集中の未反映の条件も破棄されます。");
                }
                let target = dispatch_id(&self.s).to_owned();
                let label = txt(&self.s["dispatches"][cur]["label"]);
                return self.ask_in_app(
                    "削除する号車の確認",
                    &message,
                    "この号車を削除",
                    move |app| {
                        need(
                            dispatch_id(&app.s) == target,
                            "対象が変わりました。もう一度号車を確認してください",
                        )?;
                        let mut s = app.s.clone();
                        remove_dispatch(&mut s, cur)?;
                        let remaining = arr(&s["dispatches"]).len();
                        app.replace(valid(s)?, 1, true);
                        app.render();
                        toast(&format!("{label}を削除しました。残り{remaining}台です。"));
                        Ok(())
                    },
                );
            }
            "moveOverflow" => {
                let mut s = self.s.clone();
                let moved = move_overflow_to_next_dispatch(&mut s)?;
                let next = valid(s)?;
                self.replace(next, 1, true);
                toast(&format!(
                    "未積載 {moved} 点を次の号車へ移しました。「反映して再計算」を押してください"
                ));
            }
            "compare" => {
                self.compare();
                return Ok(());
            }
            "axes" => {
                modal("XYZ 図解", settings::AXES.into(), b("close", "閉じる"));
                return Ok(());
            }
            "palette" => self.palette_open = !self.palette_open,
            "place" => return self.change_load(palette::Change::Place(i, None)),
            "unload" => return self.change_load(palette::Change::Unload(i)),
            "compact" => return self.compact(),
            "repack" => return self.repack(&self.current().clone()),
            "move" => return self.move_dialog(i),
            "unit" => {
                let a = units(&self.s);
                let mut body = String::new();
                for (j, u) in a.iter().enumerate() {
                    if id(&u["n"]) == i {
                        body += &b(&format!("move:{j}"), &e(&u["key"]))
                    }
                }
                modal("機材の個体", body, String::new());
                return Ok(());
            }
            "turn" => return self.turn(i),
            "adjust" | "draft" | "pin" | "rotatePack" => return self.adjust(a, i),
            "unpin" => {
                let mut c = self.current().clone();
                c["pins"] = json!(arr(&c["pins"])
                    .iter()
                    .filter(|x| id(x) != i)
                    .collect::<Vec<_>>());
                let key = txt(&units(&self.s)[i]["key"]);
                self.last_action = format!("{key} の先積み指定を解除しました");
                return self.commit_edit(self.sel, c, true);
            }
            "pick" => {
                if !self.viewer_only && self.sel == Some(i) && !dialog().open() {
                    return self.move_dialog(i);
                }
                self.reset_step();
                self.sel = Some(i);
                close()
            }
            "labels" => self.labels = !self.labels,
            "view" => {
                self.view = i;
                self.reset_step()
            }
            "phase" => {
                self.phase = i;
                self.field.missing_alert.clear();
                self.reset_step();
                self.sel = None
            }
            "listMode" => {
                self.grouped = !self.grouped;
                self.reset_step()
            }
            "next" | "prev" | "jump" => {
                if self.seq().is_empty() {
                    return Ok(());
                }
                let pos = match a {
                    "next" => self.step.map_or(0, |x| x + 1),
                    "prev" => self.step.unwrap_or(1).saturating_sub(1),
                    _ => i,
                };
                self.reset_step();
                self.sel = None;
                self.step = Some(pos.min(self.seq().len() - 1))
            }
            "all" => {
                self.reset_step();
                self.sel = None
            }
            "flow" | "play" => return self.play(a == "flow"),
            "plus" | "minus" | "reset" => {
                if a == "reset" {
                    self.camera = Camera::new(self.s["entry"] == "右側")
                } else {
                    self.camera.zoom =
                        (self.camera.zoom * if a == "plus" { 1.2 } else { 1. / 1.2 }).clamp(0.3, 6.)
                }
                self.draw();
                return Ok(());
            }
            "catalogRevise"
                if matches!(self.page, 2 | 3) && self.catalog_locked() && !self.catalog_busy =>
            {
                self.revising_catalog = true;
                self.inventory = self.confirmed_catalog.clone().unwrap();
            }
            "catalogCancel" if self.revising_catalog && !self.catalog_busy => {
                let cancel = |app: &mut App| {
                    app.revising_catalog = false;
                    app.inventory = app.confirmed_catalog.clone().unwrap();
                    app.inventory_edited = false;
                    app.render();
                    toast("格納済みの元表に戻りました");
                    Ok(())
                };
                return if self.inventory_dirty() {
                    self.ask(
                        "未確定の変更を取り消して格納済みの版に戻りますか？",
                        "変更を取り消す",
                        cancel,
                    )
                } else {
                    cancel(self)
                };
            }
            "edit" | "copy" | "add" => return self.edit(a, i),
            "commit" => return self.commit(),
            "addBlock" => {
                let list = el("#blocks");
                need(list.child_element_count() < 100, "障害物は100件まで")?;
                list.insert_adjacent_html("beforeend", &master::block(&json!([0, 0, null, null])))
                    .map_err(js_error)?;
                return Ok(());
            }
            "removeBlock" => {
                target.closest(".block-row").unwrap().unwrap().remove();
                self.diagram();
                return Ok(());
            }
            "grip" | "wheel" | "mirror" | "dropH" | "dropC" => return self.point(a, i, 0.5, 0.5),
            "accept" => return self.accept(),
            "preview" => {
                self.csv_preview();
                return Ok(());
            }
            "print" => {
                self.reset_step();
                self.sel = None;
                self.render();
                win().print().map_err(js_error)?;
                return Ok(());
            }
            "fieldCamera" => {
                if let Some(el) = find("#platePhoto") {
                    let input: web_sys::HtmlInputElement = el.unchecked_into();
                    input.set_value("");
                    input.click();
                }
                return Ok(());
            }
            "fieldDateConfirm" => self.field.date_ok = self.work_date(),
            "fieldVerifyPhoto" => return self.field_verify(true),
            "fieldVerifyVisual" => return self.field_verify(false),
            "fieldResetGate" => return self.field_reset_gate(),
            "fieldToggle" => return self.field_toggle(i),
            "fieldFilter" => self.field.only_unchecked = !self.field.only_unchecked,
            "fieldComplete" => return self.field_complete(),
            "fieldExport" => return self.field_export(),
            "masterOpenDir" => {
                history::master_open_dir();
                return Ok(());
            }
            "masterLoad" => {
                if let Some(row) = self.local_files.get(i) {
                    history::master_load_case(txt(&row["filename"]));
                }
                return Ok(());
            }
            "sessionOpen" => return self.open_session(),
            "retryLocal" => return self.retry_local(i),
            "relayStop" => self.detach_session(),
            "relayReview" => return self.relay_review_modal(),
            "relayConfirm" => return self.relay_confirm(),
            "relayLoadKey" => return self.relay_load_key(),
            "staffQr" => return self.staff_qr(),
            "staffChecks" => return self.toggle_staff_checks(),
            "relayIssuedModal" => return self.relay_issued_modal(),
            "relayPublish" => return self.relay_publish(),
            "relayUpdate" => return self.relay_update(),
            "relayCopy" | "relayCopyUrl" | "relayCopyCode" => return self.relay_copy(a),
            "relayPollNow" => {
                self.poll_session(true);
                return Ok(());
            }
            "dismissNotice" => {
                self.relay.update_notice.clear();
                close();
            }
            "venueSelectItem" => return self.venue_select_item(i),
            "venueSelectZone" => return self.venue_select_zone(i),
            "venueClearSel" => self.venue.sel = None,
            "venueFilterDispatch" => self.venue.filter_active_only = !self.venue.filter_active_only,
            "venueToggleBg" => self.venue.show_bg = !self.venue.show_bg,
            "venueZoomIn" => self.venue.zoom = (self.venue.zoom + 0.25).clamp(0.8, 2.5),
            "venueZoomOut" => self.venue.zoom = (self.venue.zoom - 0.25).clamp(0.8, 2.5),
            "venueZoomReset" => self.venue.zoom = 1.0,
            "venueJump3d" => return self.venue_jump_3d(i),
            "venueAutoPlan" => return self.venue_auto_plan(i),
            "venueAddZone" => return self.venue_add_zone(i),
            "venuePopulate" => return self.venue_populate(),
            "venueAddItem" => return self.venue_add_item_at(i, None),
            "venueItemInc" => return self.venue_item_delta(1),
            "venueItemDec" => return self.venue_item_delta(-1),
            "venueSaveItem" => return self.venue_save_item(),
            "venueDeleteItem" => return self.venue_delete_item(),
            "venueSaveZone" => return self.venue_save_zone(),
            "venueApplyZoneToItems" => return self.venue_apply_zone_to_items(),
            "venueDeleteZone" => return self.venue_delete_zone(),
            "venueSaveDims" => return self.venue_save_dims(),
            "venueUploadBg" => return self.venue_upload_bg_trigger(),
            "venueClearBg" => return self.venue_clear_bg(),
            "fieldHelp" => {
                modal(
                    "現場スタッフ用・かんたん操作ガイド",
                    "<div class='quick-guide'>\
                      <div class='qg-step qg-fresh'><b>★ 最初に知っておくこと（鮮度確認・改訂時のやり直し）</b><p>この画面は通信量を抑えるため<strong>手動更新</strong>です。表紙と現場チェックの上部に<strong>最後の確認時刻</strong>を表示します。最後の確認から<strong>3分過ぎる</strong>と橙の「未確認」帯が出て、閲覧は続けられますがチェック記録と完了送信は止まります。通信できる場所で<strong>「最新を確認する」</strong>を押してください。新しい版（第2版など）がある場合は<strong>変更点（例：車番の変更）</strong>が前面に表示され、記録ありの案件では<strong>担当者名と車番照合からやり直し</strong>ます。</p></div>\
                      <div class='qg-step qg-1'><b>1. 表紙で日付・会場・車番を確認</b><p>まず開催日・会場・運搬用車両・車番（地域名＋下4桁）に間違いがないか確認します。</p></div>\
                      <div class='qg-step qg-2'><b>2.「積載計画」で順番を確認</b><p>担当号車を選び、積み込みと荷降ろし（撤収・積み込みの逆順）を切り替えます。「作業手順書」で重量や注意も確認できます。会場での希望順は別の指示です。</p></div>\
                      <div class='qg-step qg-3'><b>3. 通常は見るだけです</b><p>「現場チェック」がある場合だけ、担当者名と車番を照合後、各行を押して記録できます。もう一度押すと取り消せます。完了送信は任意です。</p></div>\
                      <p class='hint-box'>※ この画面は閲覧・チェック専用（変更不可）です。配置や車両の変更が必要な場合は作業指揮者へ電話・無線等で連絡してください。</p>\
                    </div>"
                        .into(),
                    btn("close", "OK・閉じる", "primary"),
                );
                return Ok(());
            }
            _ => return Ok(()),
        }
        self.render();
        Ok(())
    }
    fn mark(&mut self) {
        self.modified = true;
        let _ = el("#body").set_attribute("data-modified", "1");
        text(".title .pill", "条件編集中");
        self.preview();
    }
    fn input_event(&mut self, target: Element, change: bool) -> R {
        let name = prop(&target, "name");
        if self.viewer_only && name == "jumpDispatch" && change {
            if let Ok(idx) = input("jumpDispatch").parse::<usize>() {
                return self.action(&format!("selectDispatch:{idx}"), &target);
            }
            return Ok(());
        }
        if self.viewer_only
            && (self.page != 7
                || !self.relay.blocked.is_empty()
                || self.field.plate_verified
                || (target.id() != "platePhoto" && name != "fieldStaff"))
        {
            return Ok(());
        }
        if let Some(index) = target.get_attribute("data-stock") {
            return self.stock_input(
                &target,
                index.parse().map_err(|_| "機材を確認してください")?,
            );
        }
        if self.page == 10 && !self.viewer_only && !dialog().open() && !name.is_empty() {
            if name.starts_with("car") && !change {
                return Ok(());
            }
            return self.selection_input(&target, &name);
        }
        if self.page == 9 && !self.viewer_only && !dialog().open() {
            let commit = if name.starts_with("vItem") {
                Some("venueSaveItem")
            } else if name.starts_with("vZone") {
                Some("venueSaveZone")
            } else if matches!(name.as_str(), "venueWidthM" | "venueDepthM") {
                Some("venueSaveDims")
            } else {
                None
            };
            if let Some(action) = commit {
                self.venue_edit = Some(action);
                let selector = if action == "venueSaveDims" {
                    ".venue-inspector input, .venue-inspector select"
                } else {
                    "[name=venueWidthM], [name=venueDepthM]"
                };
                let fields = doc().query_selector_all(selector).unwrap();
                for i in 0..fields.length() {
                    let f: Element = fields.get(i).unwrap().unchecked_into();
                    let _ = f.set_attribute("disabled", "");
                }
                let label = match action {
                    "venueSaveDims" => "サイズ反映",
                    "venueSaveZone" => "ゾーンを更新",
                    _ => "変更を反映",
                };
                text(
                    "#venueEditStatus",
                    &format!("編集中です。「{label}」を押してから次へ進んでください。"),
                );
                text("[data-do=checkMap]", "編集欄に戻る ↓");
                let _ = el(&format!("[data-do='{action}']")).set_attribute("data-pending", "true");
                return Ok(());
            }
        }
        if target.id() == "catalogFileInput" {
            if change {
                return self.catalog_read_transfer_file(target);
            }
            return Ok(());
        }
        if target.id() == "publishKeyFile" {
            if change {
                return self.read_key_file(target);
            }
            return Ok(());
        }
        if name == "publishKey" {
            relay::key_status();
            return Ok(());
        }
        if target.id() == "upload" {
            if change {
                read_file()
            }
            return Ok(());
        }
        if target.id() == "platePhoto" {
            if change {
                return self.field_photo();
            }
            return Ok(());
        }
        if target.id() == "venueBgInput" {
            if change {
                return self.venue_load_bg(target);
            }
            return Ok(());
        }
        if name == "venueBgOpacity" {
            if let Ok(v) = prop(&target, "value").parse::<i64>() {
                return self.venue_set_opacity(v);
            }
            return Ok(());
        }
        if name == "venuePaletteQuery" {
            self.venue.query = prop(&target, "value");
            html("#venuePaletteCards", &self.venue_palette_cards());
            return Ok(());
        }
        if name == "fieldStaff" {
            self.field.staff = prop(&target, "value").trim().into();
            return Ok(());
        }
        if name == "paletteQuery" {
            self.palette_query = prop(&target, "value");
            html("#paletteCards", &self.cards());
            return Ok(());
        }
        if name == "plateChoice" {
            let chosen = input("plateChoice");
            set_value("[name=dispatchPlate]", &chosen);
            if !chosen.is_empty() {
                if let Some(cb) = find("[name=dispatchPlatePending]")
                    .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
                {
                    cb.set_checked(false);
                }
            }
        } else if name == "dispatchPlate" {
            set_value("[name=plateChoice]", "");
            if !input("dispatchPlate").is_empty() {
                if let Some(cb) = find("[name=dispatchPlatePending]")
                    .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
                {
                    cb.set_checked(false);
                }
            }
        } else if name == "dispatchPlatePending" {
            if find("[name=dispatchPlatePending]")
                .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
                .is_some_and(|el| el.checked())
            {
                set_value("[name=dispatchPlate]", "");
                set_value("[name=plateChoice]", "");
            }
        } else if name == "vehicle" && self.page == 1 {
            html(
                "#plateFields",
                &self.plate_fields(truck_by_id(&self.s, &input("vehicle"))),
            );
        }
        if name == "jumpDispatch" && change {
            if let Ok(idx) = input("jumpDispatch").parse::<usize>() {
                let mut s = self.s.clone();
                switch_dispatch(&mut s, idx)?;
                let next = valid(s)?;
                let keep_page = self.page;
                self.show_dispatch(next, keep_page, self.dirty);
                self.render();
            }
            return Ok(());
        }
        if name == "quickTruck" {
            if change {
                self.switch_dialog()
            }
            return Ok(());
        }
        if dialog().open() {
            if name == "switchTruck" && change {
                self.switch_info(&input("switchEntry"))
            }
            if find("#preview").is_some() && change {
                self.csv_preview()
            }
            if find("#diagram").is_some() {
                self.diagram()
            }
            if let Some(el) = find("#draft") {
                let _ = el.set_attribute("hidden", "");
                text("#editWarning", "")
            }
            text("dialog .error", "");
            return Ok(());
        }
        if self.page == 1 {
            if name == "ratio" {
                self.preview();
            } else {
                self.mark()
            }
        }
        if matches!(self.page, 2 | 3) {
            need(
                find("[data-stock][aria-invalid=true]").is_none(),
                "先に保有総数を修正してください",
            )?;
            let s_val = input("sort");
            if !s_val.is_empty() {
                self.sort = s_val;
            }
            html("#sheet", &self.sheet(&val("#filter")))
        }
        Ok(())
    }
}
fn event(f: impl FnOnce(&mut App) -> R) {
    APP.with(|state| {
        let Ok(mut app) = state.try_borrow_mut() else {
            return;
        };
        if let Some(a) = app.as_mut() {
            if let Err(msg) = f(a) {
                if dialog().open() {
                    text("dialog .error", &msg)
                } else {
                    toast(&msg)
                }
            }
        }
    })
}
fn element(ev: &Event) -> Option<Element> {
    ev.target()?.dyn_into().ok()
}
fn staff_example(mut s: V) -> R<V> {
    let mut van = master::preset_truck(0);
    van["id"] = json!("SAMPLE-VAN");
    van["name"] = json!("機材サポートバン（架空）");
    van["rear_door"] = json!("観音開き");
    van["blocks"]
        .as_array_mut()
        .unwrap()
        .push(json!([0, 0, 1520, 600]));
    van["obstacle_meta"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"2列目座席","kind":"座席","h":1050,"stackable":false,"foldable":true}));
    let active = id(&s["active_dispatch"]);
    add_rental_dispatch(
        &mut s,
        van,
        "架空 400 わ 30-03",
        "小物運搬",
        "見本担当",
        "ステージ袖",
    )?;
    for u in s["units"].as_array_mut().unwrap() {
        if u["id"] == "CB" {
            u["q"] = json!(1);
        }
    }
    s["choices"] = json!([{"state":"manual","plan":{"boxes":[{"i":0,"x":460,"y":1100,"z":0,"r":0}],"order":[[0],[0]]}}]);
    switch_dispatch(&mut s, active)?;
    valid(s)
}
#[wasm_bindgen]
pub fn start() -> Result<(), JsValue> {
    std::panic::set_hook(Box::new(|e| {
        web_sys::console::error_1(&e.to_string().into())
    }));
    let s = valid(parse(SAMPLE)?)?;
    APP.with(|state| *state.borrow_mut() = Some(App::new(s)));
    on(&win(), "offline", |_| {
        event(|a| {
            a.mark_offline();
            Ok(())
        })
    });
    on(&dialog(), "cancel", |ev| {
        if find("dialog .edition-banner").is_some() {
            ev.prevent_default();
            return;
        }
        event(|a| {
            if a.approval.take().is_some() {
                toast("キャンセルしました。変更はありません");
            }
            Ok(())
        })
    });
    on(&doc(), "click", |ev| {
        let Some(target) = element(&ev) else { return };
        if target
            .closest("input,button,label,select,textarea,a,[data-do]")
            .ok()
            .flatten()
            .is_none()
        {
            if let Ok(Some(row)) = target.closest(".pick-car,.pick-list tr[data-unit]") {
                if let Ok(Some(input)) = row.query_selector(".pick-toggle input:enabled") {
                    input.unchecked_into::<web_sys::HtmlInputElement>().click();
                }
                return;
            }
        }
        if let Ok(Some(b)) = target.closest("[data-do]") {
            let key = b.get_attribute("data-do").unwrap();
            event(|a| a.action(&key, &b))
        } else if let Some(face) = target.get_attribute("data-face") {
            let rect = target.get_bounding_client_rect();
            let ev: web_sys::MouseEvent = ev.unchecked_into();
            event(|a| {
                a.require_editor()?;
                a.point(
                    "face",
                    face.parse().unwrap(),
                    (ev.client_x() as f64 - rect.left()) / rect.width(),
                    (ev.client_y() as f64 - rect.top()) / rect.height(),
                )
            })
        }
    });
    for name in ["input", "change"] {
        on(&doc(), name, move |ev| {
            if let Some(target) = element(&ev) {
                event(|a| a.input_event(target, name == "change"))
            }
        })
    }
    on(&win(), "beforeunload", |ev| {
        event(|a| {
            if a.inventory_dirty()
                || a.venue_edit.is_some()
                || a.dirty
                || a.modified
                || a.saving
                || a.catalog_busy
                || !a.local_failures.is_empty()
            {
                ev.prevent_default();
                ev.unchecked_ref::<web_sys::BeforeUnloadEvent>()
                    .set_return_value(" ")
            }
            Ok(())
        })
    });
    on(&win(), "resize", |_| {
        event(|a| {
            a.draw();
            Ok(())
        })
    });
    on(&doc(), "keydown", |ev| {
        if element(&ev).is_some_and(|e| e.matches("input,textarea,select").unwrap_or(false)) {
            return;
        }
        let key: web_sys::KeyboardEvent = ev.unchecked_into();
        if !key.repeat() && !key.ctrl_key() && !key.alt_key() && !key.meta_key() {
            event(|a| a.key(&key.code()))
        }
    });
    for name in ["pointerdown", "pointermove", "pointerup", "pointercancel"] {
        on(&doc(), name, |ev| event(|a| a.pointer(ev.unchecked_into())))
    }
    on(&el("main"), "wheel", |ev| {
        if element(&ev).is_some_and(|e| e.tag_name() == "CANVAS") {
            ev.prevent_default();
            let wheel: web_sys::WheelEvent = ev.unchecked_into();
            event(|a| {
                a.camera.zoom = (a.camera.zoom * (-wheel.delta_y() * 0.001).exp()).clamp(0.3, 6.);
                a.draw();
                Ok(())
            })
        }
    });
    let tick = Closure::<dyn FnMut()>::new(|| {
        event(|a| {
            a.tick();
            a.relay_tick();
            Ok(())
        })
    });
    win().set_interval_with_callback_and_timeout_and_arguments_0(
        tick.as_ref().unchecked_ref(),
        33,
    )?;
    tick.forget();
    event(|a| {
        let q = win().location().search().unwrap_or_default();
        let params = web_sys::UrlSearchParams::new_with_str(&q).map_err(js_error)?;
        a.viewer_only = params.get_all("mode").iter().any(|v| v == "viewer")
            || params.get_all("view").iter().any(|v| v == "1")
            || params.has("session");
        a.sample_mode = !a.viewer_only && params.has("sample");
        if params.has("session") {
            a.record_checks = params.get("checks").as_deref() == Some("1");
            let token = params.get("session").unwrap_or_default();
            a.relay.blocked = "現場リンクを確認できません。新しいリンクを取得してください。".into();
            if params.get_all("session").length() == 1
                && !params.has("relay")
                && relay::valid_token(&token)
                && !relay::base_url().is_empty()
            {
                a.relay.token = token;
                a.relay.blocked =
                    "作業指揮者から別途受け取った確認コードを入力してください。".into();
            }
            a.render();
            return Ok(());
        }
        if a.viewer_only {
            a.s = staff_example(a.s.clone())?;
        }
        if a.sample_mode {
            // Only the isolated office demo gets these catalog examples.
            let trucks = a.inventory["trucks"].as_array_mut().unwrap();
            for truck in trucks.iter_mut() {
                truck["vehicle_kind"] = json!(match t(&truck["id"]) {
                    "V01" | "V02" => "ボックス車",
                    "V03" => "ウイング車",
                    _ => continue,
                });
            }
            let mut van = master::preset_truck(0);
            van["id"] = json!("V04");
            van["name"] = json!("機材サポートバン（架空）");
            van["plate"] = json!("架空 400 わ 30-03");
            trucks.push(van);
            a.catalog_ready = true;
        } else if !a.viewer_only {
            history::refresh(true);
            history::load_inventory();
        }
        if matches!(q.as_str(), "?wing=left" | "?wing=right") {
            a.s["vehicle"] = json!("V03");
            a.s["dispatches"][0]["plate"] = json!("");
            a.s["entry"] = json!(if q.ends_with("left") {
                "左側"
            } else {
                "右側"
            });
            a.s["choices"] = json!([]);
            a.camera = Camera::new(q.ends_with("right"));
            return a.calculate(vec![]);
        }
        a.render();
        Ok(())
    });
    Ok(())
}
