use crate::{set_click_through, Presentation};
use serde::Deserialize;
use std::{io::BufReader, os::unix::net::UnixListener, sync::Mutex};
use tauri::{AppHandle, Manager};
pub use u2ac_protocol::socket::bind;
use u2ac_protocol::{
    event::{validate, AgentEvent},
    socket::read_lines,
};

#[derive(Deserialize)]
#[serde(tag = "control", rename_all = "snake_case", deny_unknown_fields)]
enum Control {
    ClickThrough { value: bool },
}

pub fn serve(listener: UnixListener, app: AppHandle) {
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let app = app.clone();
        std::thread::spawn(move || {
            let _ = read_lines(BufReader::new(stream), |line| {
                if let Ok(Control::ClickThrough { value }) = serde_json::from_slice(line) {
                    let handle = app.clone();
                    let _ = app.run_on_main_thread(move || set_click_through(&handle, Some(value)));
                } else if let Ok(event) = serde_json::from_slice::<AgentEvent>(line) {
                    if validate(&event).is_ok() {
                        app.state::<Mutex<Presentation>>()
                            .lock()
                            .unwrap()
                            .update(&app, Some(&event));
                    }
                }
            });
        });
    }
}
