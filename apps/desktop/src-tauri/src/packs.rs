use std::path::Path;
use tauri_plugin_dialog::FilePath;
use u2ac_character_pack::{
    install_pack, list_packs, validate_dir, PackEntry, PackError, ValidPack, BUNDLED_ID,
};

pub use u2ac_character_pack::pack_view;

/// Returns the warnings alone if no candidate validates, including the bundled pack.
pub fn select_pack(
    env_dir: Option<&Path>,
    data_dir: &Path,
    active: Option<&str>,
    bundled: &Path,
) -> Result<(ValidPack, Vec<String>), Vec<String>> {
    let mut warnings = Vec::new();
    if let Some(dir) = env_dir {
        if let Some(pack) = candidate(dir, "Gói nhân vật thử nghiệm", &mut warnings) {
            return Ok((pack, warnings));
        }
    }
    if let Some(id) = active {
        if valid_id(id) {
            if let Some(pack) = candidate(
                &data_dir.join("characters").join(id),
                "Gói nhân vật đã chọn",
                &mut warnings,
            ) {
                return Ok((pack, warnings));
            }
        } else {
            warnings.push("Tên gói nhân vật đã chọn không hợp lệ".into());
        }
    }
    match candidate(bundled, "Gói nhân vật đi kèm", &mut warnings) {
        Some(pack) => Ok((pack, warnings)),
        None => Err(warnings),
    }
}

fn candidate(dir: &Path, label: &str, warnings: &mut Vec<String>) -> Option<ValidPack> {
    match validate_dir(dir) {
        Ok(pack) => Some(pack),
        Err(errors) => {
            warnings.extend(
                user_reasons(&errors, usize::MAX)
                    .into_iter()
                    .map(|reason| format!("{label}: {reason}")),
            );
            None
        }
    }
}

fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn user_reasons(errors: &[PackError], max: usize) -> Vec<String> {
    let mut reasons = Vec::new();
    for error in errors {
        if reasons.len() == max {
            break;
        }
        // The installer exposes controlled messages, never the file path or manifest input.
        let reason = error.install_message();
        if !reasons.iter().any(|existing| existing == reason) {
            reasons.push(reason.to_owned());
        }
    }
    reasons
}

pub fn versioned(url: &str, n: u64) -> String {
    format!("{url}?v={n}")
}

pub fn revalidate(path: &Path) -> Result<ValidPack, Vec<String>> {
    validate_dir(path).map_err(|errors| user_reasons(&errors, 3))
}

pub fn switch_target(characters: &Path, id: &str) -> Result<ValidPack, Vec<String>> {
    if !valid_id(id) || id == BUNDLED_ID {
        return Err(vec!["Tên gói nhân vật không hợp lệ".into()]);
    }
    let pack = revalidate(&characters.join(id))?;
    if pack.manifest.id != id {
        return Err(vec!["Tên gói không khớp với thư mục đã cài".into()]);
    }
    Ok(pack)
}

pub fn install_selected_folder(
    selected: Option<FilePath>,
    characters: Option<&Path>,
) -> Option<Result<ValidPack, Vec<String>>> {
    selected.map(|folder| {
        let characters =
            characters.ok_or_else(|| vec!["Không mở được thư mục gói nhân vật".into()])?;
        let source = folder
            .into_path()
            .map_err(|_| vec!["Không mở được thư mục đã chọn".into()])?;
        let entry = install_pack(&source, characters).map_err(|errors| user_reasons(&errors, 3))?;
        switch_target(characters, &entry.id)
    })
}

pub fn menu_entries(characters: Option<&Path>, bundled: &Path) -> Vec<PackEntry> {
    let mut entries = characters.map(list_packs).unwrap_or_default();
    if let Ok(pack) = validate_dir(bundled) {
        entries.push(pack.manifest.into());
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;
    use std::fs;

    #[test]
    fn user_reasons_hide_paths_and_cap() {
        let reasons = [
            "không tìm thấy tệp",
            "không có quyền truy cập",
            "vượt quá 4 MiB",
            "không đọc được thư mục",
            "không đọc được ảnh",
        ];
        let errors = reasons[..1]
            .iter()
            .chain(&reasons)
            .map(|reason| PackError::File("/private/gói/ảnh.png".into(), (*reason).into()))
            .collect::<Vec<_>>();
        let displayed = user_reasons(&errors, 3);
        assert_eq!(displayed, reasons[..3]);
        assert!(displayed.iter().all(|reason| !reason.contains('/')));
        assert!(user_reasons(&errors, 0).is_empty());
    }

    #[test]
    fn asset_urls_change_on_each_load() {
        let url = "asset://localhost/a.png";
        assert_eq!(versioned(url, 1), "asset://localhost/a.png?v=1");
        assert_ne!(versioned(url, 1), versioned(url, 2));
    }

    #[test]
    fn switch_to_invalid_pack_keeps_current() {
        let characters = TestDir::new();
        let broken = characters.path().join("broken");
        fs::create_dir(&broken).unwrap();
        fs::write(broken.join("manifest.json"), "{").unwrap();
        let reasons = switch_target(characters.path(), "broken").unwrap_err();
        assert!(!reasons.is_empty());
        assert!(switch_target(characters.path(), "../outside").is_err());
    }

    #[test]
    fn selected_folder_installs_and_revalidates_destination() {
        let source = TestDir::new();
        let characters = TestDir::new();
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../characters/test-pack");
        let pack = validate_dir(&fixture).unwrap();
        for asset in &pack.files {
            let target = source.path().join(asset.strip_prefix(&pack.dir).unwrap());
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::copy(asset, target).unwrap();
        }
        let mut manifest = pack.manifest;
        manifest.id = "demo-pack".into();
        fs::write(
            source.path().join("manifest.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        assert!(install_selected_folder(None, Some(characters.path())).is_none());
        assert_eq!(fs::read_dir(characters.path()).unwrap().count(), 0);
        let installed = install_selected_folder(
            Some(source.path().to_path_buf().into()),
            Some(characters.path()),
        )
        .unwrap()
        .unwrap();
        assert_eq!(installed.manifest.id, "demo-pack");
        assert_eq!(installed.dir, characters.path().join("demo-pack"));
    }
}
