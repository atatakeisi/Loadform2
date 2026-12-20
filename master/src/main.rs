#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

#[derive(Serialize)]
struct LocalCaseInfo {
    filename: String,
    size_bytes: u64,
    modified_epoch: u64,
}

fn storage_root() -> Result<PathBuf, String> {
    let home = std::env::var("HOME").map_err(|_| "HOME ディレクトリを取得できません".to_string())?;
    let root = PathBuf::from(home).join("Documents").join("Loadform2");
    fs::create_dir_all(root.join("cases")).map_err(|e| format!("保存フォルダ作成エラー: {e}"))?;
    fs::create_dir_all(root.join("photos")).map_err(|e| format!("写真フォルダ作成エラー: {e}"))?;
    Ok(root)
}

fn safe_filename(raw: &str, default_ext: &str) -> Result<String, String> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .take(120)
        .collect();
    if cleaned.is_empty() || cleaned.starts_with('.') || cleaned.contains("..") {
        return Err("不正なファイル名です".into());
    }
    if cleaned.ends_with(default_ext) {
        Ok(cleaned)
    } else {
        Ok(format!("{cleaned}{default_ext}"))
    }
}

#[tauri::command]
fn master_dir() -> Result<String, String> {
    Ok(storage_root()?.to_string_lossy().into_owned())
}

#[tauri::command]
fn save_case_local(filename: String, content: String) -> Result<String, String> {
    let name = safe_filename(&filename, ".json")?;
    let path = storage_root()?.join("cases").join(&name);
    fs::write(&path, content.as_bytes()).map_err(|e| format!("JSON 保存エラー: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
fn list_cases_local() -> Result<Vec<LocalCaseInfo>, String> {
    let dir = storage_root()?.join("cases");
    let mut items = vec![];
    for entry in fs::read_dir(&dir).map_err(|e| format!("フォルダ読込エラー: {e}"))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let meta = entry.metadata().map_err(|e| e.to_string())?;
        let modified_epoch = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if let Some(filename) = path.file_name().and_then(|s| s.to_str()) {
            items.push(LocalCaseInfo {
                filename: filename.to_string(),
                size_bytes: meta.len(),
                modified_epoch,
            });
        }
    }
    items.sort_by_key(|a| std::cmp::Reverse(a.modified_epoch));
    Ok(items)
}

#[tauri::command]
fn load_case_local(filename: String) -> Result<String, String> {
    let name = safe_filename(&filename, ".json")?;
    let path = storage_root()?.join("cases").join(&name);
    fs::read_to_string(&path).map_err(|e| format!("JSON 読込エラー: {e}"))
}

#[tauri::command]
fn save_plate_photo_local(filename: String, bytes: Vec<u8>) -> Result<String, String> {
    if bytes.is_empty() || bytes.len() > 20 * 1024 * 1024 {
        return Err("画像サイズ不正（20MB 以下にしてください）".into());
    }
    let name = safe_filename(&filename, ".jpg")?;
    let path = storage_root()?.join("photos").join(&name);
    fs::write(&path, &bytes).map_err(|e| format!("写真保存エラー: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
fn open_storage_dir() -> Result<(), String> {
    let root = storage_root()?;
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&root)
            .spawn()
            .map_err(|e| format!("Finder 起動エラー: {e}"))?;
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(&root)
            .spawn()
            .map_err(|e| format!("Explorer 起動エラー: {e}"))?;
    }
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            master_dir,
            save_case_local,
            list_cases_local,
            load_case_local,
            save_plate_photo_local,
            open_storage_dir
        ])
        .run(tauri::generate_context!())
        .expect("error while running Loadform 2 Master");
}
