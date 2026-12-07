use u2ac_desktop::weather::{classify_weather, WeatherCity, WeatherKind::*, WeatherPoll};

fn city(name: &str) -> WeatherCity {
    WeatherCity::new(name.into(), 21.0278, 105.8342).unwrap()
}

#[test]
fn wmo_and_thresholds() {
    for (codes, kind) in [
        (&[0, 1][..], Sunny),
        (&[2, 3], Cloudy),
        (&[45, 48], Fog),
        (&[51, 53, 55, 56, 57, 61, 63, 65, 66, 67, 80, 81, 82], Rain),
        (&[71, 73, 75, 77, 85, 86], Snow),
        (&[95, 96, 99], Thunder),
    ] {
        for code in codes {
            assert_eq!(classify_weather(*code, 20., 10.), Some(kind));
        }
    }
    for (code, t, w, expected) in [
        (95, 34., 50., Some(Thunder)),
        (2, 30., 39., Some(Hot)),
        (2, 0., 39., Some(Cold)),
        (2, 29.99, 39., Some(Wind)),
        (2, 0.01, 38.99, Some(Cloudy)),
        (255, 30., 39., None),
    ] {
        assert_eq!(classify_weather(code, t, w), expected);
    }
    assert_eq!(classify_weather(0, f64::NAN, 0.), None);
}
#[test]
fn city_fields_and_rounding() {
    let c = city("Hà Nội");
    assert_eq!((c.latitude, c.longitude), (21.03, 105.83));
    assert!(WeatherCity::new("Hà Nội".into(), f64::NAN, 105.).is_none());
    for name in ["", "  ", "a\nb"] {
        assert!(WeatherCity::new(name.into(), 0., 0.).is_none());
    }
    assert!(WeatherCity::new("x".repeat(101), 0., 0.).is_none());
    assert!(WeatherCity::new("x".into(), 91., 0.).is_none());
    let c: WeatherCity =
        serde_json::from_str(r#"{"name":"Hà Nội","latitude":21.0278,"longitude":105.8342}"#)
            .unwrap();
    assert_eq!((c.latitude, c.longitude), (21.03, 105.83));
    assert!(
        serde_json::from_str::<WeatherCity>(r#"{"name":"","latitude":0,"longitude":0}"#).is_err()
    );
}
#[test]
fn poll_only_visible_and_enabled() {
    let mut p = WeatherPoll::default();
    let c = city("Hà Nội");
    p.configure(false, true, Some(c.clone()));
    assert!(p.begin(0).is_none());
    p.configure(true, false, Some(c.clone()));
    assert!(p.begin(0).is_none());
    p.configure(true, true, Some(c));
    let (t, _) = p.begin(0).unwrap();
    assert!(p.begin(0).is_none());
    p.finish(t, 0, Ok(Sunny));
    assert!(p.begin(1_799_999).is_none());
    let (t, _) = p.begin(1_800_000).unwrap();
    // A stale ticket is ignored without disturbing the active request.
    p.finish(t.wrapping_add(1), 1_800_000, Ok(Rain));
    assert!(p.begin(1_800_000).is_none());
    p.finish(t, 1_800_000, Err(Default::default()));
    assert_eq!(p.current(10_799_999), Some(Sunny));
    assert_eq!(p.current(10_800_000), None);
}
#[test]
fn stale_weather_completion_is_ignored() {
    for mode in 0..3 {
        let mut p = WeatherPoll::default();
        p.configure(true, true, Some(city("A")));
        let (t, _) = p.begin(0).unwrap();
        match mode {
            0 => p.configure(true, true, Some(city("B"))),
            1 => p.configure(true, false, Some(city("A"))),
            _ => p.configure(false, true, Some(city("A"))),
        };
        p.finish(t, 1, Ok(Rain));
        assert_eq!(p.current(1), None);
    }
}

#[test]
fn hide_keeps_cache_and_cadence_and_tickets_are_unique() {
    let mut p = WeatherPoll::default();
    let c = city("A");
    p.configure(true, true, Some(c.clone()));
    let (a, _) = p.begin(0).unwrap();
    p.finish(a, 0, Ok(Sunny));
    let (b, _) = p.begin(1_800_000).unwrap();
    p.configure(true, false, Some(c.clone()));
    assert_eq!(p.current(1_800_001), Some(Sunny));
    p.finish(b, 1_800_001, Ok(Rain));
    p.configure(true, true, Some(c.clone()));
    assert!(p.begin(1_800_001).is_none());
    assert_eq!(p.current(1_800_001), Some(Sunny));
    let (d, _) = p.begin(3_600_000).unwrap();
    assert_ne!(a, b);
    assert_ne!(b, d);
    p.configure(false, true, Some(c));
    assert_eq!(p.current(3_600_000), None);
}
