//! Consent, socket publication and candidate selection independent of the UI.
use crate::{
    ingress::OwnedSocket,
    prefs::{self, Feature, Prefs},
    weather::{CityCandidate, WeatherCity, WeatherKind},
};
use serde::Serialize;
use std::{fs, io, path::Path};
use u2ac_event_protocol::{
    features::{write_features_checked, HookFeatures},
    socket::parent_dir,
};

pub const PREFS_SAVE_ERROR: &str = "Không lưu được tùy chọn";
pub const HOOK_WRITE_ERROR: &str =
    "Không cập nhật được features.json; hãy kiểm tra cổng sự kiện và quyền thư mục socket";
pub const HOOK_REVOKE_ERROR: &str = "Không tắt được phân loại trong hook. Hãy sửa quyền thư mục socket hoặc thoát U2AC và xóa features.json";

#[derive(Debug, PartialEq, Eq)]
pub enum ConsentRequest {
    Apply,
    Confirm(u64),
    Pending,
}

#[derive(Default)]
pub struct Consent {
    generation: u64,
    pending: [Option<(u64, bool)>; 4],
}

impl Consent {
    pub fn request(&mut self, prefs: &Prefs, feature: Feature, enabled: bool) -> ConsentRequest {
        let pending = &mut self.pending[feature as usize];
        if !enabled {
            if let Some((_, valid)) = pending {
                *valid = false;
            }
            ConsentRequest::Apply
        } else if pending.is_some() {
            ConsentRequest::Pending
        } else if prefs.feature_consents.contains(feature) {
            ConsentRequest::Apply
        } else {
            self.generation += 1;
            *pending = Some((self.generation, true));
            ConsentRequest::Confirm(self.generation)
        }
    }

    pub fn finish(&mut self, feature: Feature, ticket: u64, accepted: bool) -> bool {
        let pending = &mut self.pending[feature as usize];
        if pending.is_some_and(|(id, _)| id == ticket) {
            let (_, valid) = pending.take().unwrap();
            accepted && valid
        } else {
            false
        }
    }
}

#[derive(Default)]
pub struct HookPublisher {
    bound: Option<OwnedSocket>,
    active: HookFeatures,
    closed: bool,
}

impl HookPublisher {
    pub fn bind(&mut self, socket: OwnedSocket) {
        if !self.closed {
            self.bound = Some(socket);
        }
    }

    fn path(&self) -> io::Result<&Path> {
        self.bound
            .as_ref()
            .ok_or(io::ErrorKind::NotConnected)?
            .checked_path()
    }

    pub fn active(&self) -> HookFeatures {
        self.active
    }

    pub fn publish(&mut self, flags: HookFeatures) -> io::Result<()> {
        write_features_checked(self.path()?, flags, || self.path().map(|_| ()))?;
        self.active = flags;
        Ok(())
    }

    pub fn remove(&mut self) -> io::Result<()> {
        self.active = HookFeatures::default();
        match fs::remove_file(parent_dir(self.path()?).join("features.json")) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }

    pub fn shutdown(&mut self) {
        let _ = self.remove();
        self.bound = None;
        self.closed = true;
    }

    pub fn commit(
        &mut self,
        prefs: &mut Prefs,
        next: Prefs,
        path: Option<&Path>,
        feature: Feature,
        enabled: bool,
    ) -> Result<(), &'static str> {
        let hook = matches!(feature, Feature::PromptTopics | Feature::ShellKinds);
        let save =
            || prefs::save(path.ok_or(PREFS_SAVE_ERROR)?, &next).map_err(|_| PREFS_SAVE_ERROR);
        if enabled {
            let previous = self.active();
            if hook {
                self.publish(next.hook_features())
                    .map_err(|_| HOOK_WRITE_ERROR)?;
            }
            if let Err(error) = save() {
                if hook && self.publish(previous).is_err() && self.remove().is_err() {
                    return Err(HOOK_REVOKE_ERROR);
                }
                return Err(error);
            }
            *prefs = next;
            Ok(())
        } else {
            let mut publication = Ok(());
            if hook && self.publish(next.hook_features()).is_err() {
                // A missing file is fail-closed. Don't publish a successful toggle if
                // removal failed or it also disabled the other opted-in hook feature.
                if self.bound.is_some() && self.remove().is_err() {
                    publication = Err(HOOK_REVOKE_ERROR);
                } else if next.hook_features() != HookFeatures::default() {
                    publication = Err(HOOK_WRITE_ERROR);
                }
            }
            let saved = save();
            *prefs = next; // Disable in memory even if writing preferences fails.
            publication.and(saved)
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct CitySearch {
    pub search_id: u64,
    pub candidates: Vec<CityCandidate>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct WeatherView {
    pub kind: Option<WeatherKind>,
    pub visible: bool,
}

#[derive(Default)]
pub struct CitySearches {
    generation: u64,
    current: Option<u64>,
    ready: Option<CitySearch>,
}

impl CitySearches {
    pub fn invalidate(&mut self) {
        self.current = None;
        self.ready = None;
    }

    pub fn begin<T>(&mut self, enabled: bool, start: impl FnOnce(u64) -> T) -> Option<(u64, T)> {
        self.invalidate();
        if !enabled {
            return None;
        }
        self.generation += 1;
        self.current = Some(self.generation);
        Some((self.generation, start(self.generation)))
    }

    pub fn is_current(&self, search_id: u64) -> bool {
        self.current == Some(search_id)
    }

    pub fn finish(&mut self, search_id: u64, candidates: Vec<CityCandidate>) -> Option<CitySearch> {
        if !self.is_current(search_id) {
            return None;
        }
        let result = CitySearch {
            search_id,
            candidates,
        };
        self.ready = Some(result.clone());
        Some(result)
    }

    pub fn candidate(&self, search_id: u64, index: usize) -> Option<&WeatherCity> {
        let ready = self
            .ready
            .as_ref()
            .filter(|ready| ready.search_id == search_id)?;
        Some(&ready.candidates.get(index)?.city)
    }

    pub fn select_candidate(&mut self, search_id: u64, index: usize) -> Option<WeatherCity> {
        let city = self.candidate(search_id, index)?.clone();
        self.invalidate();
        Some(city)
    }
}
