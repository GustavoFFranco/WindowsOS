use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use windows::core::{HSTRING, PCWSTR, w};

pub(crate) const WM_WEATHER: u32 = WM_APP + 182;

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct Place {
    pub name: String,
    #[serde(default)]
    pub admin1: String,
    #[serde(default)]
    pub country: String,
    latitude: f64,
    longitude: f64,
}

#[derive(Deserialize)]
struct Geocoding {
    #[serde(default)]
    results: Vec<Place>,
}

#[derive(Clone)]
pub(crate) struct Forecast {
    pub now: String,
    pub days: Vec<String>,
    pub hours: Vec<String>,
    pub codes: Vec<u64>,
}

pub(crate) enum ResultData {
    Places(Vec<Place>),
    Forecast(Forecast),
    Unavailable,
}

fn get(host: PCWSTR, path: String) -> Option<serde_json::Value> {
    let path = HSTRING::from(path);
    let (status, bytes) = crate::usage::http_get(host, PCWSTR(path.as_ptr()), "Accept: application/json\r\n")?;
    if status != 200 || bytes.len() > 128_000 {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

fn find(city: &str) -> Option<Vec<Place>> {
    let mut query = String::new();
    use std::fmt::Write;
    for byte in city.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.') {
            query.push(char::from(byte));
        } else {
            let _ = write!(&mut query, "%{byte:02X}");
        }
    }
    let json =
        get(w!("geocoding-api.open-meteo.com"), format!("/v1/search?name={query}&count=5&language=pt&format=json"))?;
    let response: Geocoding = serde_json::from_value(json).ok()?;
    Some(response.results.into_iter().take(5).collect())
}

fn forecast(place: &Place) -> Option<Forecast> {
    if !(-90.0..=90.0).contains(&place.latitude) || !(-180.0..=180.0).contains(&place.longitude) {
        return None;
    }
    let json = get(
        w!("api.open-meteo.com"),
        format!(
            "/v1/forecast?latitude={:.4}&longitude={:.4}&current=temperature_2m,weather_code&hourly=temperature_2m,weather_code&daily=temperature_2m_min,temperature_2m_max,precipitation_probability_max&timezone=auto&forecast_days=7",
            place.latitude, place.longitude
        ),
    )?;
    let current = &json["current"];
    let condition = match current["weather_code"].as_u64()? {
        0 => "Céu limpo",
        1..=3 => "Nuvens",
        45 | 48 => "Neblina",
        51..=67 | 80..=82 => "Chuva",
        71..=77 | 85 | 86 => "Neve",
        95..=99 => "Trovoadas",
        _ => "Tempo variável",
    };
    let now = format!("{:.0} °C · {condition}", current["temperature_2m"].as_f64()?);
    let daily = &json["daily"];
    let days = daily["time"]
        .as_array()?
        .iter()
        .enumerate()
        .take(7)
        .filter_map(|(i, value)| {
            let date = value.as_str()?;
            let low = daily["temperature_2m_min"][i].as_f64()?;
            let high = daily["temperature_2m_max"][i].as_f64()?;
            let rain = daily["precipitation_probability_max"][i].as_u64();
            let date = format!("{}/{}", date.get(8..10)?, date.get(5..7)?);
            let rain = rain.map_or_else(String::new, |p| format!(" · Chuva {p}%"));
            Some(format!("{date}   {low:.0}–{high:.0} °C{rain}"))
        })
        .collect();
    let times = &json["hourly"];
    let current_time = current["time"].as_str().unwrap_or_default();
    let mut codes = vec![current["weather_code"].as_u64()?];
    let hours = times["time"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(i, t)| {
            let time = t.as_str()?;
            if time <= current_time {
                return None;
            }
            let temp = times["temperature_2m"][i].as_f64()?;
            let hour = time.get(11..13)?;
            codes.push(times["weather_code"][i].as_u64().unwrap_or(3));
            Some(format!("{hour}h {temp:.0}°"))
        })
        .take(5)
        .collect();
    Some(Forecast { now, days, hours, codes })
}

fn request(owner: HWND, read: impl FnOnce() -> ResultData + Send + 'static) -> std::sync::mpsc::Receiver<ResultData> {
    let (tx, rx) = std::sync::mpsc::channel();
    let owner = owner.0 as isize;
    std::thread::spawn(move || {
        if tx.send(read()).is_ok() {
            unsafe {
                let _ = PostMessageW(Some(HWND(owner as _)), WM_WEATHER, WPARAM(0), LPARAM(0));
            }
        }
    });
    rx
}

pub(crate) fn search(owner: HWND, city: String) -> std::sync::mpsc::Receiver<ResultData> {
    request(owner, move || find(&city).map_or(ResultData::Unavailable, ResultData::Places))
}

pub(crate) fn load(owner: HWND, place: Place) -> std::sync::mpsc::Receiver<ResultData> {
    request(owner, move || forecast(&place).map_or(ResultData::Unavailable, ResultData::Forecast))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires internet access to Open-Meteo"]
    fn queries_city_and_forecast() {
        let cities = find("São Paulo").expect("city response");
        let city = cities.iter().find(|p| p.name == "São Paulo" && p.country == "Brasil").expect("São Paulo");
        let forecast = forecast(city).expect("forecast response");
        assert!(forecast.now.contains("°C"));
        assert_eq!(forecast.days.len(), 7);
        assert_eq!(forecast.hours.len(), 5);
        assert_eq!(forecast.codes.len(), 6);
    }
}
