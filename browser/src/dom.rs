use super::*;
use web_sys::{Document, HtmlDialogElement, Window};
pub fn win() -> Window {
    web_sys::window().unwrap()
}
pub fn doc() -> Document {
    win().document().unwrap()
}
pub fn find(q: &str) -> Option<Element> {
    doc().query_selector(q).ok().flatten()
}
pub fn el(q: &str) -> Element {
    find(q).unwrap_or_else(|| panic!("missing element {q}"))
}
pub fn html(q: &str, v: &str) {
    if let Some(e) = find(q) {
        e.set_inner_html(v)
    }
}
pub fn text(q: &str, v: &str) {
    if let Some(e) = find(q) {
        e.set_text_content(Some(v))
    }
}
pub fn prop(e: &JsValue, k: &str) -> String {
    js_sys::Reflect::get(e, &k.into())
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_default()
}
pub fn val(q: &str) -> String {
    find(q)
        .map(|x| prop(&x, "value").trim().into())
        .unwrap_or_default()
}
pub fn input(name: &str) -> String {
    val(&format!("[name='{name}']"))
}
pub fn int(name: &str) -> R<i64> {
    input(name)
        .parse()
        .map_err(|_| format!("{name} は整数で入力してください"))
}
pub fn set_value(q: &str, v: &str) {
    if let Some(e) = find(q) {
        let _ = js_sys::Reflect::set(&e, &"value".into(), &v.into());
    }
}
pub fn dialog() -> HtmlDialogElement {
    el("dialog").unchecked_into()
}
pub fn close() {
    dialog().close();
    html("dialog", "")
}
pub fn esc(v: &str) -> String {
    v.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
pub fn e(v: &V) -> String {
    esc(&txt(v))
}
pub fn btn(a: &str, title: &str, cl: &str) -> String {
    format!("<button data-do='{a}' class='{cl}'>{title}</button>")
}
pub fn b(a: &str, title: &str) -> String {
    btn(a, title, "")
}
pub fn field(k: &str, x: impl ToString, ty: &str) -> String {
    let step = if matches!(k, "extra" | "g" | "max") {
        "step='0.001'"
    } else {
        ""
    };
    format!(
        "<input name='{k}' type='{ty}' {step} value='{}'>",
        esc(&x.to_string())
    )
}
pub fn label(s: &str, body: String) -> String {
    format!("<label>{s}{body}</label>")
}
pub fn options(
    name: &str,
    value: &str,
    items: impl IntoIterator<Item = (String, String)>,
) -> String {
    let mut out = format!("<select name='{name}'>");
    for (k, s) in items {
        out += &format!(
            "<option value='{}' {}>{}</option>",
            esc(&k),
            if k == value { "selected" } else { "" },
            esc(&s)
        )
    }
    out + "</select>"
}
pub fn select(k: &str, v: &str, items: &[&str]) -> String {
    options(k, v, items.iter().map(|x| (x.to_string(), x.to_string())))
}
pub fn tabs(action: &str, active: usize, items: &[&str]) -> String {
    let mut s = "<div class='tabs'>".to_owned();
    for (i, title) in items.iter().enumerate() {
        s += &btn(
            &format!("{action}:{i}"),
            title,
            if i == active { "on" } else { "" },
        )
    }
    s + "</div>"
}
pub fn table(head: &str, rows: String) -> String {
    format!("<div class='scroll'><table><thead><tr><th>{}</th></tr></thead><tbody>{rows}</tbody></table></div>",head.replace('|',"</th><th>"))
}
pub fn modal(title: &str, body: String, actions: String) {
    html("dialog",&format!("<div class='head bar'><h2>{}</h2>{}</div>{body}<p class='error'></p><div class='tools'>{actions}</div>",esc(title),b("close","閉じる")));
    if !dialog().open() {
        let _ = dialog().show_modal();
    }
    dialog().set_scroll_top(0)
}
pub fn toast(s: &str) {
    text("output", s);
    let o = el("output");
    let _ = o.remove_attribute("hidden");
    let stamp = js_sys::Date::now().to_string();
    let _ = o.set_attribute("data-notice", &stamp);
    later(4500, move || {
        if o.get_attribute("data-notice").as_ref() == Some(&stamp) {
            let _ = o.set_attribute("hidden", "");
        }
    })
}
pub fn later(ms: i32, f: impl FnOnce() + 'static) {
    let cb = Closure::once_into_js(f);
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), ms);
}
pub fn on(target: &web_sys::EventTarget, kind: &str, f: impl Fn(Event) + 'static) {
    let cb = Closure::wrap(Box::new(f) as Box<dyn Fn(Event)>);
    target
        .add_event_listener_with_callback(kind, cb.as_ref().unchecked_ref())
        .unwrap();
    cb.forget();
}
pub fn download(name: &str, s: &str) -> R {
    let parts = js_sys::Array::of1(&s.into());
    let blob = web_sys::Blob::new_with_str_sequence(&parts).map_err(js_error)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(js_error)?;
    let a: web_sys::HtmlAnchorElement = doc().create_element("a").unwrap().unchecked_into();
    a.set_download(name);
    a.set_href(&url);
    a.click();
    toast(&format!(
        "ファイルの出力を開始しました。保存先をご確認ください。\n{name}"
    ));
    later(3000, move || {
        let _ = web_sys::Url::revoke_object_url(&url);
    });
    Ok(())
}
pub fn js_error(v: JsValue) -> String {
    v.as_string()
        .or_else(|| {
            js_sys::Reflect::get(&v, &"message".into())
                .ok()?
                .as_string()
        })
        .unwrap_or_else(|| {
            "処理に失敗しました。保存先の空き容量やアクセス権を確認してください".into()
        })
}
pub fn is_master_app() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::Reflect::get(&win(), &"loadformMaster".into())
            .ok()
            .and_then(|m| js_sys::Reflect::get(&m, &"active".into()).ok())
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
}
#[cfg(target_arch = "wasm32")]
pub async fn master_call(method: &str, args: &js_sys::Array) -> Result<JsValue, String> {
    let m = js_sys::Reflect::get(&win(), &"loadformMaster".into()).map_err(js_error)?;
    let f: js_sys::Function = js_sys::Reflect::get(&m, &method.into())
        .map_err(js_error)?
        .unchecked_into();
    let promise: js_sys::Promise = f.apply(&m, args).map_err(js_error)?.unchecked_into();
    wasm_bindgen_futures::JsFuture::from(promise)
        .await
        .map_err(js_error)
}
pub fn upload(kind: &str) {
    let file: web_sys::HtmlInputElement = el("#upload").unchecked_into();
    file.set_accept(&format!(".{kind}"));
    file.set_value("");
    file.click()
}
pub fn read_file() {
    let input: web_sys::HtmlInputElement = el("#upload").unchecked_into();
    let Some(file) = input.files().and_then(|x| x.get(0)) else {
        return;
    };
    if file.size() > 8e6 {
        toast("8 MB 以下にしてください");
        return;
    }
    wasm_bindgen_futures::spawn_local(async move {
        let result = wasm_bindgen_futures::JsFuture::from(file.text()).await;
        event(move |app| {
            let data = result
                .map_err(js_error)?
                .as_string()
                .ok_or("ファイルを読めません")?;
            if input.accept() == ".json" {
                app.open(parse(&data)?)
            } else {
                app.import(&data)
            }
        });
    });
}
