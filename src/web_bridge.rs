//! WebAssembly browser bridge (`wasm32-unknown-unknown` only).
//! Handles localStorage persistence, async `fetch` for game assets & optional Ollama CORS,
//! native `<input type="file">` picking, Blob downloads (Export 09R), and clipboard image paste.

#![cfg(target_arch = "wasm32")]

use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

pub fn storage_get(key: &str) -> Option<String> {
    let win = web_sys::window()?;
    let st = win.local_storage().ok()??;
    st.get_item(key).ok()?
}

pub fn storage_set(key: &str, val: &str) {
    if let Some(win) = web_sys::window() {
        if let Ok(Some(st)) = win.local_storage() {
            let _ = st.set_item(key, val);
        }
    }
}

pub fn storage_remove(key: &str) {
    if let Some(win) = web_sys::window() {
        if let Ok(Some(st)) = win.local_storage() {
            let _ = st.remove_item(key);
        }
    }
}

pub fn now_unix_secs() -> i64 {
    (js_sys::Date::now() / 1000.0) as i64
}

pub fn encode_url_path(path: &str) -> String {
    path.replace('%', "%25")
        .replace(' ', "%20")
        .replace('#', "%23")
        .replace('?', "%3F")
}

pub async fn fetch_bytes(url: &str) -> Result<Vec<u8>, String> {
    let win = web_sys::window().ok_or_else(|| "No window".to_string())?;
    let resp_val = JsFuture::from(win.fetch_with_str(url))
        .await
        .map_err(|e| format!("fetch error: {e:?}"))?;
    let resp: web_sys::Response = resp_val
        .dyn_into()
        .map_err(|_| "Response cast failed".to_string())?;
    if !resp.ok() {
        return Err(format!("HTTP {} for {}", resp.status(), url));
    }
    let buf_promise = resp
        .array_buffer()
        .map_err(|e| format!("array_buffer failed: {e:?}"))?;
    let buf = JsFuture::from(buf_promise)
        .await
        .map_err(|e| format!("array_buffer await failed: {e:?}"))?;
    let arr = js_sys::Uint8Array::new(&buf);
    Ok(arr.to_vec())
}

pub async fn fetch_text(url: &str) -> Result<String, String> {
    let bytes = fetch_bytes(url).await?;
    String::from_utf8(bytes).map_err(|e| format!("UTF-8 decode error: {e}"))
}

pub async fn fetch_json_request(
    method: &str,
    url: &str,
    body_json: Option<&str>,
) -> Result<String, String> {
    let win = web_sys::window().ok_or_else(|| "No window".to_string())?;
    let opts = web_sys::RequestInit::new();
    opts.set_method(method);
    opts.set_mode(web_sys::RequestMode::Cors);
    if let Some(body) = body_json {
        opts.set_body(&JsValue::from_str(body));
    }
    let req = web_sys::Request::new_with_str_and_init(url, &opts)
        .map_err(|e| format!("Request init failed: {e:?}"))?;
    if body_json.is_some() {
        let _ = req.headers().set("Content-Type", "application/json");
    }
    let resp_val = JsFuture::from(win.fetch_with_request(&req))
        .await
        .map_err(|e| format!("fetch error: {e:?}"))?;
    let resp: web_sys::Response = resp_val
        .dyn_into()
        .map_err(|_| "Response cast failed".to_string())?;
    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let text_promise = resp
        .text()
        .map_err(|e| format!("resp.text failed: {e:?}"))?;
    let text_val = JsFuture::from(text_promise)
        .await
        .map_err(|e| format!("resp.text await failed: {e:?}"))?;
    text_val
        .as_string()
        .ok_or_else(|| "Empty response string".to_string())
}

/// Trigger a real browser `<input type="file">` picker and deliver `(filename, bytes)` asynchronously.
pub fn open_file_picker(
    accept: &str,
    multiple: bool,
    on_files: impl FnOnce(Vec<(String, Vec<u8>)>) + 'static,
) {
    let Some(win) = web_sys::window() else { return };
    let Some(doc) = win.document() else { return };
    let Ok(el) = doc.create_element("input") else { return };
    let Ok(input) = el.dyn_into::<web_sys::HtmlInputElement>() else {
        return;
    };
    input.set_type("file");
    input.set_accept(accept);
    input.set_multiple(multiple);
    let _ = input.style().set_property("display", "none");
    if let Some(body) = doc.body() {
        let _ = body.append_child(&input);
    }

    let cb_slot = Rc::new(RefCell::new(Some(on_files)));
    let input_clone = input.clone();
    let onchange = Closure::wrap(Box::new(move |_ev: web_sys::Event| {
        let Some(files) = input_clone.files() else {
            input_clone.remove();
            return;
        };
        let count = files.length();
        if count == 0 {
            input_clone.remove();
            return;
        }
        let collected: Rc<RefCell<Vec<(String, Vec<u8>)>>> = Rc::new(RefCell::new(Vec::new()));
        let remaining = Rc::new(RefCell::new(count));
        let cb_slot_inner = cb_slot.clone();

        for i in 0..count {
            let Some(file) = files.item(i) else {
                let mut rem = remaining.borrow_mut();
                *rem = rem.saturating_sub(1);
                continue;
            };
            let fname = file.name();
            let Ok(reader) = web_sys::FileReader::new() else {
                let mut rem = remaining.borrow_mut();
                *rem = rem.saturating_sub(1);
                continue;
            };
            let reader_c = reader.clone();
            let collected_c = collected.clone();
            let remaining_c = remaining.clone();
            let cb_slot_c = cb_slot_inner.clone();

            let onload = Closure::once(Box::new(move |_ev: web_sys::Event| {
                if let Ok(res) = reader_c.result() {
                    let arr = js_sys::Uint8Array::new(&res);
                    collected_c.borrow_mut().push((fname, arr.to_vec()));
                }
                let done = {
                    let mut rem = remaining_c.borrow_mut();
                    *rem = rem.saturating_sub(1);
                    *rem == 0
                };
                if done {
                    if let Some(cb) = cb_slot_c.borrow_mut().take() {
                        let out = std::mem::take(&mut *collected_c.borrow_mut());
                        cb(out);
                    }
                }
            }) as Box<dyn FnOnce(web_sys::Event)>);

            reader.set_onloadend(Some(onload.as_ref().unchecked_ref()));
            onload.forget();
            let _ = reader.read_as_array_buffer(&file);
        }
        input_clone.remove();
    }) as Box<dyn FnMut(web_sys::Event)>);

    input.set_onchange(Some(onchange.as_ref().unchecked_ref()));
    onchange.forget();
    input.click();
}

/// Trigger a browser file download from raw bytes (used by Export 09R).
pub fn download_bytes(filename: &str, bytes: &[u8]) {
    let Some(win) = web_sys::window() else { return };
    let Some(doc) = win.document() else { return };
    let arr = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&arr.buffer());
    let bag = web_sys::BlobPropertyBag::new();
    bag.set_type("application/octet-stream");
    let Ok(blob) = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &bag) else {
        return;
    };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else {
        return;
    };
    if let Ok(el) = doc.create_element("a") {
        if let Ok(a) = el.dyn_into::<web_sys::HtmlAnchorElement>() {
            a.set_href(&url);
            a.set_download(filename);
            let _ = a.style().set_property("display", "none");
            if let Some(body) = doc.body() {
                let _ = body.append_child(&a);
                a.click();
                a.remove();
            }
        }
    }
    let _ = web_sys::Url::revoke_object_url(&url);
}

#[derive(Serialize, Deserialize)]
struct StoredSaveSlot {
    filename: String,
    mtime: i64,
    data_b64: String,
}

const SLOTS_KEY: &str = "isaac_save_viewer_slots_v1";

pub fn save_slots_persist(slots: &[(String, i64, Vec<u8>)]) {
    let encoded: Vec<StoredSaveSlot> = slots
        .iter()
        .map(|(filename, mtime, bytes)| StoredSaveSlot {
            filename: filename.clone(),
            mtime: *mtime,
            data_b64: crate::room_scanner::base64_encode(bytes),
        })
        .collect();
    if let Ok(json) = serde_json::to_string(&encoded) {
        storage_set(SLOTS_KEY, &json);
    }
}

pub fn save_slots_load() -> Vec<(String, i64, Vec<u8>)> {
    let Some(raw) = storage_get(SLOTS_KEY) else {
        return Vec::new();
    };
    let Ok(list) = serde_json::from_str::<Vec<StoredSaveSlot>>(&raw) else {
        return Vec::new();
    };
    list.into_iter()
        .filter_map(|s| {
            let bytes = base64_decode(&s.data_b64)?;
            Some((s.filename, s.mtime, bytes))
        })
        .collect()
}

pub fn save_slots_clear() {
    storage_remove(SLOTS_KEY);
}

pub fn base64_decode(input: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let bytes: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    let mut out = Vec::with_capacity((bytes.len() * 3) / 4);
    let mut i = 0;
    while i + 3 < bytes.len() {
        let a = val(bytes[i])?;
        let b = val(bytes[i + 1])?;
        out.push((a << 2) | (b >> 4));
        if bytes[i + 2] != b'=' {
            let c = val(bytes[i + 2])?;
            out.push((b << 4) | (c >> 2));
            if bytes[i + 3] != b'=' {
                let d = val(bytes[i + 3])?;
                out.push((c << 6) | d);
            }
        }
        i += 4;
    }
    Some(out)
}
