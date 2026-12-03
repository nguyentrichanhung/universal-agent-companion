use std::path::Path;
use u2ac_character_pack::{validate_dir, PackError, ValidPack};

pub use u2ac_character_pack::pack_view;

/// Selects a pack with the required bundled resource as the last fallback.
///
/// # Panics
/// Panics if no candidate validates. Use [`try_select_pack`] in the app to handle
/// missing or damaged resources without panicking.
pub fn select_pack(
    env_dir: Option<&Path>,
    data_dir: &Path,
    active: Option<&str>,
    bundled: &Path,
) -> (ValidPack, Vec<String>) {
    try_select_pack(env_dir, data_dir, active, bundled)
        .unwrap_or_else(|warnings| panic!("{}", warnings.join("\n")))
}

pub fn try_select_pack(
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
        if !id.is_empty()
            && id.len() <= 64
            && id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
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
            for error in errors {
                // Do not display paths or arbitrary manifest keys in the UI.
                let reason = match &error {
                    PackError::File(_, reason) => reason,
                    PackError::Manifest(_) => "manifest không hợp lệ",
                };
                let warning = format!("{label}: {reason}");
                if !warnings.contains(&warning) {
                    warnings.push(warning);
                }
            }
            None
        }
    }
}
