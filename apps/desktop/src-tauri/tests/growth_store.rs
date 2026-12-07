mod common;

use common::TestDir;
use std::{
    fs,
    os::unix::fs::{symlink, PermissionsExt},
    path::Path,
};
use u2ac_companion_core::growth::{GrowthData, GrowthTime, JournalKind};
use u2ac_desktop::growth::{
    portable::{decode, encode},
    store::GrowthStore,
};

fn now() -> GrowthTime {
    GrowthTime {
        unix_ms: 1_797_264_000_000,
        day: "2026-12-14".parse().unwrap(),
        hour: 10,
    }
}

fn rng() -> impl FnMut() -> f64 {
    let mut state = 42_u32;
    move || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(state) / 4_294_967_296.0
    }
}

fn read(path: &Path) -> GrowthData {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn code(json: &[u8]) -> String {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    use sha2::{Digest, Sha256};
    let checksum = u64::from_be_bytes(Sha256::digest(json)[..8].try_into().unwrap());
    format!("U2AC1-{checksum:016x}-{}", URL_SAFE_NO_PAD.encode(json))
}

#[test]
fn portable_round_trip_keeps_exact_growth_data() {
    let mut g = GrowthData::new(now(), &mut rng());
    g.satiety = 57.123_456_789_012_34;
    g.set_nickname("Hồng").unwrap();
    let encoded = encode(&g).unwrap();
    assert_eq!(encoded, code(&serde_json::to_vec(&g).unwrap()));
    assert_eq!(decode(&format!(" \n{encoded}\t")).unwrap(), g);
}

#[test]
fn portable_rejects_bad_checksum_noncanonical_and_oversize_codes() {
    let g = GrowthData::new(now(), &mut rng());
    let mut json = serde_json::to_vec(&g).unwrap();
    let valid = code(&json);
    let wrong_checksum = format!("U2AC1-0000000000000000-{}", &valid[23..]);
    assert!(decode(&wrong_checksum).is_err());
    let uppercase = format!(
        "U2AC1-{}-{}",
        valid[6..22].to_ascii_uppercase(),
        &valid[23..]
    );
    assert!(decode(&uppercase).is_err());
    assert!(decode(&format!("{valid}=")).is_err());
    json.resize(65_536, b' ');
    assert_eq!(decode(&code(&json)).unwrap(), g);
    json.push(b' ');
    assert!(decode(&code(&json)).is_err());
    assert!(decode(&code(&[0xff])).is_err());
}

#[test]
fn portable_rejects_invalid_growth_and_prefs() {
    let mut g = GrowthData::new(now(), &mut rng());
    let mut extra = serde_json::to_value(&g).unwrap();
    extra["prefs"] = serde_json::json!({"x": 42});
    assert!(decode(&code(&serde_json::to_vec(&extra).unwrap())).is_err());
    g.affinity = 10_001;
    assert!(decode(&code(&serde_json::to_vec(&g).unwrap())).is_err());
    assert!(encode(&g).is_err());
}

#[test]
fn writes_private_files_and_batches_periodic_flushes() {
    let root = TestDir::new();
    let dir = root.path().join("growth");
    let path = dir.join("growth.json");
    let mut store = GrowthStore::open(Some(&dir), now(), &mut rng());
    store.flush(0, true).unwrap();
    assert_eq!(mode(&dir), 0o700);
    assert_eq!(mode(&path), 0o600);
    assert_eq!(mode(&dir.join("growth.lock")), 0o600);
    store.data_mut().mood = 83;
    store.flush(9_999, false).unwrap();
    assert_eq!(read(&path).mood, 70);
    store.flush(10_000, false).unwrap();
    assert_eq!(read(&path).mood, 83);
    store.data_mut().mood = 84;
    store.flush(10_001, true).unwrap();
    assert_eq!(read(&path).mood, 84);
    drop(store);
    let reopened = GrowthStore::open(Some(&dir), now(), &mut rng());
    assert_eq!(reopened.data().mood, 84);
    assert!(!reopened.recovery_warning());
}

#[test]
fn invalid_file_is_quarantined_privately_without_overwriting_collision() {
    let dir = TestDir::new();
    let mut invalid = GrowthData::new(now(), &mut rng());
    invalid.schema_version = 2;
    let invalid = serde_json::to_vec(&invalid).unwrap();
    let path = dir.path().join("growth.json");
    let prefix = format!("growth.corrupt-{}", now().unix_ms);
    let colliding = dir.path().join(format!("{prefix}.json"));
    fs::write(&colliding, "older backup").unwrap();
    fs::write(&path, &invalid).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    let mut store = GrowthStore::open(Some(dir.path()), now(), &mut rng());
    assert_eq!(store.data().mood, 70);
    assert!(store.recovery_warning());
    assert_eq!(store.data().journal[0].kind, JournalKind::Recovery);
    store.flush(0, true).unwrap();
    assert_eq!(&read(&path), store.data());
    assert_eq!(fs::read_to_string(colliding).unwrap(), "older backup");
    let numbered = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| {
            p.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with(&format!("{prefix}-"))
        })
        .unwrap();
    assert_eq!(fs::read(&numbered).unwrap(), invalid);
    assert_eq!(mode(&numbered), 0o600);
}

#[test]
fn failed_replace_does_not_change_ram_and_failed_flush_retries_dirty_state() {
    let dir = TestDir::new();
    let path = dir.path().join("growth.json");
    let mut store = GrowthStore::open(Some(dir.path()), now(), &mut rng());
    fs::create_dir(&path).unwrap();
    store.data_mut().mood = 77;
    let previous = store.data().clone();
    let mut next = previous.clone();
    next.mood = 23;
    assert!(store.replace(next, now(), 0, false).is_err());
    assert_eq!(store.data(), &previous);
    assert!(store.flush(10_000, false).is_err());
    assert_eq!(
        [store.take_write_warning(), store.take_write_warning()],
        [true, false]
    );
    fs::remove_dir(&path).unwrap();
    store.flush(19_999, false).unwrap();
    assert!(!path.exists());
    store.flush(20_000, false).unwrap();
    assert_eq!(read(&path), previous);
}

#[test]
fn import_backs_up_latest_ram_before_replacing_and_reset_skips_backup() {
    let dir = TestDir::new();
    let path = dir.path().join("growth.json");
    let mut store = GrowthStore::open(Some(dir.path()), now(), &mut rng());
    store.flush(0, true).unwrap();
    store.data_mut().mood = 75;
    let previous = store.data().clone();
    let mut next = previous.clone();
    next.mood = 20;
    store.replace(next.clone(), now(), 1, true).unwrap();
    let backup = dir
        .path()
        .join(format!("growth.before-import-{}.json", now().unix_ms));
    assert_eq!(mode(&backup), 0o600);
    assert_eq!(read(&backup), previous);
    assert_eq!(read(&path), next);
    assert_eq!(store.data(), &next);
    store.replace(previous.clone(), now(), 2, false).unwrap();
    assert_eq!(read(&path), previous);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 3);
}

#[test]
fn lifetime_lock_keeps_racing_instance_in_ram_mode() {
    let dir = TestDir::new();
    let path = dir.path().join("growth.json");
    let mut first = GrowthStore::open(Some(dir.path()), now(), &mut rng());
    first.data_mut().mood = 81;
    first.flush(0, true).unwrap();
    let mut second = GrowthStore::open(Some(dir.path()), now(), &mut rng());
    assert_eq!(second.data().mood, 70);
    drop(first);
    second.data_mut().mood = 11;
    assert!(second.flush(0, true).is_err());
    assert_eq!(read(&path).mood, 81);
}

#[test]
fn nonregular_startup_data_is_not_quarantined_or_replaced() {
    let dir = TestDir::new();
    let path = dir.path().join("growth.json");
    let target = dir.path().join("target.json");
    fs::write(&target, "untouched").unwrap();
    symlink(&target, &path).unwrap();
    let mut store = GrowthStore::open(Some(dir.path()), now(), &mut rng());
    assert!(!store.recovery_warning());
    store.data_mut().mood = 22;
    assert!(store.flush(0, true).is_err());
    assert_eq!(fs::read_link(path).unwrap(), target);
    assert_eq!(fs::read_to_string(target).unwrap(), "untouched");
}

#[test]
fn growth_directory_symlink_is_rejected_even_with_a_trailing_slash() {
    let root = TestDir::new();
    let target = root.path().join("target");
    let dir = root.path().join("growth");
    fs::create_dir(&target).unwrap();
    symlink(&target, &dir).unwrap();
    let with_slash = dir.join("");
    let mut store = GrowthStore::open(Some(&with_slash), now(), &mut rng());
    assert!(store.flush(0, true).is_err());
    assert_eq!(fs::read_dir(target).unwrap().count(), 0);
}
