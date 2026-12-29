use aurora_core::{
    InstalledAppEntry, LanQrShareInfo, PhysicalRect, WeatherHourEntry, WeatherSnapshot,
};
use chrono::Timelike;
use qrcode::QrCode;
use serde::{Deserialize, Serialize};
use std::io::BufReader;
use std::net::{Ipv4Addr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Security::Cryptography::CryptographicBuffer;
use windows::Win32::Foundation::GlobalFree;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    GetPixel, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLR_INVALID,
    DIB_RGB_COLORS, SRCCOPY,
};
use windows::Win32::NetworkManagement::IpHelper::{GetIpAddrTable, MIB_IPADDRTABLE};
use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};

/// Built-in Windows Settings & System Tools + Start Menu `.lnk` scanner (instant <100ms catalog!).
pub fn build_installed_app_catalog() -> Vec<InstalledAppEntry> {
    let mut list = vec![
        app_entry(
            "set-display",
            "Ekran ve Parlaklık",
            "ms-settings:display",
            "Ayarlar",
            "ekran cozunurluk parlaklik monitor",
            "setting",
        ),
        app_entry(
            "set-sound",
            "Ses Ayarları",
            "ms-settings:sound",
            "Ayarlar",
            "ses hoparlor kulaklik mikrofon",
            "setting",
        ),
        app_entry(
            "set-bluetooth",
            "Bluetooth ve Cihazlar",
            "ms-settings:bluetooth",
            "Ayarlar",
            "bluetooth kulaklik fare klavye",
            "setting",
        ),
        app_entry(
            "set-wifi",
            "Ağ ve Wi-Fi",
            "ms-settings:network-wifi",
            "Ayarlar",
            "wifi internet ag",
            "setting",
        ),
        app_entry(
            "set-power",
            "Güç ve Pil",
            "ms-settings:powersleep",
            "Ayarlar",
            "guc pil uyku enerji",
            "setting",
        ),
        app_entry(
            "set-apps",
            "Yüklü Uygulamalar",
            "ms-settings:appsfeatures",
            "Ayarlar",
            "uygulama kaldir program",
            "setting",
        ),
        app_entry(
            "set-update",
            "Windows Update",
            "ms-settings:windowsupdate",
            "Ayarlar",
            "guncelleme windows update",
            "setting",
        ),
        app_entry(
            "tool-calc",
            "Hesap Makinesi",
            "calc.exe",
            "Araçlar",
            "hesap makinesi calc",
            "tool",
        ),
        app_entry(
            "tool-snip",
            "Ekran Alıntısı",
            "ms-screenclip:",
            "Araçlar",
            "ekran goruntusu snipping",
            "tool",
        ),
        app_entry(
            "tool-wt",
            "Windows Terminal",
            "wt.exe",
            "Geliştirme",
            "terminal powershell cmd",
            "tool",
        ),
        app_entry(
            "tool-taskmgr",
            "Görev Yöneticisi",
            "taskmgr.exe",
            "Sistem",
            "gorev yoneticisi cpu ram",
            "tool",
        ),
        app_entry(
            "tool-explorer",
            "Dosya Gezgini",
            "explorer.exe",
            "Sistem",
            "dosya klasor explorer",
            "tool",
        ),
        app_entry(
            "tool-notepad",
            "Not Defteri",
            "notepad.exe",
            "Araçlar",
            "not defteri notepad",
            "tool",
        ),
    ];

    let mut seen = std::collections::HashSet::new();
    for item in &list {
        seen.insert(item.name.to_ascii_lowercase());
    }

    let mut roots = Vec::new();
    if let Some(pd) = std::env::var_os("ProgramData") {
        roots.push(PathBuf::from(pd).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Some(ad) = std::env::var_os("APPDATA") {
        roots.push(PathBuf::from(ad).join(r"Microsoft\Windows\Start Menu\Programs"));
    }

    for root in roots {
        scan_lnk_recursive(&root, 0, &mut seen, &mut list);
    }
    list.sort_by_key(|a| a.name.to_ascii_lowercase());
    list
}

fn app_entry(
    id: &str,
    name: &str,
    path: &str,
    cat: &str,
    kw: &str,
    kind: &str,
) -> InstalledAppEntry {
    InstalledAppEntry {
        id: id.into(),
        name: name.into(),
        launch_path: path.into(),
        category: cat.into(),
        keywords: kw.into(),
        kind: kind.into(),
        icon_base64: None,
    }
}

fn scan_lnk_recursive(
    dir: &Path,
    depth: usize,
    seen: &mut std::collections::HashSet<String>,
    out: &mut Vec<InstalledAppEntry>,
) {
    if depth > 3 || out.len() >= 320 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_lnk_recursive(&path, depth + 1, seen, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
        {
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let low = stem.to_ascii_lowercase();
            if low.contains("uninstall")
                || low.contains("kaldır")
                || low.contains("readme")
                || low.contains("help")
            {
                continue;
            }
            if !seen.insert(low.clone()) {
                continue;
            }
            let cat = aurora_core::classify_tidy_category(stem)
                .label_tr()
                .to_string();
            out.push(InstalledAppEntry {
                id: format!("lnk-{}", out.len()),
                name: stem.to_string(),
                launch_path: path.to_string_lossy().to_string(),
                category: cat,
                keywords: low,
                kind: "app".into(),
                icon_base64: None,
            });
        }
    }
}

struct IndexedLocalFile {
    name: String,
    norm_name: String,
    path: String,
    is_dir: bool,
    modified_secs: u64,
}

struct LocalFileIndexCache {
    built_at: Instant,
    entries: Vec<IndexedLocalFile>,
}

static LOCAL_FILE_INDEX: OnceLock<Mutex<Option<LocalFileIndexCache>>> = OnceLock::new();
const LOCAL_FILE_INDEX_TTL: Duration = Duration::from_secs(45);
const LOCAL_FILE_INDEX_MAX: usize = 10_000;

fn is_ignored_search_dir(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "node_modules"
            | ".git"
            | "target"
            | ".venv"
            | "venv"
            | "__pycache__"
            | ".cache"
            | ".cargo"
            | ".vs"
            | "obj"
            | "bin"
            | "$recycle.bin"
            | "system volume information"
            | ".next"
            | "dist"
            | "build"
            | "appdata"
    )
}

fn index_dir_entries(dir: &Path, depth: usize, out: &mut Vec<IndexedLocalFile>) {
    if depth > 3 || out.len() >= LOCAL_FILE_INDEX_MAX {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        if out.len() >= LOCAL_FILE_INDEX_MAX {
            break;
        }
        let p = e.path();
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let meta = e.metadata().ok();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        if is_dir && is_ignored_search_dir(name) {
            continue;
        }
        let modified_secs = meta
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        out.push(IndexedLocalFile {
            name: name.to_string(),
            norm_name: aurora_core::normalize_tr(name),
            path: p.to_string_lossy().to_string(),
            is_dir,
            modified_secs,
        });
        if is_dir && depth < 3 {
            index_dir_entries(&p, depth + 1, out);
        }
    }
}

fn query_local_file_entries(
    entries: &[IndexedLocalFile],
    query: &str,
    max_results: usize,
) -> Vec<(String, String)> {
    let q = aurora_core::normalize_tr(query);
    if max_results == 0 {
        return vec![];
    }
    if q.is_empty() {
        let mut recent: Vec<&IndexedLocalFile> = entries.iter().collect();
        recent.sort_by(|a, b| {
            a.is_dir
                .cmp(&b.is_dir)
                .then_with(|| b.modified_secs.cmp(&a.modified_secs))
                .then_with(|| a.norm_name.cmp(&b.norm_name))
        });
        return recent
            .into_iter()
            .take(max_results)
            .map(|e| (e.name.clone(), e.path.clone()))
            .collect();
    }
    let mut prefix_hits: Vec<&IndexedLocalFile> = Vec::new();
    let mut contains_hits: Vec<&IndexedLocalFile> = Vec::new();
    for entry in entries {
        if entry.norm_name.starts_with(&q) {
            prefix_hits.push(entry);
        } else if entry.norm_name.contains(&q) {
            contains_hits.push(entry);
        }
    }
    prefix_hits.sort_by(|a, b| {
        b.modified_secs
            .cmp(&a.modified_secs)
            .then_with(|| a.norm_name.cmp(&b.norm_name))
    });
    contains_hits.sort_by(|a, b| {
        b.modified_secs
            .cmp(&a.modified_secs)
            .then_with(|| a.norm_name.cmp(&b.norm_name))
    });
    prefix_hits
        .into_iter()
        .chain(contains_hits)
        .take(max_results)
        .map(|e| (e.name.clone(), e.path.clone()))
        .collect()
}

fn user_search_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut push_unique = |p: PathBuf| {
        let key = p.to_string_lossy().to_ascii_lowercase();
        if p.is_dir() && seen.insert(key) {
            roots.push(p);
        }
    };
    if let Some(profile) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        for folder in [
            "Desktop",
            "Documents",
            "Downloads",
            "Pictures",
            "Videos",
            r"OneDrive\Desktop",
            r"OneDrive\Documents",
            r"OneDrive\Masaüstü",
            r"OneDrive\Belgeler",
        ] {
            push_unique(profile.join(folder));
        }
    }
    if let Some(od) = std::env::var_os("OneDrive").map(PathBuf::from) {
        for folder in ["Desktop", "Documents", "Masaüstü", "Belgeler"] {
            push_unique(od.join(folder));
        }
    }
    roots
}

fn ensure_local_file_index_and_query(query: &str, max_results: usize) -> Vec<(String, String)> {
    let lock = LOCAL_FILE_INDEX.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = lock.lock() {
        if let Some(ref cached) = *guard {
            if cached.built_at.elapsed() < LOCAL_FILE_INDEX_TTL {
                return query_local_file_entries(&cached.entries, query, max_results);
            }
        }
    }

    let mut entries = Vec::with_capacity(1024);
    for root in user_search_roots() {
        index_dir_entries(&root, 0, &mut entries);
        if entries.len() >= LOCAL_FILE_INDEX_MAX {
            break;
        }
    }
    let hits = query_local_file_entries(&entries, query, max_results);
    if let Ok(mut guard) = lock.lock() {
        *guard = Some(LocalFileIndexCache {
            built_at: Instant::now(),
            entries,
        });
    }
    hits
}

/// Returns up to `max_results` recently modified local user files when `query` is empty, or
/// recency-ranked Turkish-normalized prefix/substring matches for any 1+ char query.
pub fn query_omni_local_files(query: &str, max_results: usize) -> Vec<(String, String)> {
    if max_results == 0 {
        return vec![];
    }
    ensure_local_file_index_and_query(query.trim(), max_results)
}

/// Fast local user file index (Desktop, Documents, Downloads, Pictures, Videos, OneDrive) with 45s TTL cache.
pub fn search_local_files(query: &str, max_results: usize) -> Vec<(String, String)> {
    let q = aurora_core::normalize_tr(query);
    if q.len() < 2 || max_results == 0 {
        return vec![];
    }
    ensure_local_file_index_and_query(&q, max_results)
}

/// Captures a screen rectangle directly as BGRA8 pixels via GDI `BitBlt`.
pub fn capture_screen_region_bgra(rect: PhysicalRect) -> Option<Vec<u8>> {
    if rect.width <= 0 || rect.height <= 0 {
        return None;
    }
    let w = rect.width.min(8192);
    let h = rect.height.min(8192);
    let byte_len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
    // SAFETY: Acquires screen DC, creates compatible DC and `w x h` bitmap, blits pixels into
    // `bgra` (exact `w * h * 4` byte length), restores the original GDI selection, and releases
    // every GDI object (`DeleteObject`, `DeleteDC`, `ReleaseDC`) on every exit path.
    unsafe {
        let h_screen = GetDC(None);
        if h_screen.0.is_null() {
            return None;
        }
        let h_mem = CreateCompatibleDC(h_screen);
        if h_mem.0.is_null() {
            ReleaseDC(None, h_screen);
            return None;
        }
        let h_bmp = CreateCompatibleBitmap(h_screen, w, h);
        if h_bmp.0.is_null() {
            let _ = DeleteDC(h_mem);
            ReleaseDC(None, h_screen);
            return None;
        }
        let old = SelectObject(h_mem, h_bmp);
        let blt_ok = BitBlt(h_mem, 0, 0, w, h, h_screen, rect.x, rect.y, SRCCOPY).is_ok();
        let mut bgra = if blt_ok {
            vec![0u8; byte_len]
        } else {
            Vec::new()
        };
        let mut dib_ok = false;
        if blt_ok {
            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let lines = GetDIBits(
                h_mem,
                h_bmp,
                0,
                h as u32,
                Some(bgra.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            dib_ok = lines > 0;
            if dib_ok {
                for px in bgra.as_chunks_mut::<4>().0 {
                    px[3] = 255;
                }
            }
        }
        SelectObject(h_mem, old);
        let _ = DeleteObject(h_bmp);
        let _ = DeleteDC(h_mem);
        ReleaseDC(None, h_screen);
        if blt_ok && dib_ok {
            Some(bgra)
        } else {
            None
        }
    }
}

/// Samples exact RGB hex at physical cursor coordinate for Eyedropper tool, returning `None` on `CLR_INVALID`.
pub fn try_sample_screen_pixel_hex(x: i32, y: i32) -> Option<(u8, u8, u8, String)> {
    // SAFETY: Acquires desktop DC, reads a single pixel via `GetPixel`, and releases `hdc`.
    unsafe {
        let hdc = GetDC(None);
        if hdc.0.is_null() {
            return None;
        }
        let c = GetPixel(hdc, x, y).0;
        ReleaseDC(None, hdc);
        if c == CLR_INVALID {
            return None;
        }
        let r = (c & 0xFF) as u8;
        let g = ((c >> 8) & 0xFF) as u8;
        let b = ((c >> 16) & 0xFF) as u8;
        Some((r, g, b, format!("#{r:02X}{g:02X}{b:02X}")))
    }
}

/// Samples exact RGB hex at physical cursor coordinate for Eyedropper tool.
pub fn sample_screen_pixel_hex(x: i32, y: i32) -> (u8, u8, u8, String) {
    try_sample_screen_pixel_hex(x, y).unwrap_or_else(|| (0, 0, 0, "#000000".into()))
}

/// Native Offline Windows 11 WinRT OCR (`Windows.Media.Ocr`) with error surfacing.
pub fn recognize_screen_region_ocr_result(rect: PhysicalRect) -> anyhow::Result<Option<String>> {
    if rect.width <= 0 || rect.height <= 0 {
        anyhow::bail!("Geçersiz OCR alanı.");
    }
    let w = rect.width.clamp(1, 8192);
    let h = rect.height.clamp(1, 8192);
    let clamped = PhysicalRect::new(rect.x, rect.y, w, h);
    let bgra = capture_screen_region_bgra(clamped)
        .ok_or_else(|| anyhow::anyhow!("Ekran görüntüsü yakalanamadı."))?;
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()
        .map_err(|e| anyhow::anyhow!("Windows OCR dil paketi kullanılamıyor: {e}"))?;
    let ibuf = CryptographicBuffer::CreateFromByteArray(&bgra)
        .map_err(|e| anyhow::anyhow!("OCR tamponu oluşturulamadı: {e}"))?;
    let sb = SoftwareBitmap::CreateCopyFromBuffer(&ibuf, BitmapPixelFormat::Bgra8, w, h)
        .map_err(|e| anyhow::anyhow!("OCR bitmap dönüştürülemedi: {e}"))?;
    let res = engine
        .RecognizeAsync(&sb)
        .map_err(|e| anyhow::anyhow!("OCR başlatılamadı: {e}"))?
        .get()
        .map_err(|e| anyhow::anyhow!("OCR işlemi başarısız: {e}"))?;
    let text = res
        .Text()
        .map_err(|e| anyhow::anyhow!("OCR metni okunamadı: {e}"))?
        .to_string();
    let trimmed = text.trim();
    if trimmed.is_empty() {
        Ok(None)
    } else {
        Ok(Some(trimmed.to_string()))
    }
}

/// Native Offline Windows 11 WinRT OCR (`Windows.Media.Ocr`) on any screen region!
pub fn recognize_screen_region_ocr(rect: PhysicalRect) -> Option<String> {
    recognize_screen_region_ocr_result(rect).ok().flatten()
}

/// Native 10 FPS Bayer Animated GIF Recorder (zero external ffmpeg/deps!).
pub fn record_gif_region(
    rect: PhysicalRect,
    max_seconds: u32,
    out_path: &Path,
    stop_flag: Arc<AtomicBool>,
) -> anyhow::Result<(u32, u64)> {
    if rect.width <= 0 || rect.height <= 0 {
        anyhow::bail!("Geçersiz kayıt alanı.");
    }
    let w = rect.width.clamp(1, 1920) as u16;
    let h = rect.height.clamp(1, 1080) as u16;
    let mut file = std::fs::File::create(out_path)?;
    let mut encoder = gif::Encoder::new(&mut file, w, h, &[])?;
    encoder.set_repeat(gif::Repeat::Infinite)?;

    let mut frames = 0u32;
    let max_frames = max_seconds.clamp(1, 30) * 10;
    while frames < max_frames && !stop_flag.load(Ordering::Relaxed) {
        let t0 = std::time::Instant::now();
        if let Some(bgra) =
            capture_screen_region_bgra(PhysicalRect::new(rect.x, rect.y, w as i32, h as i32))
        {
            let mut rgba = Vec::with_capacity((w as usize) * (h as usize) * 4);
            for px in bgra.as_chunks::<4>().0 {
                rgba.extend_from_slice(&[px[2], px[1], px[0], 255]);
            }
            let mut frame = gif::Frame::from_rgba_speed(w, h, &mut rgba, 12);
            frame.delay = 10; // 100ms = 10 FPS
            encoder.write_frame(&frame)?;
            frames += 1;
        }
        let elapsed = t0.elapsed();
        if elapsed < std::time::Duration::from_millis(100) {
            std::thread::sleep(std::time::Duration::from_millis(100) - elapsed);
        }
    }
    drop(encoder);
    let bytes = std::fs::metadata(out_path).map(|m| m.len()).unwrap_or(0);
    Ok((frames / 10, bytes))
}

/// Zero-UAC Local LAN QR AirDrop Server (`tiny_http` + vector QR matrix).
pub struct LanQrShareServer {
    stop: Arc<AtomicBool>,
    server: Option<Arc<tiny_http::Server>>,
    downloads: Arc<AtomicUsize>,
    pub active: Option<LanQrShareInfo>,
}

impl Default for LanQrShareServer {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for LanQrShareServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn generate_csprng_token_128bit() -> anyhow::Result<String> {
    let mut buf = [0u8; 16];
    // SAFETY: `buf` is a writable 16-byte stack slice filled by the OS CSPRNG.
    let status = unsafe { BCryptGenRandom(None, &mut buf, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if status.is_err() {
        anyhow::bail!("CSPRNG token üretilemedi: {status:?}");
    }
    let mut out = String::with_capacity(32);
    for b in buf {
        out.push_str(&format!("{b:02x}"));
    }
    Ok(out)
}

impl LanQrShareServer {
    pub fn new() -> Self {
        Self {
            stop: Arc::new(AtomicBool::new(false)),
            server: None,
            downloads: Arc::new(AtomicUsize::new(0)),
            active: None,
        }
    }

    pub fn download_count(&self) -> usize {
        self.downloads.load(Ordering::Relaxed)
    }

    pub fn download_counter(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.downloads)
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(srv) = self.server.take() {
            srv.unblock();
        }
        self.active = None;
    }

    pub fn start_sharing(&mut self, file_path: &Path) -> anyhow::Result<LanQrShareInfo> {
        self.stop();
        let meta = std::fs::metadata(file_path)?;
        if !meta.is_file() {
            anyhow::bail!("Yalnızca normal dosyalar QR ile paylaşılabilir.");
        }
        let fname = file_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("dosya")
            .to_string();
        let size_label = format_size(meta.len());
        let lan_ip = detect_lan_ipv4().unwrap_or_else(|| "127.0.0.1".into());
        let bind_addr = format!("{lan_ip}:0");
        let server = Arc::new(
            tiny_http::Server::http(&bind_addr)
                .or_else(|_| tiny_http::Server::http("0.0.0.0:0"))
                .map_err(|e| anyhow::anyhow!("{e}"))?,
        );
        let port = server
            .server_addr()
            .to_ip()
            .map(|a| a.port())
            .unwrap_or(8787);
        let token = generate_csprng_token_128bit()?;
        let url = format!("http://{lan_ip}:{port}/dl/{token}");

        let qr = QrCode::new(url.as_bytes())?;
        let matrix_size = qr.width();
        let modules: Vec<bool> = qr
            .to_colors()
            .into_iter()
            .map(|c| matches!(c, qrcode::Color::Dark))
            .collect();

        let stop = Arc::new(AtomicBool::new(false));
        let downloads = Arc::new(AtomicUsize::new(0));
        self.stop = Arc::clone(&stop);
        self.server = Some(Arc::clone(&server));
        self.downloads = Arc::clone(&downloads);
        let path_owned = file_path.to_path_buf();
        let fname_clone = fname.clone();
        let token_path = format!("/dl/{token}");
        let active_transfers = Arc::new(AtomicUsize::new(0));

        std::thread::Builder::new()
            .name("aurora-qr-airdrop".into())
            .spawn(move || {
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(300);
                while !stop.load(Ordering::Relaxed) && std::time::Instant::now() < deadline {
                    match server.recv_timeout(std::time::Duration::from_millis(250)) {
                        Ok(Some(req)) => {
                            if !matches!(req.method(), tiny_http::Method::Get) {
                                let _ = req.respond(
                                    tiny_http::Response::from_string("Method Not Allowed")
                                        .with_status_code(405),
                                );
                                continue;
                            }
                            if req.url() != token_path {
                                let _ = req.respond(
                                    tiny_http::Response::from_string("Not Found")
                                        .with_status_code(404),
                                );
                                continue;
                            }
                            if active_transfers.load(Ordering::Relaxed) >= 8 {
                                let _ = req.respond(
                                    tiny_http::Response::from_string("Too Many Requests")
                                        .with_status_code(429),
                                );
                                continue;
                            }
                            let path_c = path_owned.clone();
                            let fname_c = fname_clone.clone();
                            let dl_c = Arc::clone(&downloads);
                            let xfer_c = Arc::clone(&active_transfers);
                            xfer_c.fetch_add(1, Ordering::Relaxed);
                            let spawned = std::thread::Builder::new()
                                .name("aurora-qr-xfer".into())
                                .spawn(move || {
                                    let _guard = ActiveTransferGuard(xfer_c);
                                    match std::fs::File::open(&path_c) {
                                        Ok(file)
                                            if file
                                                .metadata()
                                                .map(|m| m.is_file())
                                                .unwrap_or(false) =>
                                        {
                                            let safe_name: String = fname_c
                                                .chars()
                                                .map(|c| {
                                                    if c.is_ascii_graphic() && c != '"' && c != '\\'
                                                    {
                                                        c
                                                    } else {
                                                        '_'
                                                    }
                                                })
                                                .collect();
                                            let mut resp = tiny_http::Response::from_file(file);
                                            for (k, v) in [
                                                (
                                                    "Content-Type".as_bytes(),
                                                    "application/octet-stream".to_string(),
                                                ),
                                                (
                                                    "X-Content-Type-Options".as_bytes(),
                                                    "nosniff".into(),
                                                ),
                                                ("Cache-Control".as_bytes(), "no-store".into()),
                                                (
                                                    "Content-Disposition".as_bytes(),
                                                    format!("attachment; filename=\"{safe_name}\""),
                                                ),
                                            ] {
                                                if let Ok(hdr) = tiny_http::Header::from_bytes(k, v)
                                                {
                                                    resp = resp.with_header(hdr);
                                                }
                                            }
                                            if req.respond(resp).is_ok() {
                                                dl_c.fetch_add(1, Ordering::Relaxed);
                                            }
                                        }
                                        Ok(_) => {
                                            let _ = req.respond(
                                                tiny_http::Response::from_string("Not Found")
                                                    .with_status_code(404),
                                            );
                                        }
                                        Err(_) => {
                                            let _ = req.respond(
                                                tiny_http::Response::from_string(
                                                    "Internal Server Error",
                                                )
                                                .with_status_code(500),
                                            );
                                        }
                                    }
                                });
                            if spawned.is_err() {
                                active_transfers.fetch_sub(1, Ordering::Relaxed);
                            }
                        }
                        Ok(None) => {}
                        Err(_) => break,
                    }
                }
            })
            .ok();

        let info = LanQrShareInfo {
            url,
            file_name: fname,
            size_label,
            matrix_size,
            modules,
        };
        self.active = Some(info.clone());
        Ok(info)
    }
}

struct ActiveTransferGuard(Arc<AtomicUsize>);
impl Drop for ActiveTransferGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

pub fn zip_shelf_files(paths: &[String], out_zip: &Path) -> anyhow::Result<u64> {
    let file = std::fs::File::create(out_zip)?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for p in paths {
        let path = Path::new(p);
        if path.is_file() {
            if let Ok(src) = std::fs::File::open(path) {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("dosya");
                zip.start_file(name, opts)?;
                let mut reader = BufReader::new(src);
                std::io::copy(&mut reader, &mut zip)?;
            }
        }
    }
    zip.finish()?;
    Ok(std::fs::metadata(out_zip).map(|m| m.len()).unwrap_or(0))
}

pub(crate) unsafe fn open_clipboard_retry() -> bool {
    for attempt in 0..5 {
        // SAFETY: `OpenClipboard(None)` associates the clipboard with the current task safely.
        if unsafe { OpenClipboard(None) }.is_ok() {
            return true;
        }
        if attempt < 4 {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    false
}

pub fn set_clipboard_text(text: &str) -> bool {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_len = wide.len() * 2;
    // SAFETY: Opens clipboard, allocates `byte_len` moveable global memory, copies `wide` into
    // locked `ptr`, unlocks, transfers ownership to `SetClipboardData` (freeing on failure), and
    // always closes the clipboard before returning.
    unsafe {
        if !open_clipboard_retry() {
            return false;
        }
        if EmptyClipboard().is_err() {
            let _ = CloseClipboard();
            return false;
        }
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, byte_len) else {
            let _ = CloseClipboard();
            return false;
        };
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            let _ = GlobalFree(hmem);
            let _ = CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(hmem);
        let ok = SetClipboardData(
            13, /* CF_UNICODETEXT */
            windows::Win32::Foundation::HANDLE(hmem.0),
        )
        .is_ok();
        if !ok {
            let _ = GlobalFree(hmem);
        }
        let _ = CloseClipboard();
        ok
    }
}

pub fn get_clipboard_text() -> Option<String> {
    // SAFETY: Opens clipboard, bounds UTF-16 scan to `GlobalSize / 2` (capped at 64k units)
    // while `hglob` is locked, unlocks `hglob`, and always closes the clipboard before returning.
    unsafe {
        if !open_clipboard_retry() {
            return None;
        }
        let res = GetClipboardData(13 /* CF_UNICODETEXT */)
            .ok()
            .and_then(|h| {
                let hglob = windows::Win32::Foundation::HGLOBAL(h.0);
                let global_bytes = GlobalSize(hglob);
                let max_u16 = (global_bytes / 2).min(64_000);
                if max_u16 == 0 {
                    return None;
                }
                let ptr = GlobalLock(hglob) as *const u16;
                if ptr.is_null() {
                    return None;
                }
                let mut len = 0usize;
                while len < max_u16 && *ptr.add(len) != 0 {
                    len += 1;
                }
                let s = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
                let _ = GlobalUnlock(hglob);
                Some(s)
            });
        let _ = CloseClipboard();
        res
    }
}

fn wmo_code_to_tr(code: i64) -> &'static str {
    match code {
        0 => "Açık",
        1..=3 => "Parçalı Bulutlu",
        45 | 48 => "Sisli",
        51..=67 => "Yağmurlu",
        71..=77 => "Karlı",
        80..=82 => "Sağanak",
        95..=99 => "Fırtına",
        _ => "Bulutlu",
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherCityCandidate {
    pub name: String,
    pub country: String,
    pub admin1: String,
    pub lat: f64,
    pub lon: f64,
}

fn percent_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        let b = *byte;
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn parse_open_meteo_geocoding(json: &serde_json::Value) -> Vec<WeatherCityCandidate> {
    let Some(arr) = json.get("results").and_then(|r| r.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let Some(name) = item
            .get("name")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let Some(lat) = item
            .get("latitude")
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite())
        else {
            continue;
        };
        let Some(lon) = item
            .get("longitude")
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite())
        else {
            continue;
        };
        let country = item
            .get("country")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let admin1 = item
            .get("admin1")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        out.push(WeatherCityCandidate {
            name: name.to_string(),
            country,
            admin1,
            lat,
            lon,
        });
    }
    out
}

pub fn search_weather_city(query: &str) -> Result<Vec<WeatherCityCandidate>, String> {
    let q = query.trim();
    if q.chars().count() < 2 {
        return Ok(Vec::new());
    }
    let encoded = percent_encode_query(q);
    let url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={encoded}&count=6&language=tr&format=json"
    );
    let resp = ureq::get(&url)
        .timeout(std::time::Duration::from_secs(6))
        .call()
        .map_err(|e| format!("Şehir araması başarısız: {e}"))?;
    let json = resp
        .into_json::<serde_json::Value>()
        .map_err(|e| format!("Şehir yanıtı okunamadı: {e}"))?;
    Ok(parse_open_meteo_geocoding(&json))
}

pub fn parse_open_meteo_weather(json: &serde_json::Value, current_hour: u32) -> WeatherSnapshot {
    parse_open_meteo_weather_for_city(json, current_hour, "İstanbul")
}

pub fn parse_open_meteo_weather_for_city(
    json: &serde_json::Value,
    current_hour: u32,
    city_name: &str,
) -> WeatherSnapshot {
    let resolved_city = if city_name.trim().is_empty() {
        "İstanbul"
    } else {
        city_name.trim()
    };
    let Some(temp) = json["current"]["temperature_2m"].as_f64() else {
        return WeatherSnapshot {
            city: resolved_city.to_string(),
            condition_tr: "Veri alınamadı".into(),
            valid: false,
            ..Default::default()
        };
    };
    let code = json["current"]["weather_code"].as_i64().unwrap_or(0);
    let feels_like_c = json["current"]["apparent_temperature"]
        .as_f64()
        .map(|v| v.round() as i32);
    let wind_kmh = json["current"]["wind_speed_10m"]
        .as_f64()
        .map(|v| v.round().clamp(0.0, u16::MAX as f64) as u16);
    let humidity_pct = json["current"]["relative_humidity_2m"]
        .as_f64()
        .map(|v| v.round().clamp(0.0, 100.0) as u8);

    let mut hourly_forecast = Vec::new();
    if let (Some(times), Some(temps), Some(codes)) = (
        json["hourly"]["time"].as_array(),
        json["hourly"]["temperature_2m"].as_array(),
        json["hourly"]["weather_code"].as_array(),
    ) {
        let len = times.len().min(temps.len()).min(codes.len());
        let mut started = false;
        for i in 0..len {
            let Some(ts) = times[i].as_str() else {
                continue;
            };
            let hhmm = ts.split('T').nth(1).unwrap_or(ts);
            let hh = hhmm
                .split(':')
                .next()
                .and_then(|h| h.parse::<u32>().ok())
                .unwrap_or(0);
            if !started && hh >= current_hour {
                started = true;
            }
            if !started {
                continue;
            }
            let Some(htemp) = temps[i].as_f64() else {
                continue;
            };
            let hcode = codes[i].as_i64().unwrap_or(0);
            hourly_forecast.push(WeatherHourEntry {
                hour: hhmm.chars().take(5).collect(),
                temp_c: htemp.round() as i32,
                summary: wmo_code_to_tr(hcode).to_string(),
            });
            if hourly_forecast.len() >= 6 {
                break;
            }
        }
    }

    WeatherSnapshot {
        city: resolved_city.to_string(),
        temp_c: temp as f32,
        condition_tr: wmo_code_to_tr(code).into(),
        valid: true,
        feels_like_c,
        wind_kmh,
        humidity_pct,
        hourly_forecast,
    }
}

pub fn fetch_live_weather(city_name: &str, lat: f64, lon: f64) -> WeatherSnapshot {
    let resolved_city = if city_name.trim().is_empty() {
        "İstanbul"
    } else {
        city_name.trim()
    };
    let (resolved_lat, resolved_lon) = if lat.is_finite() && lon.is_finite() {
        (lat.clamp(-90.0, 90.0), lon.clamp(-180.0, 180.0))
    } else {
        (41.01, 28.97)
    };
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={resolved_lat:.4}&longitude={resolved_lon:.4}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code&hourly=temperature_2m,weather_code&forecast_days=2&timezone=auto"
    );
    let resp = match ureq::get(&url)
        .timeout(std::time::Duration::from_secs(6))
        .call()
    {
        Ok(r) => r,
        Err(_) => {
            return WeatherSnapshot {
                city: resolved_city.to_string(),
                condition_tr: "Bağlantı hatası".into(),
                valid: false,
                ..Default::default()
            };
        }
    };
    let Ok(json) = resp.into_json::<serde_json::Value>() else {
        return WeatherSnapshot {
            city: resolved_city.to_string(),
            condition_tr: "Veri alınamadı".into(),
            valid: false,
            ..Default::default()
        };
    };
    let cur_hour = chrono::Local::now().hour();
    parse_open_meteo_weather_for_city(&json, cur_hour, resolved_city)
}

fn detect_lan_ipv4_adapters() -> Option<String> {
    // SAFETY: Two-pass `GetIpAddrTable` sizes `buf` before populating `MIB_IPADDRTABLE`; `rows`
    // borrows `dwNumEntries` initialized entries inside `buf` for the duration of the loop.
    unsafe {
        let mut size = 0u32;
        let _ = GetIpAddrTable(None, &mut size, false);
        if size == 0 || size > 4 * 1024 * 1024 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let table_ptr = buf.as_mut_ptr() as *mut MIB_IPADDRTABLE;
        if GetIpAddrTable(Some(table_ptr), &mut size, false) != 0 {
            return None;
        }
        let num = (*table_ptr).dwNumEntries as usize;
        let rows_ptr = (*table_ptr).table.as_ptr();
        let rows = std::slice::from_raw_parts(rows_ptr, num);

        let mut best_192_168: Option<String> = None;
        let mut best_other_private: Option<String> = None;
        let mut best_non_loopback: Option<String> = None;

        for row in rows {
            let ip = Ipv4Addr::from(u32::from_be(row.dwAddr));
            // Skip disconnected/transient/loopback/APIPA addresses (MIB_IPADDR_DISCONNECTED = 0x0008, MIB_IPADDR_DELETED = 0x0004)
            if (row.wType & 0x000C) != 0
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_unspecified()
            {
                continue;
            }
            let s = ip.to_string();
            let oct = ip.octets();
            if oct[0] == 192 && oct[1] == 168 && best_192_168.is_none() {
                best_192_168 = Some(s.clone());
            } else if ip.is_private() && best_other_private.is_none() {
                best_other_private = Some(s.clone());
            } else if best_non_loopback.is_none() {
                best_non_loopback = Some(s);
            }
        }
        best_192_168.or(best_other_private).or(best_non_loopback)
    }
}

fn detect_lan_ipv4() -> Option<String> {
    // Prefer default-route interface when online/LAN-routed; fall back to offline GetIpAddrTable
    for probe in ["192.168.0.1:80", "10.0.0.1:80", "8.8.8.8:80"] {
        if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
            if sock.connect(probe).is_ok() {
                if let Ok(addr) = sock.local_addr() {
                    let ip = addr.ip();
                    if !ip.is_loopback() && !ip.is_unspecified() {
                        if let std::net::IpAddr::V4(v4) = ip {
                            if !v4.is_link_local() {
                                return Some(v4.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    detect_lan_ipv4_adapters()
}

pub fn format_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
// Test assertions may use unwrap/expect/panic per AGENTS.md §2.1.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpStream;

    #[test]
    fn parse_open_meteo_weather_extracts_submetrics_and_hourly_forecast() {
        let mut times = Vec::new();
        let mut temps = Vec::new();
        let mut codes = Vec::new();
        for h in 0..24u32 {
            times.push(format!("2026-12-01T{h:02}:00"));
            temps.push(10.0 + h as f64 * 0.5);
            codes.push(if h % 2 == 0 { 0 } else { 3 });
        }
        let sample = serde_json::json!({
            "current": {
                "temperature_2m": 18.4,
                "apparent_temperature": 16.7,
                "wind_speed_10m": 14.3,
                "relative_humidity_2m": 62,
                "weather_code": 2
            },
            "hourly": {
                "time": times,
                "temperature_2m": temps,
                "weather_code": codes
            }
        });
        let w = parse_open_meteo_weather(&sample, 10);
        assert!(w.valid);
        assert!((w.temp_c - 18.4).abs() < 0.01);
        assert_eq!(w.feels_like_c, Some(17));
        assert_eq!(w.wind_kmh, Some(14));
        assert_eq!(w.humidity_pct, Some(62));
        assert_eq!(w.hourly_forecast.len(), 6);
        assert_eq!(w.hourly_forecast[0].hour, "10:00");
        assert_eq!(w.hourly_forecast[5].hour, "15:00");
    }

    #[test]
    fn qr_server_enforces_is_file_get_only_token_and_download_counter() {
        let mut srv = LanQrShareServer::default();
        let dir = std::env::temp_dir().join(format!("aurora_qr_sec_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        assert!(
            srv.start_sharing(&dir).is_err(),
            "directories must be rejected"
        );

        let file_path = dir.join("sample.bin");
        let payload = b"aurora-qr-bytes-payload";
        std::fs::write(&file_path, payload).unwrap();

        let info = srv
            .start_sharing(&file_path)
            .expect("QR server starts for file");
        let without_scheme = info.url.trim_start_matches("http://");
        let (host_port, req_path) = without_scheme.split_once('/').unwrap();
        let req_path = format!("/{req_path}");
        let addr = host_port.to_string();

        // Wrong method -> 405
        {
            let mut s = TcpStream::connect(&addr).unwrap();
            let _ = write!(
                s,
                "POST {req_path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
            );
            let mut resp = String::new();
            let _ = s.read_to_string(&mut resp);
            assert!(
                resp.starts_with("HTTP/1.1 405") || resp.starts_with("HTTP/1.0 405"),
                "{resp}"
            );
        }
        // Wrong token -> 404
        {
            let mut s = TcpStream::connect(&addr).unwrap();
            let _ = write!(
                s,
                "GET /wrong-token HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
            );
            let mut resp = String::new();
            let _ = s.read_to_string(&mut resp);
            assert!(
                resp.starts_with("HTTP/1.1 404") || resp.starts_with("HTTP/1.0 404"),
                "{resp}"
            );
        }
        // Valid GET -> 200 + nosniff + attachment + download count increments
        {
            let mut s = TcpStream::connect(&addr).unwrap();
            let _ = write!(
                s,
                "GET {req_path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
            );
            let mut resp = Vec::new();
            let _ = s.read_to_end(&mut resp);
            let txt = String::from_utf8_lossy(&resp);
            assert!(txt.contains("200 OK"), "{txt}");
            assert!(
                txt.to_ascii_lowercase()
                    .contains("x-content-type-options: nosniff"),
                "{txt}"
            );
            assert!(
                txt.to_ascii_lowercase()
                    .contains("application/octet-stream"),
                "{txt}"
            );
            assert!(txt.contains("aurora-qr-bytes-payload"), "{txt}");
        }
        // `aurora-qr-xfer` increments `dl_c` right after `req.respond(resp).is_ok()`, which can trail client EOF by a millisecond on loaded runners.
        for _ in 0..100 {
            if srv.download_count() >= 1 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(srv.download_count(), 1);
        srv.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn weather_city_geocoding_and_midnight_crossing_error_states() {
        let geo_json = serde_json::json!({
            "results": [
                {
                    "name": "Ankara",
                    "latitude": 39.92,
                    "longitude": 32.85,
                    "country": "Türkiye",
                    "admin1": "Ankara"
                },
                {
                    "name": "BrokenNoCoords"
                }
            ]
        });
        let cities = parse_open_meteo_geocoding(&geo_json);
        assert_eq!(cities.len(), 1);
        assert_eq!(cities[0].name, "Ankara");
        assert_eq!(cities[0].country, "Türkiye");
        assert!((cities[0].lat - 39.92).abs() < 0.001);

        assert!(parse_open_meteo_geocoding(&serde_json::json!({})).is_empty());
        assert_eq!(
            percent_encode_query("İzmir Çeşme"),
            "%C4%B0zmir%20%C3%87e%C5%9Fme"
        );

        // Error state when temperature_2m missing
        let bad = parse_open_meteo_weather_for_city(&serde_json::json!({}), 12, "Ankara");
        assert!(!bad.valid);
        assert_eq!(bad.city, "Ankara");
        assert_eq!(bad.condition_tr, "Veri alınamadı");

        // Midnight crossing with 2 days of hourly entries
        let mut times = Vec::new();
        let mut temps = Vec::new();
        let mut codes = Vec::new();
        for day in 1..=2u32 {
            for h in 0..24u32 {
                times.push(format!("2026-12-0{day}T{h:02}:00"));
                temps.push(8.0 + h as f64);
                codes.push(0);
            }
        }
        let sample = serde_json::json!({
            "current": { "temperature_2m": 12.0, "weather_code": 0 },
            "hourly": { "time": times, "temperature_2m": temps, "weather_code": codes }
        });
        let w = parse_open_meteo_weather_for_city(&sample, 22, "İzmir");
        assert!(w.valid);
        assert_eq!(w.city, "İzmir");
        assert_eq!(w.hourly_forecast.len(), 6);
        assert_eq!(w.hourly_forecast[0].hour, "22:00");
        assert_eq!(w.hourly_forecast[2].hour, "00:00");
        assert_eq!(w.hourly_forecast[5].hour, "03:00");
    }

    #[test]
    fn zip_shelf_files_streams_large_or_multiple_files() {
        let dir = std::env::temp_dir().join(format!("aurora_zip_stream_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let f1 = dir.join("a.txt");
        let f2 = dir.join("b.bin");
        std::fs::write(&f1, b"hello stream zip").unwrap();
        std::fs::write(&f2, vec![42u8; 64 * 1024]).unwrap();
        let out = dir.join("out.zip");
        let bytes = zip_shelf_files(
            &[
                f1.to_string_lossy().to_string(),
                f2.to_string_lossy().to_string(),
            ],
            &out,
        )
        .expect("zip_shelf_files should succeed");
        assert!(bytes > 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn local_file_search_ignores_heavy_dirs_ranks_prefix_and_normalizes_turkish() {
        let dir =
            std::env::temp_dir().join(format!("aurora_local_search_idx_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(dir.join("node_modules/pkg"));
        let _ = std::fs::create_dir_all(dir.join("target/debug"));
        let _ = std::fs::create_dir_all(dir.join("Projeler"));
        std::fs::write(dir.join("node_modules/pkg/rapor_ignored.txt"), b"x").unwrap();
        std::fs::write(dir.join("target/debug/rapor_target.txt"), b"x").unwrap();
        std::fs::write(dir.join("eski_rapor.txt"), b"x").unwrap();
        std::fs::write(dir.join("Projeler/Rapor_2026_Şubat.pdf"), b"x").unwrap();

        let mut entries = Vec::new();
        index_dir_entries(&dir, 0, &mut entries);

        // Ignored folders must never be indexed
        assert!(entries
            .iter()
            .all(|e| !e.name.contains("ignored") && !e.name.contains("target")));

        // Prefix match ("Rapor_2026_Şubat.pdf") must rank ahead of substring match ("eski_rapor.txt")
        let hits = query_local_file_entries(&entries, "rapor", 10);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].0, "Rapor_2026_Şubat.pdf");
        assert_eq!(hits[1].0, "eski_rapor.txt");

        // Turkish normalization matches Ş/ü
        let tr_hits = query_local_file_entries(&entries, "subat", 10);
        assert_eq!(tr_hits.len(), 1);
        assert_eq!(tr_hits[0].0, "Rapor_2026_Şubat.pdf");

        // Empty query returns recent files ahead of directories; 1-char query also matches
        let recent = query_local_file_entries(&entries, "", 10);
        assert!(recent.iter().any(|h| h.0 == "Rapor_2026_Şubat.pdf"));
        assert!(!query_local_file_entries(&entries, "r", 10).is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
