mod common;

use common::TestDir;
use std::{fs, sync::mpsc, thread, time::Duration};
use u2ac_desktop::prefs::{load, save, Prefs};

#[test]
fn prefs_corrupt_file_backed_up() {
    let dir = TestDir::new();
    let path = dir.path().join("prefs.json");
    for bad in [b"{".as_slice(), b"\xff".as_slice()] {
        fs::write(&path, bad).unwrap();
        assert_eq!(load(&path).unwrap(), Prefs::default());
        assert!(!path.exists());
        assert_eq!(fs::read(dir.path().join("prefs.json.bak")).unwrap(), bad);
    }
}

#[test]
fn prefs_click_through_reset_on_load() {
    let dir = TestDir::new();
    let path = dir.path().join("prefs.json");
    fs::write(&path, r#"{"click_through":true}"#).unwrap();
    assert_eq!(load(&path).unwrap(), Prefs::default());
    assert!(!dir.path().join("prefs.json.bak").exists());
}

#[test]
fn prefs_scale_clamped() {
    let dir = TestDir::new();
    let path = dir.path().join("prefs.json");
    for (input, expected) in [(0.1, 0.5), (1.5, 1.5), (8.0, 2.0)] {
        fs::write(&path, format!(r#"{{"scale":{input}}}"#)).unwrap();
        assert_eq!(load(&path).unwrap().scale, expected);
    }
    assert_eq!(Prefs::default().scale, 1.0);
}

#[test]
fn prefs_save_is_atomic() {
    let dir = TestDir::new();
    let path = dir.path().join("prefs.json");
    let initial = r#"{"active_pack":"test-pack"}"#;
    fs::write(&path, initial).unwrap();
    let previous = fs::File::open(&path).unwrap();
    let prefs = Prefs {
        x: Some(-25),
        y: Some(200),
        reduced_motion: true,
        scale: 1.25,
        active_pack: Some("test-pack".into()),
        ..Prefs::default()
    };
    save(&path, &prefs).unwrap();
    assert_eq!(load(&path).unwrap(), prefs);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    assert_eq!(std::io::read_to_string(previous).unwrap(), initial);
}

#[test]
fn prefs_failed_backup_surfaces_error_and_blocks_replacement() {
    let dir = TestDir::new();
    let path = dir.path().join("prefs.json");
    let backup = dir.path().join("prefs.json.bak");
    fs::write(&path, b"{broken").unwrap();
    fs::create_dir(&backup).unwrap();
    assert!(load(&path).unwrap_err().to_string().contains("sao lưu"));
    assert!(save(&path, &Prefs::default())
        .unwrap_err()
        .to_string()
        .contains("sao lưu"));
    assert_eq!(fs::read(&path).unwrap(), b"{broken");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 3);

    fs::remove_dir(&backup).unwrap();
    save(&path, &Prefs::default()).unwrap();
    assert_eq!(fs::read(&backup).unwrap(), b"{broken");
    assert_eq!(load(&path).unwrap(), Prefs::default());
}

#[test]
fn prefs_concurrent_recovery_keeps_original_backup() {
    let dir = TestDir::new();
    let path = dir.path().join("prefs.json");
    let backup = dir.path().join("prefs.json.bak");
    fs::write(&path, b"{original").unwrap();
    thread::scope(|scope| {
        // Hold the first writer's lock while a second writer attempts its save.
        let first = fs::File::create(dir.path().join("prefs.json.lock")).unwrap();
        first.lock().unwrap();
        let (started, start) = mpsc::channel();
        let (finished, finish) = mpsc::channel();
        let (loaded, result) = mpsc::channel();
        let path = &path;
        scope.spawn(move || {
            started.send(()).unwrap();
            let prefs = Prefs {
                x: Some(2),
                ..Prefs::default()
            };
            finished.send(save(path, &prefs)).unwrap();
        });
        scope.spawn(move || loaded.send(load(path)).unwrap());
        start.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(
            finish.recv_timeout(Duration::from_millis(300)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        assert!(matches!(result.try_recv(), Err(mpsc::TryRecvError::Empty)));
        assert_eq!(fs::read(path).unwrap(), b"{original");
        assert!(!backup.exists());

        // Simulate the first writer completing recovery and replacement before releasing the lock.
        fs::rename(path, &backup).unwrap();
        let temp = dir.path().join("first.json");
        fs::write(&temp, br#"{"x":1}"#).unwrap();
        fs::rename(temp, path).unwrap();
        drop(first);
        finish
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap();
        let observed = result
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap();
        assert!(matches!(observed.x, Some(1 | 2)));
    });
    assert_eq!(fs::read(backup).unwrap(), b"{original");
    assert_eq!(load(&path).unwrap().x, Some(2));
}

#[test]
fn prefs_save_preserves_pack_selected_since_load() {
    let dir = TestDir::new();
    let path = dir.path().join("prefs.json");
    fs::write(&path, br#"{"active_pack":"test-pack"}"#).unwrap();
    let mut prefs = load(&path).unwrap();
    fs::write(&path, br#"{"active_pack":"rose-chibi"}"#).unwrap();
    prefs.x = Some(42);
    save(&path, &prefs).unwrap();
    let restarted = load(&path).unwrap();
    assert_eq!(restarted.active_pack.as_deref(), Some("rose-chibi"));
    assert_eq!(restarted.x, Some(42));
}

#[test]
fn old_prefs_and_first_consent() {
    use u2ac_desktop::{
        extended::{Consent, ConsentRequest},
        prefs::{Feature, FeatureFlags},
    };
    let dir = TestDir::new();
    let path = dir.path().join("prefs.json");
    fs::write(&path, r#"{"scale":1.5,"active_pack":"rose"}"#).unwrap();
    let mut prefs = load(&path).unwrap();
    assert_eq!(prefs.features, FeatureFlags::default());
    assert_eq!(prefs.feature_consents, prefs.features);
    assert_eq!(prefs.voice_volume, 60);
    let mut consent = Consent::default();
    let before = fs::read(&path).unwrap();
    let ConsentRequest::Confirm(ticket) = consent.request(&prefs, Feature::Voice, true) else {
        panic!()
    };
    assert!(!consent.finish(Feature::Voice, ticket, false));
    assert_eq!(fs::read(&path).unwrap(), before);
    assert!(!prefs.features.voice);
    let ConsentRequest::Confirm(ticket) = consent.request(&prefs, Feature::Voice, true) else {
        panic!()
    };
    assert_eq!(
        consent.request(&prefs, Feature::Voice, true),
        ConsentRequest::Pending
    );
    assert_eq!(
        consent.request(&prefs, Feature::Voice, false),
        ConsentRequest::Apply
    );
    assert!(!consent.finish(Feature::Voice, ticket, true));
    let ConsentRequest::Confirm(ticket) = consent.request(&prefs, Feature::Voice, true) else {
        panic!()
    };
    assert!(consent.finish(Feature::Voice, ticket, true));
    prefs.set_feature(Feature::Voice, true);
    save(&path, &prefs).unwrap();
    prefs.set_feature(Feature::Voice, false);
    save(&path, &prefs).unwrap();
    prefs = load(&path).unwrap();
    assert_eq!(
        consent.request(&prefs, Feature::Voice, true),
        ConsentRequest::Apply
    );
    assert_eq!(
        consent.request(&prefs, Feature::Weather, true),
        ConsentRequest::Confirm(ticket + 1)
    );
    assert!(!prefs.features.voice && prefs.feature_consents.voice);
    assert!(!prefs.features.weather && !prefs.feature_consents.weather);
    assert_eq!(prefs.active_pack.as_deref(), Some("rose"));
}

#[test]
fn stored_feature_flags_require_consent_and_volume_is_clamped() {
    let dir = TestDir::new();
    let path = dir.path().join("prefs.json");
    for (volume, clamped) in [(101, 100), (999, 100), (-1, 0)] {
        fs::write(
            &path,
            format!(r#"{{"features":{{"prompt_topics":true}},"voice_volume":{volume}}}"#),
        )
        .unwrap();
        let prefs = load(&path).unwrap();
        assert!(prefs.features.prompt_topics);
        assert!(!prefs.hook_features().prompt_topics);
        assert_eq!(prefs.voice_volume, clamped);
    }
}

#[test]
fn stale_weather_search_cannot_be_selected() {
    use u2ac_desktop::{
        extended::CitySearches,
        weather::{CityCandidate, WeatherCity},
    };
    let mut searches = CitySearches::default();
    let mut prefs = Prefs::default();
    let prior = WeatherCity::new("Prior".into(), 0., 0.);
    prefs.weather_city = prior.clone();
    let result = CityCandidate {
        city: WeatherCity::new("Hà Nội".into(), 21.027, 105.834).unwrap(),
        admin1: None,
        country: None,
    };
    let mut transport_calls = 0;
    let mut start = |_| {
        transport_calls += 1;
    };
    assert!(searches.begin(false, &mut start).is_none());
    let stale_id = searches.begin(true, &mut start).unwrap().0;
    let next = searches.begin(true, &mut start).unwrap().0;
    assert!(searches.finish(stale_id, vec![result.clone()]).is_none());
    assert!(searches.select_candidate(stale_id, 0).is_none());
    assert_eq!(prefs.weather_city, prior);
    searches.invalidate(); // disable
    assert!(searches.finish(next, vec![result.clone()]).is_none());
    let next = searches.begin(true, &mut start).unwrap().0;
    searches.finish(next, vec![result.clone()]).unwrap();
    searches.invalidate(); // notebook close
    assert!(searches.select_candidate(next, 0).is_none());
    assert_eq!(prefs.weather_city, prior);
    let next = searches.begin(true, &mut start).unwrap().0;
    searches.finish(next, vec![result.clone()]).unwrap();
    assert!(searches.select_candidate(next, 1).is_none());
    assert_eq!(searches.select_candidate(next, 0), Some(result.city));
    assert!(searches.select_candidate(next, 0).is_none());
    assert_eq!(transport_calls, 4);
}
