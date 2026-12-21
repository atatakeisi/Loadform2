use rustix::fs::{
    mkdirat, open, openat, renameat_with, statat, AtFlags, Dir, FileType, Mode, OFlags, RenameFlags,
};
use rustix::io::Errno;
use serde::Serialize;
use std::{
    fs::File,
    io::{Read, Write},
    os::fd::OwnedFd,
    path::PathBuf,
    time::UNIX_EPOCH,
};
use uuid::Uuid;

const MAX_JSON: u64 = 8_000_000;
#[derive(Serialize)]
struct LocalCaseInfo {
    filename: String,
    size_bytes: u64,
    modified_epoch: u64,
}
fn error(e: impl std::fmt::Display) -> String {
    format!("Mac 保存フォルダ：{e}")
}
fn dir_flags() -> OFlags {
    OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC
}

// Walk one component at a time relative to a trusted, already open directory.
fn subdir(parent: &OwnedFd, name: &str) -> Result<OwnedFd, String> {
    match mkdirat(parent, name, Mode::from_raw_mode(0o700)) {
        Ok(()) | Err(Errno::EXIST) => (),
        Err(e) => return Err(error(e)),
    }
    openat(parent, name, dir_flags(), Mode::empty()).map_err(error)
}
fn storage_root() -> Result<(PathBuf, OwnedFd), String> {
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("HOME を取得できません")?);
    if !home.is_absolute() {
        return Err("ホームフォルダが不正です".into());
    }
    let fd = open(&home, dir_flags(), Mode::empty()).map_err(error)?;
    let docs = subdir(&fd, "Documents")?;
    let root = subdir(&docs, "Loadform2")?;
    Ok((home.join("Documents/Loadform2"), root))
}
fn safe_filename(raw: &str, ext: &str) -> Result<(), String> {
    if raw.len() > 240
        || !raw.ends_with(ext)
        || raw.starts_with('.')
        || raw.contains("..")
        || raw
            .chars()
            .any(|c| c.is_control() || "\\/:*?\"<>|".contains(c))
    {
        return Err("ファイル名が不正です".into());
    }
    Ok(())
}
fn commit_file(dir: &OwnedFd, name: &str, bytes: &[u8]) -> Result<(), String> {
    // A failed write can only leave an unlisted .partial file.
    let temp = format!(".{}.partial", Uuid::new_v4());
    let fd = openat(
        dir,
        &temp,
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::from_raw_mode(0o600),
    )
    .map_err(error)?;
    let mut file = File::from(fd);
    file.write_all(bytes).map_err(error)?;
    file.sync_all().map_err(error)?;
    renameat_with(dir, &temp, dir, name, RenameFlags::NOREPLACE).map_err(error)
}
fn save(folder: &str, filename: &str, ext: &str, bytes: &[u8]) -> Result<String, String> {
    safe_filename(filename, ext)?;
    let (root, fd) = storage_root()?;
    let dir = subdir(&fd, folder)?;
    let name = format!(
        "{}_{}{}",
        filename.trim_end_matches(ext),
        Uuid::new_v4().simple(),
        ext
    );
    safe_filename(&name, ext)?;
    commit_file(&dir, &name, bytes)?;
    Ok(root.join(folder).join(name).to_string_lossy().into_owned())
}
fn case_file(dir: &OwnedFd, name: &str) -> Result<File, String> {
    safe_filename(name, ".json")?;
    let file = File::from(
        openat(
            dir,
            name,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(error)?,
    );
    let meta = file.metadata().map_err(error)?;
    if !meta.is_file() || meta.len() > MAX_JSON {
        return Err("8 MB 以下の通常ファイルを選択してください".into());
    }
    Ok(file)
}
#[tauri::command]
fn master_dir() -> Result<String, String> {
    let (path, fd) = storage_root()?;
    subdir(&fd, "cases")?;
    subdir(&fd, "photos")?;
    Ok(path.to_string_lossy().into_owned())
}
#[tauri::command]
fn save_case_local(filename: String, content: String) -> Result<String, String> {
    if content.len() as u64 > MAX_JSON
        || !serde_json::from_str::<serde_json::Value>(&content).is_ok_and(|v| v.is_object())
    {
        return Err("8 MB 以下の案件 JSON が必要です".into());
    }
    save("cases", &filename, ".json", content.as_bytes())
}
#[tauri::command]
fn list_cases_local() -> Result<Vec<LocalCaseInfo>, String> {
    let dir = subdir(&storage_root()?.1, "cases")?;
    let mut items = vec![];
    for entry in Dir::read_from(&dir).map_err(error)? {
        let entry = entry.map_err(error)?;
        let Ok(name) = entry.file_name().to_str() else {
            continue;
        };
        let Ok(file) = case_file(&dir, name) else {
            continue;
        };
        let meta = file.metadata().map_err(error)?;
        let modified_epoch = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        items.push(LocalCaseInfo {
            filename: name.into(),
            size_bytes: meta.len(),
            modified_epoch,
        });
    }
    items.sort_by_key(|a| std::cmp::Reverse(a.modified_epoch));
    Ok(items)
}
#[tauri::command]
fn load_case_local(filename: String) -> Result<String, String> {
    let dir = subdir(&storage_root()?.1, "cases")?;
    read_json(case_file(&dir, &filename)?)
}
fn read_json(file: File) -> Result<String, String> {
    let mut text = String::new();
    file.take(MAX_JSON + 1)
        .read_to_string(&mut text)
        .map_err(error)?;
    if text.len() as u64 > MAX_JSON {
        return Err("JSON サイズ超過".into());
    }
    Ok(text)
}
const CATALOG: &str = "catalog.json";
fn catalog_exists(root: &OwnedFd) -> Result<bool, String> {
    match statat(root, CATALOG, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) if FileType::from_raw_mode(stat.st_mode) == FileType::RegularFile => Ok(true),
        Ok(_) => Err("保有マスターの保存先が通常ファイルではありません".into()),
        Err(Errno::NOENT) => Ok(false),
        Err(e) => Err(error(e)),
    }
}
// The original catalog.json remains edition 1. New editions are separate, exclusive files.
fn latest_catalog(root: &OwnedFd) -> Result<u32, String> {
    let mut latest = u32::from(catalog_exists(root)?);
    for entry in Dir::read_from(root).map_err(error)? {
        let entry = entry.map_err(error)?;
        if let Some(version) = entry
            .file_name()
            .to_str()
            .ok()
            .and_then(|s| s.strip_prefix("catalog-v"))
            .and_then(|s| s.strip_suffix(".json"))
            .and_then(|s| s.parse::<u32>().ok())
        {
            latest = latest.max(version);
        }
    }
    Ok(latest)
}
fn catalog_name(version: u32) -> String {
    if version == 1 {
        CATALOG.to_string()
    } else {
        format!("catalog-v{version}.json")
    }
}
fn read_catalog(root: &OwnedFd) -> Result<Option<String>, String> {
    let version = latest_catalog(root)?;
    if version == 0 {
        return Ok(None);
    }
    let raw = read_json(case_file(root, &catalog_name(version))?)?;
    let v: serde_json::Value = serde_json::from_str(&raw).map_err(error)?;
    if v["edition"].as_u64().unwrap_or(1) != u64::from(version) {
        return Err("元表の版番号が一致しません".into());
    }
    Ok(Some(raw))
}
#[tauri::command]
fn load_catalog_local() -> Result<Option<String>, String> {
    read_catalog(&storage_root()?.1)
}
fn store_catalog(root: &OwnedFd, content: &str) -> Result<(), String> {
    if content.len() as u64 > MAX_JSON {
        return Err("保有マスターは8 MBまでです".into());
    }
    let v: serde_json::Value = serde_json::from_str(content).map_err(error)?;
    if v["schema"] != "loadform-catalog-v1" || !v["trucks"].is_array() || !v["units"].is_array() {
        return Err("保有マスター JSON が必要です".into());
    }
    let version = latest_catalog(root)?
        .checked_add(1)
        .ok_or("元表の版番号上限です")?;
    if v["edition"].as_u64() != Some(u64::from(version)) {
        return Err("別の版が確定済みです。元表を読み直してください".into());
    }
    commit_file(root, &catalog_name(version), content.as_bytes())
}
#[tauri::command]
fn save_catalog_local(content: String) -> Result<(), String> {
    store_catalog(&storage_root()?.1, &content)
}
#[tauri::command]
fn save_plate_photo_local(filename: String, bytes: Vec<u8>) -> Result<String, String> {
    if bytes.is_empty() || bytes.len() > 20_000_000 {
        return Err("画像は20 MB 以下にしてください".into());
    }
    save("photos", &filename, ".jpg", &bytes)
}
#[tauri::command]
fn load_publish_key_local() -> Result<String, String> {
    let (_, root) = storage_root()?;
    let file = File::from(
        openat(
            &root,
            "PUBLISH_KEY.txt",
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|_| "PUBLISH_KEY.txt が見つかりません（~/Documents/Loadform2/）".to_string())?,
    );
    let meta = file.metadata().map_err(error)?;
    if !meta.is_file() || meta.len() > 512 {
        return Err("PUBLISH_KEY.txt の形式が不正です".into());
    }
    let mut text = String::new();
    file.take(513).read_to_string(&mut text).map_err(error)?;
    let key = text.trim().to_string();
    if key.len() < 32 {
        return Err("PUBLISH_KEY.txt のキーが短すぎます".into());
    }
    Ok(key)
}
#[tauri::command]
fn open_storage_dir() -> Result<(), String> {
    let (root, _) = storage_root()?;
    #[cfg(target_os = "macos")]
    std::process::Command::new("/usr/bin/open")
        .arg(&root)
        .spawn()
        .map_err(error)?;
    Ok(())
}
fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            master_dir,
            load_catalog_local,
            save_catalog_local,
            save_case_local,
            list_cases_local,
            load_case_local,
            save_plate_photo_local,
            load_publish_key_local,
            open_storage_dir
        ])
        .run(tauri::generate_context!())
        .expect("error while running Loadform 2 Master");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exclusive_save_and_confined_reads() {
        let path = std::env::temp_dir().join(Uuid::new_v4().to_string());
        std::fs::create_dir(&path).unwrap();
        let dir = open(&path, dir_flags(), Mode::empty()).unwrap();
        let catalog = r#"{"schema":"loadform-catalog-v1","trucks":[],"units":[]}"#;
        assert!(!catalog_exists(&dir).unwrap());
        commit_file(&dir, CATALOG, catalog.as_bytes()).unwrap();
        assert_eq!(read_catalog(&dir).unwrap().as_deref(), Some(catalog));
        let updated = catalog.replace(r#""units":[]"#, r#""units":[],"edition":2"#);
        store_catalog(&dir, &updated).unwrap();
        assert!(store_catalog(&dir, "{}").is_err());
        assert!(store_catalog(&dir, &" ".repeat(MAX_JSON as usize + 1)).is_err());
        assert_eq!(
            read_json(case_file(&dir, CATALOG).unwrap()).unwrap(),
            catalog
        );
        assert_eq!(read_catalog(&dir).unwrap(), Some(updated.clone()));
        assert!(store_catalog(&dir, &updated).is_err());
        assert_eq!(read_catalog(&dir).unwrap(), Some(updated));
        let nested = subdir(&dir, "nested").unwrap();
        std::os::unix::fs::symlink("../catalog.json", path.join("nested/catalog.json")).unwrap();
        assert!(store_catalog(&nested, catalog).is_err());
        assert!(case_file(&nested, CATALOG).is_err());
        commit_file(&dir, "example.json", b"first").unwrap();
        assert!(commit_file(&dir, "example.json", b"second").is_err());
        let mut contents = String::new();
        case_file(&dir, "example.json")
            .unwrap()
            .read_to_string(&mut contents)
            .unwrap();
        assert_eq!(contents, "first");
        for name in [
            "../case.json",
            "sub/case.json",
            ".hidden.json",
            "file.jpg",
            "..\\bad.json",
        ] {
            assert!(case_file(&dir, name).is_err());
        }
        std::os::unix::fs::symlink("example.json", path.join("alias.json")).unwrap();
        assert!(case_file(&dir, "alias.json").is_err());
        std::os::unix::fs::symlink(&path, path.join("cases")).unwrap();
        assert!(subdir(&dir, "cases").is_err());
    }
}
