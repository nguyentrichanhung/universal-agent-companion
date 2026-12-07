#[derive(Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IdleSample {
    Throttled,
    Unknown,
    Millis(u64),
}

#[derive(Default)]
pub struct IdleProbe {
    last_probe_ms: Option<u64>,
}

impl IdleProbe {
    pub fn sample(
        &mut self,
        now_ms: u64,
        visible: bool,
        query: impl FnOnce() -> Option<u64>,
    ) -> IdleSample {
        if !visible {
            return IdleSample::Unknown;
        }
        if self
            .last_probe_ms
            .is_some_and(|last| now_ms.saturating_sub(last) < 10_000)
        {
            return IdleSample::Throttled;
        }
        self.last_probe_ms = Some(now_ms);
        query().map_or(IdleSample::Unknown, IdleSample::Millis)
    }
}

#[cfg(any(target_os = "macos", test))]
fn seconds_to_ms(seconds: f64) -> Option<u64> {
    let ms = seconds * 1000.0;
    (seconds.is_finite() && seconds >= 0.0 && ms < u64::MAX as f64).then_some(ms as u64)
}

/// Call from the native UI thread; no sample is retained by this function.
#[cfg(target_os = "linux")]
pub fn platform_idle_ms(main: &tauri::WebviewWindow) -> Option<u64> {
    use gtk::prelude::*;
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    main.with_webview(move |view| {
        let display = view.inner().display();
        let result = if is_x11_display_type(display.type_().name()) {
            x11_idle_ms(display.name().as_str())
        } else {
            None
        };
        let _ = tx.send(result);
    })
    .ok()?;
    rx.try_recv().ok().flatten()
}

#[cfg(target_os = "linux")]
fn is_x11_display_type(name: &str) -> bool {
    name == "GdkX11Display"
}

#[cfg(target_os = "linux")]
fn x11_idle_ms(display_name: &str) -> Option<u64> {
    use std::ffi::{c_char, c_int, c_ulong, c_void, CString};

    #[repr(C)]
    struct ScreenSaverInfo {
        window: c_ulong,
        state: c_int,
        kind: c_int,
        til_or_since: c_ulong,
        idle: c_ulong,
        event_mask: c_ulong,
    }
    struct Library(*mut c_void);
    impl Drop for Library {
        fn drop(&mut self) {
            unsafe {
                libc::dlclose(self.0);
            }
        }
    }
    unsafe fn open(name: &std::ffi::CStr) -> Option<Library> {
        let handle = libc::dlopen(name.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL);
        (!handle.is_null()).then(|| Library(handle))
    }
    macro_rules! symbol {
        ($lib:expr, $name:literal, $ty:ty) => {{
            let ptr = unsafe { libc::dlsym($lib.0, concat!($name, "\0").as_ptr().cast()) };
            if ptr.is_null() {
                return None;
            }
            unsafe { std::mem::transmute::<*mut c_void, $ty>(ptr) }
        }};
    }
    let name = CString::new(display_name).ok()?;
    let x11 = unsafe { open(c"libX11.so.6")? };
    let xss = unsafe { open(c"libXss.so.1")? };
    let open_display = symbol!(
        x11,
        "XOpenDisplay",
        unsafe extern "C" fn(*const c_char) -> *mut c_void
    );
    let close = symbol!(
        x11,
        "XCloseDisplay",
        unsafe extern "C" fn(*mut c_void) -> c_int
    );
    let root = symbol!(
        x11,
        "XDefaultRootWindow",
        unsafe extern "C" fn(*mut c_void) -> c_ulong
    );
    let free = symbol!(x11, "XFree", unsafe extern "C" fn(*mut c_void) -> c_int);
    let extension = symbol!(
        xss,
        "XScreenSaverQueryExtension",
        unsafe extern "C" fn(*mut c_void, *mut c_int, *mut c_int) -> c_int
    );
    let alloc = symbol!(
        xss,
        "XScreenSaverAllocInfo",
        unsafe extern "C" fn() -> *mut ScreenSaverInfo
    );
    let query = symbol!(
        xss,
        "XScreenSaverQueryInfo",
        unsafe extern "C" fn(*mut c_void, c_ulong, *mut ScreenSaverInfo) -> c_int
    );
    unsafe {
        let display = open_display(name.as_ptr());
        if display.is_null() {
            return None;
        }
        let mut event = 0;
        let mut error = 0;
        let result = if extension(display, &mut event, &mut error) != 0 {
            let info = alloc();
            if info.is_null() {
                None
            } else {
                let result = if query(display, root(display), info) != 0 {
                    Some((*info).idle as u64)
                } else {
                    None
                };
                free(info.cast());
                result
            }
        } else {
            None
        };
        close(display);
        result
    }
}

#[cfg(target_os = "macos")]
pub fn platform_idle_ms(_main: &tauri::WebviewWindow) -> Option<u64> {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(state_id: i32, event_type: u32) -> f64;
    }
    seconds_to_ms(unsafe { CGEventSourceSecondsSinceLastEventType(0, u32::MAX) })
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn platform_idle_ms(_main: &tauri::WebviewWindow) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_limits_calls_and_keeps_no_result() {
        let mut probe = IdleProbe::default();
        assert_eq!(
            probe.sample(0, false, || panic!("hidden")),
            IdleSample::Unknown
        );
        assert_eq!(
            probe.sample(60, true, || Some(180_000)),
            IdleSample::Millis(180_000)
        );
        // The renderer's starts were 10s apart, but the second IPC arrived faster.
        assert_eq!(
            probe.sample(10_020, true, || panic!("too soon")),
            IdleSample::Throttled
        );
        assert_eq!(probe.sample(10_060, true, || None), IdleSample::Unknown);
        assert_eq!(
            probe.sample(10_061, true, || panic!("failed probes also throttle")),
            IdleSample::Throttled
        );
        assert_eq!(
            probe.sample(20_060, true, || Some(7)),
            IdleSample::Millis(7)
        );
    }

    #[test]
    fn unsupported_or_nonfinite_is_none() {
        assert_eq!(seconds_to_ms(-1.0), None);
        assert_eq!(seconds_to_ms(f64::NAN), None);
        assert_eq!(seconds_to_ms(f64::INFINITY), None);
        assert_eq!(seconds_to_ms(1.25), Some(1250));
        #[cfg(target_os = "linux")]
        assert!(!is_x11_display_type("GdkWaylandDisplay"));
        #[cfg(target_os = "linux")]
        assert!(is_x11_display_type("GdkX11Display"));
    }
}
