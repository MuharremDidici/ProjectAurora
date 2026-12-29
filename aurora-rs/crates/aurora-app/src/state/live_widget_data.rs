//! Pure safe Rust live world-clock, NOAA sunrise/sunset solar math, weekday localization,
//! agenda next-meeting derivation, and playback-aware spectrum helpers for `dock_projection`.

use aurora_widgets::{MeetingEntry, WorldClockEntry};
use chrono::{DateTime, Datelike, NaiveDate, Timelike, Utc, Weekday};

use super::widgets::WidgetsSlice;

/// Computes live DST-aware clocks for İstanbul, Londra, New York, and Tokyo from `utc_now`.
pub fn compute_live_world_clocks(utc_now: DateTime<Utc>) -> Vec<WorldClockEntry> {
    let year = utc_now.year();
    let london_off = if is_eu_dst(utc_now) { 1 } else { 0 };
    let ny_off = if is_us_dst(utc_now, year) { -4 } else { -5 };
    let zones = [
        ("İstanbul", 3_i32, "UTC+3"),
        (
            "Londra",
            london_off,
            if london_off == 1 { "UTC+1" } else { "UTC+0" },
        ),
        (
            "New York",
            ny_off,
            if ny_off == -4 { "UTC-4" } else { "UTC-5" },
        ),
        ("Tokyo", 9_i32, "UTC+9"),
    ];
    let utc_mins = (utc_now.hour() * 60 + utc_now.minute()) as i32;
    zones
        .into_iter()
        .map(|(city, off_h, label)| {
            let m = (utc_mins + off_h * 60).rem_euclid(1440);
            WorldClockEntry {
                city: city.into(),
                time_hhmm: format!("{:02}:{:02}", m / 60, m % 60),
                offset_label: label.into(),
            }
        })
        .collect()
}

fn nth_weekday_of_month(year: i32, month: u32, wd: Weekday, nth: u32) -> Option<u32> {
    let first = NaiveDate::from_ymd_opt(year, month, 1)?;
    let delta = (wd.num_days_from_monday() as i32 - first.weekday().num_days_from_monday() as i32)
        .rem_euclid(7) as u32;
    Some(1 + delta + (nth.saturating_sub(1)) * 7)
}

fn last_sunday_of_month(year: i32, month: u32) -> Option<u32> {
    let next_m = if month == 12 { 1 } else { month + 1 };
    let next_y = if month == 12 { year + 1 } else { year };
    let last_day = NaiveDate::from_ymd_opt(next_y, next_m, 1)?.pred_opt()?;
    let back = last_day.weekday().num_days_from_sunday();
    Some(last_day.day().saturating_sub(back))
}

fn is_eu_dst(utc: DateTime<Utc>) -> bool {
    let (y, m, d, h) = (utc.year(), utc.month(), utc.day(), utc.hour());
    if (4..=9).contains(&m) {
        return true;
    }
    if !(3..=10).contains(&m) {
        return false;
    }
    let Some(last_sun) = last_sunday_of_month(y, m) else {
        return false;
    };
    if m == 3 {
        d > last_sun || (d == last_sun && h >= 1)
    } else {
        d < last_sun || (d == last_sun && h < 1)
    }
}

fn is_us_dst(utc: DateTime<Utc>, year: i32) -> bool {
    let (m, d, h) = (utc.month(), utc.day(), utc.hour());
    if (4..=10).contains(&m) {
        return true;
    }
    if m == 3 {
        let Some(second_sun) = nth_weekday_of_month(year, 3, Weekday::Sun, 2) else {
            return false;
        };
        d > second_sun || (d == second_sun && h >= 7)
    } else if m == 11 {
        let Some(first_sun) = nth_weekday_of_month(year, 11, Weekday::Sun, 1) else {
            return false;
        };
        d < first_sun || (d == first_sun && h < 6)
    } else {
        false
    }
}

/// Computes sunrise and sunset minutes-of-day `(0..1440)` via the NOAA solar approximation.
pub fn compute_solar_times_min(
    lat: f64,
    lon: f64,
    day_of_year: u16,
    tz_offset_secs: i32,
) -> (u16, u16) {
    let safe_lat = if lat.is_finite() {
        lat.clamp(-65.0, 65.0)
    } else {
        41.01
    };
    let safe_lon = if lon.is_finite() {
        lon.clamp(-180.0, 180.0)
    } else {
        28.97
    };
    let n = f64::from(day_of_year.clamp(1, 366));
    let gamma = 2.0 * std::f64::consts::PI / 365.0 * (n - 1.0);
    let eqtime = 229.18
        * (0.000075 + 0.001868 * gamma.cos()
            - 0.032077 * gamma.sin()
            - 0.014615 * (2.0 * gamma).cos()
            - 0.040849 * (2.0 * gamma).sin());
    let decl = 0.006918 - 0.399912 * gamma.cos() + 0.070257 * gamma.sin()
        - 0.006758 * (2.0 * gamma).cos()
        + 0.000907 * (2.0 * gamma).sin()
        - 0.002697 * (3.0 * gamma).cos()
        + 0.00148 * (3.0 * gamma).sin();
    let lat_rad = safe_lat.to_radians();
    let zenith_rad = 90.833_f64.to_radians();
    let cos_ha = (zenith_rad.cos() / (lat_rad.cos() * decl.cos())) - (lat_rad.tan() * decl.tan());
    let ha_deg = cos_ha.clamp(-1.0, 1.0).acos().to_degrees();
    let tz_min = f64::from(tz_offset_secs) / 60.0;
    let solar_noon = 720.0 - 4.0 * safe_lon - eqtime + tz_min;
    let sunrise = (solar_noon - ha_deg * 4.0).round().clamp(0.0, 1439.0) as u16;
    let sunset = (solar_noon + ha_deg * 4.0).round().clamp(0.0, 1439.0) as u16;
    (sunrise, sunset)
}

pub fn turkish_weekday(wd: Weekday) -> &'static str {
    match wd {
        Weekday::Mon => "Pazartesi",
        Weekday::Tue => "Salı",
        Weekday::Wed => "Çarşamba",
        Weekday::Thu => "Perşembe",
        Weekday::Fri => "Cuma",
        Weekday::Sat => "Cumartesi",
        Weekday::Sun => "Pazar",
    }
}

pub fn english_weekday(wd: Weekday) -> &'static str {
    match wd {
        Weekday::Mon => "Monday",
        Weekday::Tue => "Tuesday",
        Weekday::Wed => "Wednesday",
        Weekday::Thu => "Thursday",
        Weekday::Fri => "Friday",
        Weekday::Sat => "Saturday",
        Weekday::Sun => "Sunday",
    }
}

pub fn days_in_year(year: i32) -> u16 {
    if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
        366
    } else {
        365
    }
}

/// Derives today's next agenda entry strictly from user-saved agenda notes (no fake meetings).
pub fn derive_next_meeting_from_agenda(
    widgets: &WidgetsSlice,
    today: NaiveDate,
) -> Option<MeetingEntry> {
    let today_key = today.format("%Y-%m-%d").to_string();
    let raw = widgets.agenda_notes.get(&today_key)?;
    let title = raw.lines().map(str::trim).find(|l| !l.is_empty())?;
    Some(MeetingEntry {
        title: title.to_string(),
        starts_in_mins: 0,
        time_label: "Bugün".into(),
    })
}

/// Calm flat spectrum when paused/muted; subtle deterministic bars scaled by volume while playing.
pub fn live_spectrum_bars(
    is_playing: bool,
    is_muted: bool,
    position_secs: u64,
    master_vol: u8,
) -> [f32; 8] {
    if !is_playing || is_muted || master_vol == 0 {
        return [0.12; 8];
    }
    let scale = (f32::from(master_vol) / 100.0).clamp(0.2, 1.0);
    let t = position_secs as f32;
    let mut out = [0.12; 8];
    for (i, slot) in out.iter_mut().enumerate() {
        let phase = t * (0.9 + i as f32 * 0.27) + i as f32 * 0.85;
        let wave = (phase.sin() * 0.5 + 0.5) * 0.72 + 0.16;
        *slot = (wave * scale).clamp(0.12, 0.96);
    }
    out
}

/// Returns a deterministic 8-hex-char short digest derived from the live unix timestamp.
pub fn live_short_hash(epoch_secs: i64) -> String {
    let mut x = (epoch_secs as u64) ^ 0x9E37_79B9_7F4A_7C15;
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    format!("{:08x}", ((x ^ (x >> 31)) & 0xFFFF_FFFF) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn world_clocks_compute_live_dst_offsets_and_solar_math_is_seasonal() {
        let winter = Utc.with_ymd_and_hms(2026, 12, 29, 9, 0, 0).unwrap();
        let wc = compute_live_world_clocks(winter);
        assert_eq!(wc.len(), 4);
        assert_eq!(wc[0].city, "İstanbul");
        assert_eq!(wc[0].time_hhmm, "12:00");
        assert_eq!(wc[1].city, "Londra");
        assert_eq!(wc[1].time_hhmm, "09:00");
        assert_eq!(wc[2].city, "New York");
        assert_eq!(wc[2].time_hhmm, "04:00");
        assert_eq!(wc[3].city, "Tokyo");
        assert_eq!(wc[3].time_hhmm, "18:00");

        let summer = Utc.with_ymd_and_hms(2026, 7, 15, 9, 0, 0).unwrap();
        let sc = compute_live_world_clocks(summer);
        assert_eq!(sc[1].offset_label, "UTC+1");
        assert_eq!(sc[1].time_hhmm, "10:00");
        assert_eq!(sc[2].offset_label, "UTC-4");
        assert_eq!(sc[2].time_hhmm, "05:00");

        // İstanbul (41.01 N, 28.97 E, UTC+3): summer day significantly longer than winter day
        let (sr_w, ss_w) = compute_solar_times_min(41.01, 28.97, 360, 3 * 3600);
        let (sr_s, ss_s) = compute_solar_times_min(41.01, 28.97, 172, 3 * 3600);
        assert!(ss_s - sr_s > ss_w - sr_w + 240);
        assert!(sr_w > 420 && sr_w < 540);
        assert!(ss_w > 1020 && ss_w < 1140);
        assert_eq!(days_in_year(2024), 366);
        assert_eq!(days_in_year(2026), 365);
    }

    #[test]
    fn spectrum_is_flat_when_paused_or_muted() {
        assert_eq!(live_spectrum_bars(false, false, 12, 80), [0.12; 8]);
        assert_eq!(live_spectrum_bars(true, true, 12, 80), [0.12; 8]);
        assert_ne!(live_spectrum_bars(true, false, 12, 80), [0.12; 8]);
    }
}
