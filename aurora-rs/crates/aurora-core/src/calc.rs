use std::time::{SystemTime, UNIX_EPOCH};

/// Smart Tidy ("Derli") category classification for unpinned Dock apps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TidyCategory {
    Dev,
    Web,
    Comm,
    Media,
    App,
}

impl TidyCategory {
    pub fn id(self) -> &'static str {
        match self {
            Self::Dev => "dev",
            Self::Web => "web",
            Self::Comm => "comm",
            Self::Media => "media",
            Self::App => "app",
        }
    }

    pub fn label_tr(self) -> &'static str {
        match self {
            Self::Dev => "Geliştirme",
            Self::Web => "Web",
            Self::Comm => "İletişim",
            Self::Media => "Medya",
            Self::App => "Uygulama",
        }
    }
}

pub fn classify_tidy_category(process_or_name: &str) -> TidyCategory {
    let s = process_or_name.to_ascii_lowercase();
    if [
        "code",
        "antigravity",
        "cursor",
        "studio",
        "devenv",
        "rider",
        "idea",
        "pycharm",
        "terminal",
        "windowsterminal",
        "pwsh",
        "powershell",
        "cmd",
        "git",
        "docker",
        "postman",
        "insomnia",
        "dbeaver",
        "ssms",
        "wsl",
        "cargo",
        "rust",
    ]
    .iter()
    .any(|k| s.contains(k))
    {
        return TidyCategory::Dev;
    }
    if [
        "chrome", "msedge", "edge", "firefox", "opera", "brave", "vivaldi", "arc", "zen",
    ]
    .iter()
    .any(|k| s.contains(k))
    {
        return TidyCategory::Web;
    }
    if [
        "whatsapp",
        "teams",
        "discord",
        "slack",
        "telegram",
        "zoom",
        "outlook",
        "thunderbird",
        "skype",
        "signal",
    ]
    .iter()
    .any(|k| s.contains(k))
    {
        return TidyCategory::Comm;
    }
    if [
        "spotify",
        "vlc",
        "mpv",
        "obs",
        "audacity",
        "premiere",
        "photoshop",
        "figma",
        "blender",
        "steam",
        "epic",
    ]
    .iter()
    .any(|k| s.contains(k))
    {
        return TidyCategory::Media;
    }
    TidyCategory::App
}

/// Classification of a parsed OmniSearch instant result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OmniQueryKind {
    Math,
    Percentage,
    Unit,
    Currency,
    Timezone,
    WebShortcut,
    QuickCommand,
}

/// Structured OmniSearch parse output consumed by both `evaluate_omni_expression` and `ShellState`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmniParsedResult {
    pub kind: OmniQueryKind,
    pub primary_value: String,
    pub display_title: String,
    pub subtitle: String,
    pub badge: &'static str,
    pub is_copy_value: bool,
}

/// Reference currency rates (relative to TRY and USD) used when live market rates are unavailable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurrencyRates {
    pub usd_try: f64,
    pub eur_try: f64,
    pub gbp_try: f64,
    pub chf_try: f64,
    pub jpy_try: f64,
    pub cad_try: f64,
    pub aud_try: f64,
    pub btc_usd: f64,
    pub eth_usd: f64,
}

impl Default for CurrencyRates {
    fn default() -> Self {
        Self {
            usd_try: 35.0,
            eur_try: 38.0,
            gbp_try: 44.5,
            chf_try: 39.5,
            jpy_try: 0.23,
            cad_try: 25.0,
            aud_try: 22.8,
            btc_usd: 90_000.0,
            eth_usd: 3_200.0,
        }
    }
}

/// Safe OmniSearch parser supporting math, percentages, unit conversions, currency expressions,
/// world-clock timezone queries (`saat tokyo/london/newyork`), web shortcuts (`g/yt/gh <q>`),
/// and quick shell commands (`> lock`, `> sleep`, `> odak`, `> tema`, `> zamanlayici 15`).
pub fn parse_omni_query(input: &str) -> Option<OmniParsedResult> {
    let unix_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    parse_omni_query_with_context(input, &CurrencyRates::default(), unix_secs)
}

/// Deterministic variant of `parse_omni_query` accepting explicit currency rates and UTC epoch seconds.
pub fn parse_omni_query_with_context(
    input: &str,
    rates: &CurrencyRates,
    unix_secs: u64,
) -> Option<OmniParsedResult> {
    let trimmed = input.trim();
    if trimmed.len() < 2 {
        return None;
    }

    if let Some(cmd) = try_quick_command(trimmed) {
        return Some(cmd);
    }

    if let Some(web) = try_web_shortcut(trimmed) {
        return Some(web);
    }

    if let Some(tz) = try_timezone_query_at(trimmed, unix_secs) {
        return Some(tz);
    }

    let expr_trimmed = trimmed.strip_prefix('=').map(str::trim).unwrap_or(trimmed);
    if expr_trimmed.len() < 2 {
        return None;
    }

    if let Some(pct) = try_percentage_expression(expr_trimmed) {
        return Some(pct);
    }

    if let Some(unit) = try_unit_conversion_parsed(expr_trimmed) {
        return Some(unit);
    }

    if let Some(curr) = try_currency_conversion(expr_trimmed, rates) {
        return Some(curr);
    }

    evaluate_math_parsed(expr_trimmed)
}

/// Safe recursive-descent math, unit, currency, timezone, web-shortcut, and quick-command evaluator.
pub fn evaluate_omni_expression(input: &str) -> Option<(String, String)> {
    let parsed = parse_omni_query(input)?;
    Some((parsed.primary_value, parsed.subtitle))
}

/// Deterministic timezone query helper for tests and callers (`saat tokyo`, `saat london`, `saat newyork`).
pub fn evaluate_timezone_query_at(input: &str, unix_secs: u64) -> Option<(String, String)> {
    let parsed = try_timezone_query_at(input.trim(), unix_secs)?;
    Some((parsed.primary_value, parsed.subtitle))
}

fn evaluate_math_parsed(trimmed: &str) -> Option<OmniParsedResult> {
    if !trimmed
        .chars()
        .any(|c| matches!(c, '+' | '-' | '*' | '/' | '^' | '%'))
    {
        return None;
    }
    if trimmed.chars().any(|c| c.is_alphabetic()) {
        return None;
    }

    let val = parse_math_expr(trimmed)?;
    if !val.is_finite() {
        return None;
    }
    let formatted = format_number(val, 4);
    Some(OmniParsedResult {
        kind: OmniQueryKind::Math,
        primary_value: formatted.clone(),
        display_title: formatted,
        subtitle: format!("Hesaplama: {trimmed}"),
        badge: "HESAP",
        is_copy_value: true,
    })
}

fn format_number(val: f64, decimals: usize) -> String {
    if !val.is_finite() {
        return "0".into();
    }
    let rounded = val.round();
    if (val - rounded).abs() < 1e-9 && rounded.abs() < 1e15 {
        return format!("{}", rounded as i64);
    }
    let s = format!("{val:.decimals$}");
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" || trimmed.is_empty() {
        "0".into()
    } else {
        trimmed.to_string()
    }
}

fn try_quick_command(input: &str) -> Option<OmniParsedResult> {
    let rest = input.strip_prefix('>')?.trim();
    if rest.is_empty() {
        return None;
    }
    let mut parts = rest.split_whitespace();
    let cmd_raw = parts.next()?;
    let cmd = normalize_tr(cmd_raw);
    let arg_str: String = parts.collect::<Vec<_>>().join(" ");

    let (action, title, subtitle) = match cmd.as_str() {
        "lock" | "kilitle" | "kilit" => (
            "aurora:lock".to_string(),
            "Ekranı Kilitle".to_string(),
            "Hızlı Komut: Windows oturumunu kilitle".to_string(),
        ),
        "sleep" | "uyku" | "uyut" => (
            "aurora:sleep".to_string(),
            "Uyku Modu".to_string(),
            "Hızlı Komut: Bilgisayarı uyku moduna al".to_string(),
        ),
        "odak" | "focus" => (
            "aurora:focus".to_string(),
            "Odak Modu".to_string(),
            "Hızlı Komut: Odak modunu aç/kapat".to_string(),
        ),
        "tema" | "theme" => {
            if arg_str.is_empty() {
                (
                    "aurora:theme".to_string(),
                    "Tema Değiştir".to_string(),
                    "Hızlı Komut: Sonraki Aurora temasını uygula".to_string(),
                )
            } else {
                (
                    format!("aurora:theme:{arg_str}"),
                    format!("Tema Uygula: {arg_str}"),
                    format!("Hızlı Komut: '{arg_str}' temasını uygula"),
                )
            }
        }
        "zamanlayici" | "timer" => {
            let mins = arg_str
                .split_whitespace()
                .next()
                .and_then(|n| n.parse::<u32>().ok())
                .unwrap_or(25)
                .clamp(1, 240);
            (
                format!("aurora:timer:{mins}"),
                format!("{mins} Dakikalık Zamanlayıcı"),
                format!("Hızlı Komut: {mins} dk odak/geri sayım sayacı başlat"),
            )
        }
        _ => (
            format!("cmdrun:{rest}"),
            format!("Komut Çalıştır: {rest}"),
            "PowerShell üzerinden yürütülür".to_string(),
        ),
    };

    Some(OmniParsedResult {
        kind: OmniQueryKind::QuickCommand,
        primary_value: action,
        display_title: title,
        subtitle,
        badge: "KOMUT",
        is_copy_value: false,
    })
}

fn try_web_shortcut(input: &str) -> Option<OmniParsedResult> {
    let mut chars = input.char_indices();
    let split_idx = loop {
        match chars.next() {
            Some((idx, c)) if c.is_whitespace() => break Some(idx),
            Some(_) => {}
            None => break None,
        }
    }?;
    let prefix = input.get(..split_idx)?.to_ascii_lowercase();
    let query = input.get(split_idx..)?.trim();
    if query.is_empty() {
        return None;
    }

    let encoded = url_encode(query);
    let (url, title, subtitle) = match prefix.as_str() {
        "g" | "google" => (
            format!("https://www.google.com/search?q={encoded}"),
            format!("Google'da Ara: {query}"),
            format!("Google Arama: {query}"),
        ),
        "yt" | "youtube" => (
            format!("https://www.youtube.com/results?search_query={encoded}"),
            format!("YouTube'da Ara: {query}"),
            format!("YouTube Arama: {query}"),
        ),
        "gh" | "github" => (
            format!("https://github.com/search?q={encoded}"),
            format!("GitHub'da Ara: {query}"),
            format!("GitHub Arama: {query}"),
        ),
        _ => return None,
    };

    Some(OmniParsedResult {
        kind: OmniQueryKind::WebShortcut,
        primary_value: url,
        display_title: title,
        subtitle,
        badge: "WEB",
        is_copy_value: false,
    })
}

fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            b' ' => out.push('+'),
            other => {
                use std::fmt::Write;
                let _ = write!(out, "%{other:02X}");
            }
        }
    }
    out
}

fn try_timezone_query_at(input: &str, unix_secs: u64) -> Option<OmniParsedResult> {
    let norm = normalize_tr(input);
    let tokens: Vec<&str> = norm.split_whitespace().collect();
    if tokens.len() < 2 {
        return None;
    }

    let city_raw = if matches!(tokens[0], "saat" | "time" | "tz") {
        tokens[1..].join("")
    } else if matches!(tokens[tokens.len() - 1], "saat" | "saati" | "time") {
        tokens[..tokens.len() - 1].join("")
    } else {
        return None;
    };

    let (city_name, tz_abbr, offset_mins) = lookup_city_timezone_at(&city_raw, unix_secs)?;
    let utc_mins = (unix_secs / 60) as i64;
    let local_mins = (utc_mins + offset_mins).rem_euclid(1440);
    let hh = local_mins / 60;
    let mm = local_mins % 60;
    let time_str = format!("{hh:02}:{mm:02}");
    let offset_lbl = format_utc_offset(offset_mins);

    Some(OmniParsedResult {
        kind: OmniQueryKind::Timezone,
        primary_value: time_str.clone(),
        display_title: format!("{city_name} • {time_str}"),
        subtitle: format!("{city_name} ({tz_abbr}, {offset_lbl})"),
        badge: "SAAT",
        is_copy_value: true,
    })
}

fn format_utc_offset(offset_mins: i64) -> String {
    if offset_mins == 0 {
        return "UTC+0".into();
    }
    let sign = if offset_mins >= 0 { '+' } else { '-' };
    let abs = offset_mins.abs();
    let h = abs / 60;
    let m = abs % 60;
    if m == 0 {
        format!("UTC{sign}{h}")
    } else {
        format!("UTC{sign}{h}:{m:02}")
    }
}

#[derive(Clone, Copy)]
enum DstRule {
    None,
    Eu,
    Us,
    Au,
}

fn civil_from_unix_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

fn unix_days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m_i = m as i64;
    let doy = (153 * (m_i + if m > 2 { -3 } else { 9 }) + 2) / 5 + (d as i64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn nth_sunday_day(year: i64, month: u32, nth: u32) -> u32 {
    let first_wd = ((unix_days_from_civil(year, month, 1) + 4).rem_euclid(7)) as u32;
    let first_sun = 1 + ((7 - first_wd) % 7);
    first_sun + (nth.saturating_sub(1)) * 7
}

fn last_sunday_day(year: i64, month: u32) -> u32 {
    let next_year = if month == 12 { year + 1 } else { year };
    let next_month = if month == 12 { 1 } else { month + 1 };
    let last_day = (unix_days_from_civil(next_year, next_month, 1)
        - unix_days_from_civil(year, month, 1)) as u32;
    let last_wd = ((unix_days_from_civil(year, month, last_day) + 4).rem_euclid(7)) as u32;
    last_day - last_wd
}

fn is_dst_active(rule: DstRule, std_offset_mins: i64, unix_secs: u64) -> bool {
    if matches!(rule, DstRule::None) {
        return false;
    }
    let days = (unix_secs / 86_400) as i64;
    let (year, _, _) = civil_from_unix_days(days);
    let secs = unix_secs as i64;
    match rule {
        DstRule::None => false,
        DstRule::Eu => {
            let start = unix_days_from_civil(year, 3, last_sunday_day(year, 3)) * 86_400 + 3600;
            let end = unix_days_from_civil(year, 10, last_sunday_day(year, 10)) * 86_400 + 3600;
            secs >= start && secs < end
        }
        DstRule::Us => {
            let start = unix_days_from_civil(year, 3, nth_sunday_day(year, 3, 2)) * 86_400
                + 2 * 3600
                - std_offset_mins * 60;
            let end = unix_days_from_civil(year, 11, nth_sunday_day(year, 11, 1)) * 86_400
                + 2 * 3600
                - (std_offset_mins + 60) * 60;
            secs >= start && secs < end
        }
        DstRule::Au => {
            let end = unix_days_from_civil(year, 4, nth_sunday_day(year, 4, 1)) * 86_400 + 3 * 3600
                - (std_offset_mins + 60) * 60;
            let start = unix_days_from_civil(year, 10, nth_sunday_day(year, 10, 1)) * 86_400
                + 2 * 3600
                - std_offset_mins * 60;
            secs < end || secs >= start
        }
    }
}

fn lookup_city_timezone_at(
    compact_city: &str,
    unix_secs: u64,
) -> Option<(&'static str, &'static str, i64)> {
    let (city, std_abbr, dst_abbr, std_mins, rule) = match compact_city {
        "tokyo" => ("Tokyo", "JST", "JST", 9 * 60, DstRule::None),
        "london" | "londra" => ("Londra", "GMT", "BST", 0, DstRule::Eu),
        "newyork" | "nyc" | "ny" => ("New York", "EST", "EDT", -5 * 60, DstRule::Us),
        "istanbul" | "ankara" | "izmir" | "turkiye" | "turkey" => {
            ("İstanbul", "TRT", "TRT", 3 * 60, DstRule::None)
        }
        "berlin" | "munih" | "munich" | "frankfurt" => ("Berlin", "CET", "CEST", 60, DstRule::Eu),
        "paris" => ("Paris", "CET", "CEST", 60, DstRule::Eu),
        "amsterdam" => ("Amsterdam", "CET", "CEST", 60, DstRule::Eu),
        "roma" | "rome" | "milano" | "milan" => ("Roma", "CET", "CEST", 60, DstRule::Eu),
        "madrid" | "barcelona" => ("Madrid", "CET", "CEST", 60, DstRule::Eu),
        "zurich" | "zurih" | "geneva" | "cenevre" => ("Zürih", "CET", "CEST", 60, DstRule::Eu),
        "dubai" | "abudhabi" => ("Dubai", "GST", "GST", 4 * 60, DstRule::None),
        "seoul" | "seul" => ("Seul", "KST", "KST", 9 * 60, DstRule::None),
        "singapore" | "singapur" => ("Singapur", "SGT", "SGT", 8 * 60, DstRule::None),
        "beijing" | "pekin" | "shanghai" | "sanghay" => {
            ("Pekin", "CST", "CST", 8 * 60, DstRule::None)
        }
        "hongkong" | "hk" => ("Hong Kong", "HKT", "HKT", 8 * 60, DstRule::None),
        "sydney" | "sidney" | "melbourne" => ("Sidney", "AEST", "AEDT", 10 * 60, DstRule::Au),
        "losangeles" | "la" | "sanfrancisco" | "sf" | "seattle" => {
            ("Los Angeles", "PST", "PDT", -8 * 60, DstRule::Us)
        }
        "chicago" => ("Chicago", "CST", "CDT", -6 * 60, DstRule::Us),
        "toronto" | "montreal" => ("Toronto", "EST", "EDT", -5 * 60, DstRule::Us),
        "moscow" | "moskova" => ("Moskova", "MSK", "MSK", 3 * 60, DstRule::None),
        "mumbai" | "delhi" | "newdelhi" | "bangalore" => {
            ("Mumbai", "IST", "IST", 5 * 60 + 30, DstRule::None)
        }
        "cairo" | "kahire" => ("Kahire", "EET", "EET", 2 * 60, DstRule::None),
        "saopaulo" | "rio" => ("São Paulo", "BRT", "BRT", -3 * 60, DstRule::None),
        "utc" | "gmt" => ("UTC", "UTC", "UTC", 0, DstRule::None),
        _ => return None,
    };
    if is_dst_active(rule, std_mins, unix_secs) {
        Some((city, dst_abbr, std_mins + 60))
    } else {
        Some((city, std_abbr, std_mins))
    }
}

fn try_percentage_expression(input: &str) -> Option<OmniParsedResult> {
    let lower = normalize_tr(input);
    let tokens: Vec<&str> = lower.split_whitespace().collect();

    // Form 1: "<pct>% of <base>" | "<pct>% * <base>" | "<pct>% x <base>" | "<pct>% off <base>"
    // Also "<pct> % of <base>"
    let parsed = if tokens.len() == 3 && tokens[0].ends_with('%') {
        let pct_str = tokens[0].trim_end_matches('%');
        let pct = parse_f64_clean(pct_str)?;
        let base = parse_f64_clean(tokens[2])?;
        match tokens[1] {
            "of" | "*" | "x" => Some((pct / 100.0 * base, format!("{pct}% × {base}"))),
            "off" | "indirim" => Some((base * (1.0 - pct / 100.0), format!("{base} - %{pct}"))),
            "on" | "artis" => Some((base * (1.0 + pct / 100.0), format!("{base} + %{pct}"))),
            _ => None,
        }
    } else if tokens.len() == 4 && tokens[1] == "%" {
        let pct = parse_f64_clean(tokens[0])?;
        let base = parse_f64_clean(tokens[3])?;
        match tokens[2] {
            "of" | "*" | "x" => Some((pct / 100.0 * base, format!("{pct}% × {base}"))),
            "off" | "indirim" => Some((base * (1.0 - pct / 100.0), format!("{base} - %{pct}"))),
            "on" | "artis" => Some((base * (1.0 + pct / 100.0), format!("{base} + %{pct}"))),
            _ => None,
        }
    } else if tokens.len() == 3
        && tokens[0].starts_with('%')
        && matches!(tokens[1], "of" | "*" | "x")
    {
        // Form 2: "%18 of 4500"
        let pct = parse_f64_clean(tokens[0].trim_start_matches('%'))?;
        let base = parse_f64_clean(tokens[2])?;
        Some((pct / 100.0 * base, format!("%{pct} × {base}")))
    } else if tokens.len() == 2 && tokens[0].starts_with('%') {
        // Form 3: "%18 4500"
        let pct = parse_f64_clean(tokens[0].trim_start_matches('%'))?;
        let base = parse_f64_clean(tokens[1])?;
        Some((pct / 100.0 * base, format!("%{pct} × {base}")))
    } else if tokens.len() == 2 && tokens[1].starts_with('%') {
        // Form 4: "4500 %18"
        let base = parse_f64_clean(tokens[0])?;
        let pct = parse_f64_clean(tokens[1].trim_start_matches('%'))?;
        Some((pct / 100.0 * base, format!("%{pct} × {base}")))
    } else {
        None
    }?;

    if !parsed.0.is_finite() {
        return None;
    }
    let formatted = format_number(parsed.0, 4);
    Some(OmniParsedResult {
        kind: OmniQueryKind::Percentage,
        primary_value: formatted.clone(),
        display_title: formatted,
        subtitle: format!("Yüzde Hesap: {}", parsed.1),
        badge: "YÜZDE",
        is_copy_value: true,
    })
}

fn parse_f64_clean(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let (sign, unsigned) = if let Some(rest) = t.strip_prefix('-') {
        ("-", rest)
    } else if let Some(rest) = t.strip_prefix('+') {
        ("", rest)
    } else {
        ("", t)
    };
    if unsigned.is_empty() || !unsigned.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    if !unsigned
        .bytes()
        .all(|b| b.is_ascii_digit() || b == b'.' || b == b',')
    {
        return None;
    }

    let is_valid_thousand_groups = |parts: &[&str]| -> bool {
        !parts.is_empty()
            && !parts[0].is_empty()
            && parts[0].len() <= 3
            && parts[0].bytes().all(|b| b.is_ascii_digit())
            && parts[1..]
                .iter()
                .all(|g| g.len() == 3 && g.bytes().all(|b| b.is_ascii_digit()))
    };

    let has_dot = unsigned.contains('.');
    let has_comma = unsigned.contains(',');
    let normalized: String = match (has_dot, has_comma) {
        (false, false) => unsigned.to_string(),
        (true, false) => {
            let parts: Vec<&str> = unsigned.split('.').collect();
            if parts.len() > 2 {
                if is_valid_thousand_groups(&parts) {
                    parts.concat()
                } else {
                    return None;
                }
            } else {
                unsigned.to_string()
            }
        }
        (false, true) => {
            let parts: Vec<&str> = unsigned.split(',').collect();
            if parts.len() > 2 {
                if is_valid_thousand_groups(&parts) {
                    parts.concat()
                } else {
                    return None;
                }
            } else if parts[1].len() == 3
                && !parts[0].is_empty()
                && parts[0].len() <= 3
                && parts[0] != "0"
            {
                parts.concat()
            } else {
                format!("{}.{}", parts[0], parts[1])
            }
        }
        (true, true) => {
            let last_dot = unsigned.rfind('.');
            let last_comma = unsigned.rfind(',');
            if last_dot > last_comma {
                let (int_side, frac_side) = unsigned.rsplit_once('.')?;
                if frac_side.contains(',') {
                    return None;
                }
                let groups: Vec<&str> = int_side.split(',').collect();
                if groups.len() > 1 && !is_valid_thousand_groups(&groups) {
                    return None;
                }
                format!("{}.{}", groups.concat(), frac_side)
            } else {
                let (int_side, frac_side) = unsigned.rsplit_once(',')?;
                if frac_side.contains('.') {
                    return None;
                }
                let groups: Vec<&str> = int_side.split('.').collect();
                if groups.len() > 1 && !is_valid_thousand_groups(&groups) {
                    return None;
                }
                format!("{}.{}", groups.concat(), frac_side)
            }
        }
    };

    let full = if sign.is_empty() {
        normalized
    } else {
        format!("{sign}{normalized}")
    };
    let v: f64 = full.parse().ok()?;
    if v.is_finite() {
        Some(v)
    } else {
        None
    }
}

fn split_leading_number_and_unit(token: &str) -> Option<(f64, &str)> {
    let mut split_at = None;
    let mut seen_digit = false;
    for (idx, ch) in token.char_indices() {
        if ch.is_ascii_digit() {
            seen_digit = true;
        } else if (ch == '.' || ch == ',') || (idx == 0 && (ch == '-' || ch == '+')) {
            // valid part of leading number
        } else {
            split_at = Some(idx);
            break;
        }
    }
    if !seen_digit {
        return None;
    }
    let idx = split_at?;
    let num_part = token.get(..idx)?;
    let unit_part = token.get(idx..)?.trim();
    if unit_part.is_empty() {
        return None;
    }
    let val = parse_f64_clean(num_part)?;
    Some((val, unit_part))
}

fn parse_conversion_parts(input: &str) -> Option<(f64, String, String)> {
    let parts: Vec<&str> = input.split_whitespace().collect();
    match parts.as_slice() {
        [num_str, from, op, to]
            if matches!(
                op.to_ascii_lowercase().as_str(),
                "to" | "in" | "->" | "=>" | "="
            ) =>
        {
            let v = parse_f64_clean(num_str)?;
            Some((v, (*from).to_string(), (*to).to_string()))
        }
        [num_unit, op, to]
            if matches!(
                op.to_ascii_lowercase().as_str(),
                "to" | "in" | "->" | "=>" | "="
            ) =>
        {
            let (v, from) = split_leading_number_and_unit(num_unit)?;
            Some((v, from.to_string(), (*to).to_string()))
        }
        _ => None,
    }
}

fn try_unit_conversion_parsed(input: &str) -> Option<OmniParsedResult> {
    let (v, from_raw, to_raw) = parse_conversion_parts(input)?;
    let from = normalize_tr(&from_raw.replace('°', ""));
    let to = normalize_tr(&to_raw.replace('°', ""));

    let (res, unit_lbl) = convert_unit_value(v, &from, &to)?;
    if !res.is_finite() {
        return None;
    }
    let out = format_number(res, 2);
    let full = format!("{out} {unit_lbl}");
    Some(OmniParsedResult {
        kind: OmniQueryKind::Unit,
        primary_value: full.clone(),
        display_title: full,
        subtitle: format!("Birim Çeviri: {input}"),
        badge: "BİRİM",
        is_copy_value: true,
    })
}

fn convert_unit_value(v: f64, from: &str, to: &str) -> Option<(f64, &'static str)> {
    // Temperature
    let temp = match (from, to) {
        ("c" | "celsius" | "santigrat", "f" | "fahrenheit") => Some((v * 9.0 / 5.0 + 32.0, "°F")),
        ("f" | "fahrenheit", "c" | "celsius" | "santigrat") => Some(((v - 32.0) * 5.0 / 9.0, "°C")),
        ("c" | "celsius" | "santigrat", "k" | "kelvin") => Some((v + 273.15, "K")),
        ("k" | "kelvin", "c" | "celsius" | "santigrat") => Some((v - 273.15, "°C")),
        ("f" | "fahrenheit", "k" | "kelvin") => Some(((v - 32.0) * 5.0 / 9.0 + 273.15, "K")),
        ("k" | "kelvin", "f" | "fahrenheit") => Some(((v - 273.15) * 9.0 / 5.0 + 32.0, "°F")),
        _ => None,
    };
    if temp.is_some() {
        return temp;
    }

    // Data storage (preserving 1024 binary factors)
    let data_factor = |u: &str| -> Option<(f64, &'static str)> {
        match u {
            "b" | "byte" | "bytes" => Some((1.0, "B")),
            "kb" => Some((1024.0, "KB")),
            "mb" => Some((1024.0 * 1024.0, "MB")),
            "gb" => Some((1024.0 * 1024.0 * 1024.0, "GB")),
            "tb" => Some((1024.0 * 1024.0 * 1024.0 * 1024.0, "TB")),
            _ => None,
        }
    };
    if let (Some((f_in, _)), Some((f_out, lbl))) = (data_factor(from), data_factor(to)) {
        return Some((v * f_in / f_out, lbl));
    }

    // Length
    let length_factor = |u: &str| -> Option<(f64, &'static str)> {
        match u {
            "mm" => Some((0.001, "mm")),
            "cm" => Some((0.01, "cm")),
            "m" | "metre" | "meter" => Some((1.0, "m")),
            "km" => Some((1000.0, "km")),
            "in" | "inch" | "inc" => Some((0.0254, "inç")),
            "ft" | "feet" | "foot" => Some((0.3048, "ft")),
            "yd" | "yard" => Some((0.9144, "yd")),
            "mi" | "mil" | "mile" | "miles" => Some((1609.344, "mil")),
            _ => None,
        }
    };
    if let (Some((f_in, _)), Some((f_out, lbl))) = (length_factor(from), length_factor(to)) {
        return Some((v * f_in / f_out, lbl));
    }

    // Weight / Mass
    let weight_factor = |u: &str| -> Option<(f64, &'static str)> {
        match u {
            "mg" => Some((0.001, "mg")),
            "g" | "gr" | "gram" => Some((1.0, "g")),
            "kg" => Some((1000.0, "kg")),
            "ton" | "t" => Some((1_000_000.0, "ton")),
            "oz" | "ons" => Some((28.349523125, "oz")),
            "lb" | "lbs" => Some((453.59237, "lb")),
            _ => None,
        }
    };
    if let (Some((f_in, _)), Some((f_out, lbl))) = (weight_factor(from), weight_factor(to)) {
        return Some((v * f_in / f_out, lbl));
    }

    // Speed
    let speed_factor = |u: &str| -> Option<(f64, &'static str)> {
        match u {
            "kmh" | "km/h" | "kph" => Some((1.0, "km/h")),
            "mph" => Some((1.609344, "mph")),
            "ms" | "m/s" => Some((3.6, "m/s")),
            "knot" | "kn" | "kt" => Some((1.852, "knot")),
            _ => None,
        }
    };
    if let (Some((f_in, _)), Some((f_out, lbl))) = (speed_factor(from), speed_factor(to)) {
        return Some((v * f_in / f_out, lbl));
    }

    // Time duration
    let time_factor = |u: &str| -> Option<(f64, &'static str)> {
        match u {
            "sn" | "s" | "sec" | "saniye" => Some((1.0, "sn")),
            "dk" | "min" | "dakika" => Some((60.0, "dk")),
            "saat" | "h" | "hr" | "hour" | "hours" => Some((3600.0, "saat")),
            "gun" | "d" | "day" | "days" => Some((86_400.0, "gün")),
            _ => None,
        }
    };
    if let (Some((f_in, _)), Some((f_out, lbl))) = (time_factor(from), time_factor(to)) {
        return Some((v * f_in / f_out, lbl));
    }

    // Volume
    let vol_factor = |u: &str| -> Option<(f64, &'static str)> {
        match u {
            "ml" => Some((0.001, "ml")),
            "l" | "lt" | "litre" => Some((1.0, "L")),
            "gal" | "gallon" => Some((3.785411784, "gal")),
            _ => None,
        }
    };
    if let (Some((f_in, _)), Some((f_out, lbl))) = (vol_factor(from), vol_factor(to)) {
        return Some((v * f_in / f_out, lbl));
    }

    None
}

fn try_currency_conversion(input: &str, rates: &CurrencyRates) -> Option<OmniParsedResult> {
    let (amount, from_raw, to_raw) = parse_currency_parts(input)?;
    let (from_code, from_try) = currency_in_try(&from_raw, rates)?;
    let (to_code, to_try) = currency_in_try(&to_raw, rates)?;
    if to_try <= 0.0 || !from_try.is_finite() || !to_try.is_finite() {
        return None;
    }
    let converted = amount * from_try / to_try;
    if !converted.is_finite() {
        return None;
    }

    let decimals = if matches!(to_code, "BTC" | "ETH") {
        6
    } else {
        2
    };
    let val_str = if matches!(to_code, "BTC" | "ETH") {
        format_number(converted, decimals)
    } else {
        format!("{converted:.2}")
    };
    let out = format!("{val_str} {to_code}");
    let amount_str = format_number(amount, 2);

    Some(OmniParsedResult {
        kind: OmniQueryKind::Currency,
        primary_value: out.clone(),
        display_title: out,
        subtitle: format!("Döviz Çeviri: {amount_str} {from_code} → {to_code} (referans kur)"),
        badge: "DÖVİZ",
        is_copy_value: true,
    })
}

fn parse_currency_parts(input: &str) -> Option<(f64, String, String)> {
    // Explicit "A C1 to C2" or "AC1 to C2"
    if let Some((v, from, to)) = parse_conversion_parts(input) {
        let f_norm = normalize_currency_token(&from)?;
        let t_norm = normalize_currency_token(&to)?;
        return Some((v, f_norm.to_string(), t_norm.to_string()));
    }

    // Symbol-prefixed explicit conversion: "$100 to try", "€50 in usd", "₺1000 to eur"
    let parts: Vec<&str> = input.split_whitespace().collect();
    if parts.len() == 3
        && matches!(
            parts[1].to_ascii_lowercase().as_str(),
            "to" | "in" | "->" | "=>" | "="
        )
    {
        if let Some((v, sym)) = split_symbol_prefixed_currency(parts[0]) {
            let t_norm = normalize_currency_token(parts[2])?;
            return Some((v, sym.to_string(), t_norm.to_string()));
        }
    }

    // Shorthand single currency: "120 usd", "120usd", "$120", "€100", "1000 try"
    if parts.len() == 2 {
        if let (Some(v), Some(f_norm)) = (
            parse_f64_clean(parts[0]),
            normalize_currency_token(parts[1]),
        ) {
            let target = if f_norm == "TRY" { "USD" } else { "TRY" };
            return Some((v, f_norm.to_string(), target.to_string()));
        }
    } else if parts.len() == 1 {
        if let Some((v, sym)) = split_symbol_prefixed_currency(parts[0]) {
            let target = if sym == "TRY" { "USD" } else { "TRY" };
            return Some((v, sym.to_string(), target.to_string()));
        }
        if let Some((v, unit)) = split_leading_number_and_unit(parts[0]) {
            if let Some(f_norm) = normalize_currency_token(unit) {
                let target = if f_norm == "TRY" { "USD" } else { "TRY" };
                return Some((v, f_norm.to_string(), target.to_string()));
            }
        }
    }

    None
}

fn split_symbol_prefixed_currency(tok: &str) -> Option<(f64, &'static str)> {
    let mut chars = tok.chars();
    let first = chars.next()?;
    let code = match first {
        '$' => "USD",
        '€' => "EUR",
        '£' => "GBP",
        '₺' => "TRY",
        '¥' => "JPY",
        _ => return None,
    };
    let rest = tok.get(first.len_utf8()..)?;
    let v = parse_f64_clean(rest)?;
    Some((v, code))
}

fn normalize_currency_token(raw: &str) -> Option<&'static str> {
    let norm = normalize_tr(raw);
    match norm.as_str() {
        "usd" | "$" | "dolar" | "dollar" => Some("USD"),
        "eur" | "€" | "euro" | "avro" => Some("EUR"),
        "try" | "tl" | "₺" => Some("TRY"),
        "gbp" | "£" | "sterlin" | "pound" => Some("GBP"),
        "chf" | "frank" => Some("CHF"),
        "jpy" | "¥" | "yen" => Some("JPY"),
        "cad" => Some("CAD"),
        "aud" => Some("AUD"),
        "btc" | "bitcoin" => Some("BTC"),
        "eth" | "ethereum" => Some("ETH"),
        _ => None,
    }
}

fn currency_in_try(code: &str, rates: &CurrencyRates) -> Option<(&'static str, f64)> {
    match code {
        "TRY" => Some(("TRY", 1.0)),
        "USD" => Some(("USD", rates.usd_try)),
        "EUR" => Some(("EUR", rates.eur_try)),
        "GBP" => Some(("GBP", rates.gbp_try)),
        "CHF" => Some(("CHF", rates.chf_try)),
        "JPY" => Some(("JPY", rates.jpy_try)),
        "CAD" => Some(("CAD", rates.cad_try)),
        "AUD" => Some(("AUD", rates.aud_try)),
        "BTC" => Some(("BTC", rates.btc_usd * rates.usd_try)),
        "ETH" => Some(("ETH", rates.eth_usd * rates.usd_try)),
        _ => None,
    }
}

const MAX_EXPR_DEPTH: usize = 64;

fn skip_ws(s: &[char], p: &mut usize) {
    while s.get(*p).is_some_and(|c| c.is_whitespace()) {
        *p += 1;
    }
}

fn parse_math_expr(expr: &str) -> Option<f64> {
    let chars: Vec<char> = expr.chars().collect();
    if chars.iter().all(|c| c.is_whitespace()) {
        return None;
    }
    let mut pos = 0usize;
    let val = parse_add_sub(&chars, &mut pos, 0)?;
    skip_ws(&chars, &mut pos);
    if pos == chars.len() {
        Some(val)
    } else {
        None
    }
}

fn parse_add_sub(s: &[char], p: &mut usize, depth: usize) -> Option<f64> {
    if depth > MAX_EXPR_DEPTH {
        return None;
    }
    skip_ws(s, p);
    let mut lhs = parse_mul_div(s, p, depth + 1)?;
    loop {
        skip_ws(s, p);
        let Some(&op) = s.get(*p) else { break };
        match op {
            '+' => {
                *p += 1;
                lhs += parse_mul_div(s, p, depth + 1)?;
            }
            '-' => {
                *p += 1;
                lhs -= parse_mul_div(s, p, depth + 1)?;
            }
            _ => break,
        }
    }
    Some(lhs)
}

fn parse_mul_div(s: &[char], p: &mut usize, depth: usize) -> Option<f64> {
    if depth > MAX_EXPR_DEPTH {
        return None;
    }
    skip_ws(s, p);
    let mut lhs = parse_pow(s, p, depth + 1)?;
    loop {
        skip_ws(s, p);
        let Some(&op) = s.get(*p) else { break };
        match op {
            '*' => {
                *p += 1;
                lhs *= parse_pow(s, p, depth + 1)?;
            }
            '/' => {
                *p += 1;
                let rhs = parse_pow(s, p, depth + 1)?;
                if rhs.abs() < 1e-15 {
                    return None;
                }
                lhs /= rhs;
            }
            '%' => {
                *p += 1;
                skip_ws(s, p);
                let is_modulo = if let Some(&next) = s.get(*p) {
                    if next.is_ascii_digit() || next == '(' {
                        true
                    } else if next == '-' || next == '+' {
                        s.get(*p + 1).is_some_and(|&c| {
                            c.is_ascii_digit() || c == '(' || c == '.' || c == ','
                        })
                    } else {
                        false
                    }
                } else {
                    false
                };
                if is_modulo {
                    let rhs = parse_pow(s, p, depth + 1)?;
                    if rhs.abs() < 1e-15 {
                        return None;
                    }
                    lhs %= rhs;
                    continue;
                }
                lhs /= 100.0;
            }
            _ => break,
        }
    }
    Some(lhs)
}

fn parse_pow(s: &[char], p: &mut usize, depth: usize) -> Option<f64> {
    if depth > MAX_EXPR_DEPTH {
        return None;
    }
    skip_ws(s, p);
    let base = parse_unary(s, p, depth + 1)?;
    skip_ws(s, p);
    if s.get(*p) == Some(&'^') {
        *p += 1;
        let exp = parse_pow(s, p, depth + 1)?;
        Some(base.powf(exp))
    } else {
        Some(base)
    }
}

fn parse_unary(s: &[char], p: &mut usize, depth: usize) -> Option<f64> {
    if depth > MAX_EXPR_DEPTH {
        return None;
    }
    skip_ws(s, p);
    if s.get(*p) == Some(&'-') {
        *p += 1;
        return Some(-parse_unary(s, p, depth + 1)?);
    }
    if s.get(*p) == Some(&'+') {
        *p += 1;
        return parse_unary(s, p, depth + 1);
    }
    parse_primary(s, p, depth + 1)
}

fn parse_primary(s: &[char], p: &mut usize, depth: usize) -> Option<f64> {
    if depth > MAX_EXPR_DEPTH {
        return None;
    }
    skip_ws(s, p);
    let first = *s.get(*p)?;
    if first == '(' {
        *p += 1;
        let v = parse_add_sub(s, p, depth + 1)?;
        skip_ws(s, p);
        if s.get(*p) == Some(&')') {
            *p += 1;
            return Some(v);
        }
        return None;
    }
    let start = *p;
    while let Some(&c) = s.get(*p) {
        if c.is_ascii_digit() || c == '.' || c == ',' {
            *p += 1;
        } else {
            break;
        }
    }
    if *p == start {
        return None;
    }
    let slice = s.get(start..*p)?;
    let raw_num: String = slice.iter().collect();
    parse_f64_clean(&raw_num)
}

/// Turkish-aware case-insensitive fuzzy scoring for OmniSearch apps & files.
pub fn fuzzy_match_score(query: &str, haystack: &str, frecency_hits: u32) -> Option<i32> {
    let q = normalize_tr(query);
    if q.is_empty() {
        return Some(frecency_hits.min(500) as i32);
    }
    let h = normalize_tr(haystack);
    let mut score = if h == q {
        1000
    } else if h.starts_with(&q) {
        800
    } else if let Some(idx) = h.find(&q) {
        600 - (idx.min(120) as i32)
    } else {
        // Subsequence match
        let mut q_chars = q.chars().peekable();
        let mut matched = 0i32;
        for hc in h.chars() {
            if let Some(&qc) = q_chars.peek() {
                if hc == qc {
                    q_chars.next();
                    matched += 1;
                }
            }
        }
        if q_chars.peek().is_some() {
            return None;
        }
        250 + matched * 6
    };
    score += (frecency_hits.min(100) as i32) * 3;
    Some(score)
}

pub fn normalize_tr(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'İ' | 'I' | 'ı' => 'i',
            'Ğ' | 'ğ' => 'g',
            'Ü' | 'ü' => 'u',
            'Ş' | 'ş' => 's',
            'Ö' | 'ö' => 'o',
            'Ç' | 'ç' => 'c',
            other => other.to_ascii_lowercase(),
        })
        .collect()
}

fn split_alnum_words(norm: &str) -> Vec<&str> {
    norm.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect()
}

fn is_acronym_match(q: &str, words: &[&str]) -> bool {
    let q_chars: Vec<char> = q.chars().collect();
    if q_chars.len() < 2 || words.len() < 2 {
        return false;
    }
    let mut qi = 0usize;
    for w in words {
        if let Some(first) = w.chars().next() {
            if qi < q_chars.len() && first == q_chars[qi] {
                qi += 1;
            }
        }
    }
    qi == q_chars.len()
}

fn compact_subsequence_bonus(q: &str, name_words: &[&str]) -> Option<i32> {
    let q_chars: Vec<char> = q.chars().collect();
    if q_chars.len() < 3 {
        return None;
    }
    let max_span = q_chars.len() + (q_chars.len() / 2);
    let mut best: Option<i32> = None;
    for w in name_words {
        let mut qi = 0usize;
        let mut first_pos: Option<usize> = None;
        let mut last_pos = 0usize;
        for (ci, hc) in w.chars().enumerate() {
            if hc == q_chars[qi] {
                if first_pos.is_none() {
                    first_pos = Some(ci);
                }
                last_pos = ci;
                qi += 1;
                if qi == q_chars.len() {
                    break;
                }
            }
        }
        if qi == q_chars.len() {
            if let Some(start) = first_pos {
                let span = last_pos.saturating_sub(start) + 1;
                if span <= max_span {
                    let gap = span.saturating_sub(q_chars.len()) as i32;
                    let score = 420 - gap * 24 - (start.min(12) as i32) * 4;
                    best = Some(best.map_or(score, |b| b.max(score)));
                }
            }
        }
    }
    best
}

/// Computes a scan-order-independent frecency key for an OmniSearch application entry.
pub fn omni_app_frecency_key(name: &str, launch_path: &str) -> String {
    let trimmed = launch_path.trim();
    let low_raw = trimmed.to_ascii_lowercase();
    if let Some(rest) = trimmed
        .get(11..)
        .filter(|_| low_raw.starts_with("appsfolder:"))
    {
        return format!("aumid:{}", rest.trim().to_ascii_lowercase());
    }
    if low_raw.starts_with("ms-settings:")
        || low_raw.starts_with("windowsdefender:")
        || low_raw.starts_with("ms-screenclip:")
    {
        return format!("uri:{low_raw}");
    }
    if trimmed.contains('!') && !trimmed.contains('\\') && !trimmed.contains('/') {
        return format!("aumid:{low_raw}");
    }
    let norm_path = trimmed.replace('/', "\\");
    let fname = norm_path.rsplit('\\').next().unwrap_or(trimmed);
    let fname_low = fname.to_ascii_lowercase();
    for ext in [".exe", ".lnk", ".msc", ".cpl"] {
        if fname_low.ends_with(ext) && fname.len() > ext.len() {
            let stem = &fname[..fname.len() - ext.len()];
            return format!("target:{}", normalize_tr(stem));
        }
    }
    format!("name:{}", normalize_tr(name.trim()))
}

fn score_single_app_token(
    q: &str,
    name_n: &str,
    name_words: &[&str],
    kw_words: &[&str],
    cat_words: &[&str],
) -> Option<i32> {
    let q_len = q.chars().count();
    if name_n == q {
        return Some(1400);
    }
    if name_n.starts_with(q) {
        return Some(1200 - (name_n.chars().count().saturating_sub(q_len)).min(80) as i32);
    }
    for (idx, w) in name_words.iter().enumerate() {
        if *w == q {
            return Some(1120 - (idx * 16).min(80) as i32);
        }
    }
    for (idx, w) in name_words.iter().enumerate() {
        if w.starts_with(q) {
            return Some(
                1040 - (idx * 18).min(90) as i32
                    - (w.chars().count().saturating_sub(q_len)).min(40) as i32,
            );
        }
    }
    if is_acronym_match(q, name_words) {
        return Some(920);
    }
    if kw_words.contains(&q) {
        return Some(880);
    }
    if q_len >= 2 {
        for kw in kw_words {
            if kw.starts_with(q) {
                return Some(790 - (kw.chars().count().saturating_sub(q_len)).min(40) as i32);
            }
        }
        if let Some(pos) = name_n.find(q) {
            return Some(680 - (pos.min(80) as i32) * 3);
        }
    }
    if let Some(sub) = compact_subsequence_bonus(q, name_words) {
        return Some(sub);
    }
    if q_len >= 4 && cat_words.iter().any(|cw| cw.starts_with(q)) {
        return Some(340);
    }
    None
}

/// Windows-Search-grade tiered scoring for installed applications in OmniSearch:
/// exact name > name prefix > word exact > word prefix > acronym > alias exact > alias prefix >
/// contiguous substring > compact name subsequence > category prefix (`>= 4` chars).
pub fn score_omni_app_match(
    query: &str,
    name: &str,
    keywords: &str,
    category: &str,
    frecency_hits: u32,
) -> Option<i32> {
    let q = normalize_tr(query.trim());
    if q.is_empty() {
        return Some(frecency_hits.min(500) as i32);
    }
    let name_n = normalize_tr(name.trim());
    let name_words = split_alnum_words(&name_n);
    let kw_n = normalize_tr(keywords);
    let kw_words = split_alnum_words(&kw_n);
    let cat_n = normalize_tr(category);
    let cat_words = split_alnum_words(&cat_n);
    let q_tokens = split_alnum_words(&q);
    if q_tokens.is_empty() {
        return Some(frecency_hits.min(500) as i32);
    }

    let base = if q_tokens.len() == 1 {
        score_single_app_token(q_tokens[0], &name_n, &name_words, &kw_words, &cat_words)?
    } else {
        let mut total = 0i32;
        let mut all_in_name = true;
        for tok in &q_tokens {
            let tok_len = tok.chars().count();
            let s = if name_words.iter().any(|w| w.starts_with(tok)) {
                120
            } else if name_n.contains(tok) {
                80
            } else if kw_words.iter().any(|w| w.starts_with(tok)) {
                all_in_name = false;
                65
            } else if tok_len >= 4 && cat_words.iter().any(|w| w.starts_with(tok)) {
                all_in_name = false;
                30
            } else {
                return None;
            };
            total += s;
        }
        900 + total + if all_in_name { 120 } else { 0 }
    };

    Some(base + (frecency_hits.min(100) as i32) * 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculator_and_unit_converter_work_accurately() {
        assert_eq!(evaluate_omni_expression("(125 * 4) + 12").unwrap().0, "512");
        assert_eq!(evaluate_omni_expression("= 24 * 15").unwrap().0, "360");
        assert_eq!(evaluate_omni_expression("2 ^ 10").unwrap().0, "1024");
        assert_eq!(evaluate_omni_expression("100 c to f").unwrap().0, "212 °F");
        assert_eq!(
            evaluate_omni_expression("100 cm to in").unwrap().0,
            "39.37 inç"
        );
        assert_eq!(
            evaluate_omni_expression("180cm to in").unwrap().0,
            "70.87 inç"
        );
        assert_eq!(evaluate_omni_expression("2 gb to mb").unwrap().0, "2048 MB");
        assert_eq!(
            evaluate_omni_expression("10 km -> mi").unwrap().0,
            "6.21 mil"
        );
        assert!(evaluate_omni_expression("whatsapp").is_none());
    }

    #[test]
    fn percentage_expressions_evaluate_cleanly() {
        assert_eq!(evaluate_omni_expression("18% of 4500").unwrap().0, "810");
        assert_eq!(evaluate_omni_expression("18 % of 4500").unwrap().0, "810");
        assert_eq!(evaluate_omni_expression("%25 200").unwrap().0, "50");
        assert_eq!(evaluate_omni_expression("20% off 500").unwrap().0, "400");
        assert_eq!(evaluate_omni_expression("200 * 15%").unwrap().0, "30");
    }

    #[test]
    fn currency_expressions_convert_with_default_and_custom_rates() {
        let rates = CurrencyRates {
            usd_try: 35.0,
            eur_try: 38.5,
            gbp_try: 44.0,
            ..Default::default()
        };
        let res = parse_omni_query_with_context("100 usd to try", &rates, 0).unwrap();
        assert_eq!(res.kind, OmniQueryKind::Currency);
        assert_eq!(res.primary_value, "3500.00 TRY");

        let eur = parse_omni_query_with_context("100 eur -> usd", &rates, 0).unwrap();
        assert_eq!(eur.primary_value, "110.00 USD");

        let sym = parse_omni_query_with_context("$20 to try", &rates, 0).unwrap();
        assert_eq!(sym.primary_value, "700.00 TRY");

        let short = parse_omni_query_with_context("120 usd", &rates, 0).unwrap();
        assert_eq!(short.primary_value, "4200.00 TRY");
    }

    #[test]
    fn timezone_queries_resolve_world_cities_accurately() {
        // 2026-01-01 12:00:00 UTC
        let noon_utc = 1_767_268_800u64;
        assert_eq!(
            evaluate_timezone_query_at("saat tokyo", noon_utc)
                .unwrap()
                .0,
            "21:00"
        );
        assert_eq!(
            evaluate_timezone_query_at("saat london", noon_utc)
                .unwrap()
                .0,
            "12:00"
        );
        assert_eq!(
            evaluate_timezone_query_at("saat newyork", noon_utc)
                .unwrap()
                .0,
            "07:00"
        );
        assert_eq!(
            evaluate_timezone_query_at("saat new york", noon_utc)
                .unwrap()
                .0,
            "07:00"
        );
        assert_eq!(
            evaluate_timezone_query_at("saat istanbul", noon_utc)
                .unwrap()
                .0,
            "15:00"
        );
        assert!(evaluate_omni_expression("saat tokyo").is_some());
        assert!(evaluate_omni_expression("saat london").is_some());
        assert!(evaluate_omni_expression("saat newyork").is_some());
        assert!(evaluate_timezone_query_at("saat unknowncity", noon_utc).is_none());
    }

    #[test]
    fn web_shortcuts_encode_queries_safely() {
        let g = parse_omni_query("g rust async").unwrap();
        assert_eq!(g.kind, OmniQueryKind::WebShortcut);
        assert_eq!(
            g.primary_value,
            "https://www.google.com/search?q=rust+async"
        );
        assert!(!g.is_copy_value);

        let yt = parse_omni_query("yt lofi beats").unwrap();
        assert_eq!(
            yt.primary_value,
            "https://www.youtube.com/results?search_query=lofi+beats"
        );

        let gh = parse_omni_query("gh tokio-rs/tokio").unwrap();
        assert_eq!(
            gh.primary_value,
            "https://github.com/search?q=tokio-rs%2Ftokio"
        );

        // Plain prefix without query must not hijack app search
        assert!(parse_omni_query("g ").is_none());
        assert!(parse_omni_query("google").is_none());
    }

    #[test]
    fn quick_commands_parse_cleanly_without_panicking() {
        assert_eq!(evaluate_omni_expression("> lock").unwrap().0, "aurora:lock");
        assert_eq!(
            evaluate_omni_expression("> sleep").unwrap().0,
            "aurora:sleep"
        );
        assert_eq!(
            evaluate_omni_expression("> odak").unwrap().0,
            "aurora:focus"
        );
        assert_eq!(
            evaluate_omni_expression("> tema").unwrap().0,
            "aurora:theme"
        );
        assert_eq!(
            evaluate_omni_expression("> tema oled-carbon").unwrap().0,
            "aurora:theme:oled-carbon"
        );
        assert_eq!(
            evaluate_omni_expression("> zamanlayici 15").unwrap().0,
            "aurora:timer:15"
        );
        assert_eq!(
            evaluate_omni_expression("> zamanlayıcı 999").unwrap().0,
            "aurora:timer:240"
        );
        assert!(evaluate_omni_expression(">   ").is_none());
    }

    #[test]
    fn malformed_and_extreme_inputs_never_panic() {
        let deep_parens = "(".repeat(200) + "1" + &")".repeat(200);
        let inputs = [
            "",
            " ",
            "=",
            ">",
            "1/0",
            "10 % 0",
            "(((1+2",
            "999999999999999999999999 ^ 99",
            "ğüşıöç 123 to abc",
            "saat ",
            "g ",
            &deep_parens,
        ];
        for inp in inputs {
            let _ = evaluate_omni_expression(inp);
            let _ = parse_omni_query(inp);
        }
    }

    #[test]
    fn turkish_fuzzy_search_matches_diacritics() {
        assert!(fuzzy_match_score("ayarlar", "Ayarlar", 0).unwrap() >= 800);
        assert!(fuzzy_match_score("guc", "Güç ve Pil", 5).unwrap() > 600);
        assert!(fuzzy_match_score("ekran alintisi", "Ekran Alıntısı", 2).unwrap() > 800);
    }

    #[test]
    fn grouping_commas_and_negative_modulo_evaluate_accurately() {
        assert_eq!(evaluate_omni_expression("1,000 + 250").unwrap().0, "1250");
        assert_eq!(evaluate_omni_expression("1,5 * 2").unwrap().0, "3");
        assert_eq!(
            evaluate_omni_expression("1,234.56 + 0.44").unwrap().0,
            "1235"
        );
        assert_eq!(
            evaluate_omni_expression("1.234,56 + 0,44").unwrap().0,
            "1235"
        );
        assert_eq!(evaluate_omni_expression("18% of 1,000").unwrap().0, "180");
        assert_eq!(evaluate_omni_expression("10 % -3").unwrap().0, "1");
        assert_eq!(evaluate_omni_expression("-10 % 3").unwrap().0, "-1");
        assert_eq!(evaluate_omni_expression("10% - 3").unwrap().0, "-2.9");
    }

    #[test]
    fn timezone_queries_apply_dst_offsets_in_summer_and_winter() {
        // 2026-07-01 12:00:00 UTC (Northern summer DST, Southern winter standard)
        let july_noon_utc = 1_782_907_200u64;
        assert_eq!(
            evaluate_timezone_query_at("saat london", july_noon_utc)
                .unwrap()
                .0,
            "13:00"
        );
        assert_eq!(
            evaluate_timezone_query_at("saat berlin", july_noon_utc)
                .unwrap()
                .0,
            "14:00"
        );
        assert_eq!(
            evaluate_timezone_query_at("saat newyork", july_noon_utc)
                .unwrap()
                .0,
            "08:00"
        );
        assert_eq!(
            evaluate_timezone_query_at("saat los angeles", july_noon_utc)
                .unwrap()
                .0,
            "05:00"
        );
        assert_eq!(
            evaluate_timezone_query_at("saat sydney", july_noon_utc)
                .unwrap()
                .0,
            "22:00"
        );
        assert_eq!(
            evaluate_timezone_query_at("saat istanbul", july_noon_utc)
                .unwrap()
                .0,
            "15:00"
        );

        // 2026-01-01 12:00:00 UTC (Southern summer AEDT)
        let jan_noon_utc = 1_767_268_800u64;
        assert_eq!(
            evaluate_timezone_query_at("saat sydney", jan_noon_utc)
                .unwrap()
                .0,
            "23:00"
        );
    }

    #[test]
    fn classify_tidy_category_maps_all_domains() {
        assert_eq!(classify_tidy_category("code.exe"), TidyCategory::Dev);
        assert_eq!(classify_tidy_category("msedge.exe"), TidyCategory::Web);
        assert_eq!(classify_tidy_category("WhatsApp"), TidyCategory::Comm);
        assert_eq!(classify_tidy_category("Spotify"), TidyCategory::Media);
        assert_eq!(classify_tidy_category("notepad.exe"), TidyCategory::App);
    }

    #[test]
    fn omni_app_scoring_matches_windows_search_tiers_and_turkish_folding() {
        let chrome = score_omni_app_match("chrome", "Google Chrome", "chrome", "İnternet", 0)
            .expect("chrome must match Google Chrome");
        assert!(
            chrome > 1000,
            "expected >1000 for Google Chrome, got {chrome}"
        );

        let discord = score_omni_app_match("dis", "Discord", "discord", "İletişim", 0)
            .expect("dis must match Discord");
        assert!(discord > 1100, "expected >1100 for Discord, got {discord}");
        assert!(
            score_omni_app_match("dis", "Android Studio", "android studio", "Geliştirme", 0)
                .is_none(),
            "scattered subsequence 'dis' must not match Android Studio"
        );

        let vsc = score_omni_app_match("vsc", "Visual Studio Code", "code", "Geliştirme", 0)
            .expect("vsc acronym must match Visual Studio Code");
        assert!(vsc >= 920);
        assert!(
            score_omni_app_match("wt", "Windows Terminal", "terminal", "Geliştirme", 0)
                .is_some_and(|s| s >= 920)
        );
        assert!(
            score_omni_app_match("calc", "Hesap Makinesi", "calculator calc", "Araçlar", 0)
                .is_some()
        );
        assert!(
            score_omni_app_match("hesap", "Hesap Makinesi", "calculator calc", "Araçlar", 0)
                .is_some()
        );
        assert!(
            score_omni_app_match("ayar", "Windows Ayarları", "settings sistem", "Ayarlar", 0)
                .is_some()
        );
        assert!(score_omni_app_match(
            "settings",
            "Windows Ayarları",
            "settings sistem",
            "Ayarlar",
            0
        )
        .is_some());
        assert!(
            score_omni_app_match("cmd", "Komut İstemi (CMD)", "cmd", "Geliştirme", 0).is_some()
        );
        assert!(
            score_omni_app_match("gorev", "Görev Yöneticisi", "taskmgr", "Sistem", 0).is_some()
        );
        assert!(
            score_omni_app_match("buyutec", "Büyüteç", "magnify", "Erişilebilirlik", 0).is_some()
        );
        assert!(
            score_omni_app_match("google chr", "Google Chrome", "chrome", "İnternet", 0)
                .is_some_and(|s| s > 1100)
        );

        assert_eq!(
            omni_app_frecency_key("WhatsApp", "appsfolder:5319275A.WhatsAppDesktop!App"),
            omni_app_frecency_key("Other", "5319275A.WhatsAppDesktop!App")
        );
        assert_eq!(
            omni_app_frecency_key("Not Defteri", r"C:\Windows\System32\notepad.exe"),
            "target:notepad"
        );
        assert_eq!(
            omni_app_frecency_key("Ayarlar", "ms-settings:display"),
            "uri:ms-settings:display"
        );
    }
}
