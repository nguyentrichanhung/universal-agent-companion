use serde::{Deserialize, Deserializer, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

const INTERVAL: u64 = 1_800_000;
const MAX_AGE: u64 = 10_800_000;
const MAX_RESPONSE: usize = 64 * 1024;
static NEXT_TICKET: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WeatherKind {
    Sunny,
    Cloudy,
    Rain,
    Snow,
    Thunder,
    Fog,
    Hot,
    Cold,
    Wind,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WeatherCity {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
}
impl WeatherCity {
    pub fn new(name: String, latitude: f64, longitude: f64) -> Option<Self> {
        if name.trim().is_empty()
            || name.chars().count() > 100
            || name.chars().any(char::is_control)
            || !latitude.is_finite()
            || !longitude.is_finite()
            || !(-90.0..=90.0).contains(&latitude)
            || !(-180.0..=180.0).contains(&longitude)
        {
            return None;
        }
        Some(Self {
            name,
            latitude: (latitude * 100.).round() / 100.,
            longitude: (longitude * 100.).round() / 100.,
        })
    }
}
impl<'de> Deserialize<'de> for WeatherCity {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Fields {
            name: String,
            latitude: f64,
            longitude: f64,
        }
        let f = Fields::deserialize(deserializer)?;
        Self::new(f.name, f.latitude, f.longitude)
            .ok_or_else(|| serde::de::Error::custom("invalid city"))
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CityCandidate {
    pub city: WeatherCity,
    pub admin1: Option<String>,
    pub country: Option<String>,
}

pub fn classify_weather(code: u16, temperature_c: f64, wind_kmh: f64) -> Option<WeatherKind> {
    use WeatherKind::*;
    if !temperature_c.is_finite() || !wind_kmh.is_finite() {
        return None;
    }
    let kind = match code {
        0 | 1 => Sunny,
        2 | 3 => Cloudy,
        45 | 48 => Fog,
        51 | 53 | 55 | 56 | 57 | 61 | 63 | 65 | 66 | 67 | 80 | 81 | 82 => Rain,
        71 | 73 | 75 | 77 | 85 | 86 => Snow,
        95 | 96 | 99 => Thunder,
        _ => return None,
    };
    if matches!(kind, Sunny | Cloudy) {
        if temperature_c >= 30. {
            return Some(Hot);
        }
        if temperature_c <= 0. {
            return Some(Cold);
        }
        if wind_kmh >= 39. {
            return Some(Wind);
        }
    }
    Some(kind)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WeatherError;
impl std::fmt::Display for WeatherError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("weather request failed")
    }
}
impl std::error::Error for WeatherError {}

fn geocode_url(name: &str) -> reqwest::Url {
    let mut url =
        reqwest::Url::parse("https://geocoding-api.open-meteo.com/v1/search").expect("static URL");
    url.query_pairs_mut()
        .append_pair("name", name)
        .append_pair("count", "5")
        .append_pair("language", "vi");
    url
}
fn forecast_url(city: &WeatherCity) -> reqwest::Url {
    let mut url =
        reqwest::Url::parse("https://api.open-meteo.com/v1/forecast").expect("static URL");
    url.query_pairs_mut()
        .append_pair("latitude", &format!("{:.2}", city.latitude))
        .append_pair("longitude", &format!("{:.2}", city.longitude))
        .append_pair("current", "weather_code,temperature_2m,wind_speed_10m");
    url
}
pub struct WeatherClient {
    client: reqwest::Client,
}
impl WeatherClient {
    pub fn new(version: &str) -> Result<Self, WeatherError> {
        let client = reqwest::Client::builder()
            .https_only(true)
            .timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .user_agent(format!("u2ac/{version}"))
            .build()
            .map_err(|_| WeatherError)?;
        Ok(Self { client })
    }
    async fn get<T: serde::de::DeserializeOwned>(
        &self,
        url: reqwest::Url,
    ) -> Result<T, WeatherError> {
        let mut response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|_| WeatherError)?
            .error_for_status()
            .map_err(|_| WeatherError)?;
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| WeatherError)? {
            if chunk.len() > MAX_RESPONSE - bytes.len() {
                return Err(WeatherError);
            }
            bytes.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&bytes).map_err(|_| WeatherError)
    }
    pub async fn geocode(&self, name: &str) -> Result<Vec<CityCandidate>, WeatherError> {
        WeatherCity::new(name.to_owned(), 0., 0.).ok_or(WeatherError)?;
        #[derive(Deserialize)]
        struct Reply {
            #[serde(default)]
            results: Vec<Entry>,
        }
        #[derive(Deserialize)]
        struct Entry {
            name: String,
            latitude: f64,
            longitude: f64,
            admin1: Option<String>,
            country: Option<String>,
        }
        let reply: Reply = self.get(geocode_url(name)).await?;
        Ok(reply
            .results
            .into_iter()
            .take(5)
            .filter_map(|e| {
                Some(CityCandidate {
                    city: WeatherCity::new(e.name, e.latitude, e.longitude)?,
                    admin1: e.admin1,
                    country: e.country,
                })
            })
            .collect())
    }
    pub async fn forecast(&self, city: &WeatherCity) -> Result<WeatherKind, WeatherError> {
        let city = WeatherCity::new(city.name.clone(), city.latitude, city.longitude)
            .ok_or(WeatherError)?;
        #[derive(Deserialize)]
        struct Reply {
            current: Current,
        }
        #[derive(Deserialize)]
        struct Current {
            weather_code: u16,
            temperature_2m: f64,
            wind_speed_10m: f64,
        }
        let c: Reply = self.get(forecast_url(&city)).await?;
        classify_weather(
            c.current.weather_code,
            c.current.temperature_2m,
            c.current.wind_speed_10m,
        )
        .ok_or(WeatherError)
    }
}

#[derive(Default)]
pub struct WeatherPoll {
    enabled: bool,
    visible: bool,
    city: Option<WeatherCity>,
    in_flight: Option<u64>,
    last_start: Option<u64>,
    cached: Option<(u64, WeatherKind)>,
}
impl WeatherPoll {
    pub fn configure(&mut self, enabled: bool, visible: bool, city: Option<WeatherCity>) {
        let city = city.and_then(|c| WeatherCity::new(c.name, c.latitude, c.longitude));
        if !enabled || self.city != city {
            self.cached = None;
            self.last_start = None;
            self.in_flight = None;
        }
        if !visible {
            self.in_flight = None;
        }
        self.enabled = enabled;
        self.visible = visible;
        self.city = city;
    }
    pub fn begin(&mut self, now_ms: u64) -> Option<(u64, WeatherCity)> {
        if !self.enabled
            || !self.visible
            || self.in_flight.is_some()
            || self
                .last_start
                .is_some_and(|last| now_ms.saturating_sub(last) < INTERVAL)
        {
            return None;
        }
        let city = self.city.clone()?;
        let mut ticket = NEXT_TICKET.load(Ordering::Relaxed);
        loop {
            let next = ticket.checked_add(1)?;
            match NEXT_TICKET.compare_exchange_weak(
                ticket,
                next,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(actual) => ticket = actual,
            }
        }
        self.in_flight = Some(ticket);
        self.last_start = Some(now_ms);
        Some((ticket, city))
    }
    pub fn finish(&mut self, ticket: u64, now_ms: u64, result: Result<WeatherKind, WeatherError>) {
        if self.in_flight != Some(ticket) {
            return;
        }
        self.in_flight = None;
        if let Ok(kind) = result {
            self.cached = Some((now_ms, kind));
        }
    }
    pub fn current(&self, now_ms: u64) -> Option<WeatherKind> {
        self.cached
            .and_then(|(at, kind)| (now_ms.saturating_sub(at) < MAX_AGE).then_some(kind))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn open_meteo_request_fields() {
        let url = geocode_url("Hà Nội");
        assert_eq!(url.scheme(), "https");
        assert_eq!(url.host_str(), Some("geocoding-api.open-meteo.com"));
        assert_eq!(url.path(), "/v1/search");
        assert_eq!(
            url.query_pairs().collect::<Vec<_>>(),
            vec![
                ("name".into(), "Hà Nội".into()),
                ("count".into(), "5".into()),
                ("language".into(), "vi".into())
            ]
        );
        let url = forecast_url(&WeatherCity::new("A".into(), 21.0278, 105.8342).unwrap());
        assert_eq!(url.scheme(), "https");
        assert_eq!(url.host_str(), Some("api.open-meteo.com"));
        assert_eq!(url.path(), "/v1/forecast");
        assert_eq!(
            url.query_pairs().collect::<Vec<_>>(),
            vec![
                ("latitude".into(), "21.03".into()),
                ("longitude".into(), "105.83".into()),
                (
                    "current".into(),
                    "weather_code,temperature_2m,wind_speed_10m".into()
                )
            ]
        );
    }
}
