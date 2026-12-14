use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};

use aurora_core::InstalledAppEntry;
use base64::Engine;
use windows::core::{Interface, HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, HGLOBAL, SIZE};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE,
    REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL, VK_LEFT, VK_LWIN, VK_RIGHT, VK_TAB,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    ApplicationActivationManager, FileOpenDialog, FileSaveDialog, IApplicationActivationManager,
    IEnumShellItems, IFileOpenDialog, IFileSaveDialog, ILCreateFromPathW, ILFree, IShellItem,
    IShellItemImageFactory, SHCreateItemFromParsingName, SHGetKnownFolderItem,
    SHOpenFolderAndSelectItems, ShellExecuteW, AO_NONE, BHID_EnumItems, FOLDERID_AppsFolder,
    FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PICKFOLDERS, KF_FLAG_DEFAULT,
    SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING, SIIGBF_BIGGERSIZEOK,
    SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::productivity::{format_size, open_clipboard_retry};
use crate::windows_catalog::extract_icon_bgra;

struct ComGuard(bool);

impl ComGuard {
    unsafe fn init_sta() -> Self {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        Self(hr.is_ok())
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

const NOISE_KEYWORDS: &[&str] = &[
    "uninstall",
    "kaldır",
    "readme",
    "benioku",
    "help",
    "yardım",
    "website",
    "license",
    "lisans",
    "release notes",
    "manual",
    "about ",
    "check for updates",
    "documentation",
    "dokümantasyon",
    "migration",
    "debuggable package",
    "application verifier",
];

const PRIORITY_KEYWORDS: &[&str] = &[
    "Dosya Gezgini",
    "Brave",
    "Chrome",
    "Opera",
    "Firefox",
    "Edge",
    "ChatGPT",
    "Claude",
    "Visual Studio",
    "Code",
    "Antigravity",
    "Android Studio",
    "Cursor",
    "Discord",
    "Spotify",
    "Steam",
    "Teams",
    "WhatsApp",
    "Telegram",
    "Ayarlar",
    "Görev Yöneticisi",
    "Ekran Alıntısı",
    "Hesap Makinesi",
    "Not Defteri",
    "PowerShell",
    "Terminal",
    "Fotoğraflar",
    "Microsoft Store",
    "Word",
    "Excel",
    "PowerPoint",
    "Paint",
];

const BUILTIN_SETTINGS_AND_TOOLS: &[(&str, &str, &str, &str, &str)] = &[
    ("Dosya Gezgini", "explorer.exe", "Sistem", "file explorer klasor dosyalar bilgisayarim this pc", "app"),
    ("Windows Ayarları", "ms-settings:", "Ayarlar", "settings sistem ayarlar denetim", "setting"),
    ("Görev Yöneticisi", "taskmgr.exe", "Sistem", "task manager performans cpu ram islemler", "tool"),
    ("Ekran Alıntısı Al", "ms-screenclip:", "Araçlar", "snipping tool screenshot ekran goruntusu kirp", "tool"),
    ("Hesap Makinesi", "calc.exe", "Araçlar", "calculator hesapla matematik", "app"),
    ("Not Defteri", "notepad.exe", "Araçlar", "notepad metin not text", "app"),
    ("Paint", "mspaint.exe", "Araçlar", "resim cizim boya", "app"),
    ("Denetim Masası", "control.exe", "Sistem", "control panel klasik ayarlar", "tool"),
    ("Komut İstemi (CMD)", "cmd.exe", "Geliştirme", "command prompt terminal konsol", "tool"),
    ("PowerShell", "powershell.exe", "Geliştirme", "terminal ps komut kabuk", "tool"),
    ("Windows Terminal", "wt.exe", "Geliştirme", "terminal powershell cmd wt", "app"),
    ("Ekran & Çözünürlük Ayarları", "ms-settings:display", "Ayarlar", "monitor parlaklik cozunurluk olcek gece isigi hdr hz", "setting"),
    ("Ses & Mikrofon Ayarları", "ms-settings:sound", "Ayarlar", "audio hoparlor kulaklik mikrofon volume ses", "setting"),
    ("Wi-Fi & Kablosuz Ağ", "ms-settings:network-wifi", "Ayarlar", "internet wifi kablosuz ag baglanti", "setting"),
    ("Ağ ve İnternet Ayarları", "ms-settings:network-status", "Ayarlar", "ethernet lan dns ip network", "setting"),
    ("Bluetooth ve Cihazlar", "ms-settings:bluetooth", "Ayarlar", "kulaklik fare klavye eslestir bluetooth", "setting"),
    ("Yüklü Uygulamalar & Kaldır", "ms-settings:appsfeatures", "Ayarlar", "program kaldir apps features uninstall", "setting"),
    ("Başlangıç Uygulamaları", "ms-settings:startupapps", "Ayarlar", "startup acilis otomatik baslat", "setting"),
    ("Depolama & Disk Alanı", "ms-settings:storagesense", "Ayarlar", "storage disk temizle alan ssd", "setting"),
    ("Güç, Uyku ve Pil", "ms-settings:powersleep", "Ayarlar", "battery power uyku ekran suresi enerji", "setting"),
    ("Windows Update (Güncelleme)", "ms-settings:windowsupdate", "Ayarlar", "guncelleme update yama", "setting"),
    ("Kişiselleştirme & Duvar Kağıdı", "ms-settings:personalization", "Ayarlar", "wallpaper arka plan tema personalization", "setting"),
    ("Renkler & Koyu/Açık Mod", "ms-settings:colors", "Ayarlar", "dark light tema renk accent", "setting"),
    ("Saat, Tarih ve Dil", "ms-settings:dateandtime", "Ayarlar", "clock time saat tarih bolge klavye dil", "setting"),
    ("Fare & Dokunmatik Yüzey", "ms-settings:mousetouchpad", "Ayarlar", "mouse imlec hiz touchpad", "setting"),
    ("Gizlilik ve Güvenlik", "ms-settings:privacy", "Ayarlar", "privacy kamera mikrofon konum izin", "setting"),
    ("Windows Güvenliği (Defender)", "windowsdefender:", "Ayarlar", "antivirus virus guvenlik duvari firewall", "setting"),
    ("Sistem Hakkında (Özellikler)", "ms-settings:about", "Ayarlar", "about bilgisayar adi ram islemci sistem ozellikleri", "setting"),
    ("Bildirim Ayarları", "ms-settings:notifications", "Ayarlar", "notifications odak rahatsiz etme", "setting"),
    ("VPN Ayarları", "ms-settings:network-vpn", "Ayarlar", "vpn baglanti ozel ag", "setting"),
    ("Proxy Ayarları", "ms-settings:network-proxy", "Ayarlar", "proxy vekil sunucu", "setting"),
    ("Oyun Modu", "ms-settings:gaming-gamemode", "Ayarlar", "game mode oyun performans", "setting"),
    ("Geliştirici Ayarları", "ms-settings:developers", "Ayarlar", "developer mode gelistirici sudo", "setting"),
    ("Varsayılan Uygulamalar", "ms-settings:defaultapps", "Ayarlar", "default browser varsayilan tarayici", "setting"),
    ("Yazıcılar ve Tarayıcılar", "ms-settings:printers", "Ayarlar", "printer yazici tarayici", "setting"),
    ("Hesaplar ve Oturum", "ms-settings:yourinfo", "Ayarlar", "account hesap parola pin", "setting"),
    ("Cihaz Yöneticisi", "devmgmt.msc", "Sistem", "device manager surucu driver donanim", "tool"),
    ("Hizmetler (Services)", "services.msc", "Sistem", "services servisler arka plan", "tool"),
    ("Disk Yönetimi", "diskmgmt.msc", "Sistem", "disk management bolum partition surucu", "tool"),
    ("Kayıt Defteri (Regedit)", "regedit.exe", "Sistem", "registry editor kayit defteri", "tool"),
    ("Sistem Bilgisi (msinfo32)", "msinfo32.exe", "Sistem", "system information bios anakart donanim", "tool"),
    ("DirectX Tanılama (dxdiag)", "dxdiag.exe", "Sistem", "gpu ekran karti directx", "tool"),
    ("Program Ekle veya Kaldır", "appwiz.cpl", "Sistem", "klasik program kaldir", "tool"),
    ("Ağ Bağlantıları (ncpa.cpl)", "ncpa.cpl", "Sistem", "adapter ethernet wifi dns", "tool"),
    ("Uzak Masaüstü (RDP)", "mstsc.exe", "Araçlar", "remote desktop uzak baglanti rdp", "tool"),
    ("Kaynak İzleyici", "resmon.exe", "Sistem", "resource monitor cpu disk ag izle", "tool"),
    ("Windows Sürümü (winver)", "winver.exe", "Sistem", "build version surum", "tool"),
    ("Ortam Değişkenleri", "rundll32.exe|sysdm.cpl,EditEnvironmentVariables", "Geliştirme", "path environment variables env", "tool"),
];

/// Full Windows 11 Installed Apps catalog via native `shell:AppsFolder` COM (discovers ALL UWP,
/// MSIX, Store, WhatsApp, Photos, Settings, Terminal, Electron & Win32 apps WITH crisp PNG icons!)
/// plus Desktop/Start Menu shortcuts and 48 curated Windows 11 Settings & Power Tools.
pub fn build_full_installed_app_catalog(include_icons: bool) -> Vec<InstalledAppEntry> {
    let mut by_name: HashMap<String, InstalledAppEntry> = HashMap::new();

    // 1. Native shell:AppsFolder COM enumeration (UWP + MSIX + Store + Win32)
    for app in enumerate_shell_apps_folder(include_icons) {
        let low = app.name.to_ascii_lowercase();
        if app.name.len() < 2 || NOISE_KEYWORDS.iter().any(|k| low.contains(k)) {
            continue;
        }
        by_name.entry(low).or_insert(app);
    }

    // 2. Merge Start Menu + Desktop .lnk / .url shortcuts for portable/game tools
    merge_shortcuts_from_roots(&mut by_name, include_icons);

    // 3. Merge 48 curated Windows 11 Settings pages & Admin Power Tools
    let mut seen_settings_icon: Option<String> = None;
    if include_icons {
        seen_settings_icon = by_name
            .values()
            .find(|a| a.name.eq_ignore_ascii_case("Ayarlar") || a.name.eq_ignore_ascii_case("Settings"))
            .and_then(|a| a.icon_base64.clone());
    }

    for &(name, target, cat, kw, kind) in BUILTIN_SETTINGS_AND_TOOLS {
        let key = name.to_ascii_lowercase();
        if let Some(existing) = by_name.get_mut(&key) {
            if !existing.keywords.contains(kw) {
                existing.keywords = format!("{} {kw}", existing.keywords).trim().to_string();
            }
            continue;
        }
        let icon = if !include_icons {
            None
        } else if kind == "setting" {
            seen_settings_icon.clone()
        } else {
            let exe = target.split('|').next().unwrap_or(target);
            extract_icon_png_base64(None, exe, None)
        };
        let id = format!("{kind}-{}", by_name.len());
        by_name.insert(
            key,
            InstalledAppEntry {
                id,
                name: name.into(),
                launch_path: target.into(),
                category: cat.into(),
                keywords: kw.into(),
                kind: kind.into(),
                icon_base64: icon,
            },
        );
    }

    let mut list: Vec<InstalledAppEntry> = by_name.into_values().collect();
    list.sort_by(|a, b| {
        let a_app = a.kind == "app";
        let b_app = b.kind == "app";
        let a_pri = PRIORITY_KEYWORDS.iter().any(|p| a.name.to_ascii_lowercase().contains(&p.to_ascii_lowercase()));
        let b_pri = PRIORITY_KEYWORDS.iter().any(|p| b.name.to_ascii_lowercase().contains(&p.to_ascii_lowercase()));
        let a_ic = a.icon_base64.is_some();
        let b_ic = b.icon_base64.is_some();
        b_app
            .cmp(&a_app)
            .then(b_pri.cmp(&a_pri))
            .then(b_ic.cmp(&a_ic))
            .then(a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });
    list
}

fn enumerate_shell_apps_folder(include_icons: bool) -> Vec<InstalledAppEntry> {
    let mut results = Vec::with_capacity(256);
    unsafe {
        let _com = ComGuard::init_sta();
        let Ok(folder): windows::core::Result<IShellItem> =
            SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)
        else {
            return results;
        };
        let Ok(enumerator): windows::core::Result<IEnumShellItems> =
            folder.BindToHandler(None, &BHID_EnumItems)
        else {
            return results;
        };

        let mut idx = 0usize;
        loop {
            let mut batch: [Option<IShellItem>; 1] = [None];
            let mut fetched = 0u32;
            if enumerator.Next(&mut batch, Some(&mut fetched)).is_err() || fetched == 0 {
                break;
            }
            let Some(item) = batch[0].take() else {
                break;
            };

            let name = item
                .GetDisplayName(SIGDN_NORMALDISPLAY)
                .ok()
                .and_then(|pw| pwstr_to_string_and_free(pw));
            let app_id = item
                .GetDisplayName(SIGDN_PARENTRELATIVEPARSING)
                .ok()
                .and_then(|pw| pwstr_to_string_and_free(pw));

            let (Some(name), Some(app_id)) = (name, app_id) else {
                continue;
            };
            let name = name.trim().to_string();
            let app_id = app_id.trim().to_string();
            if name.is_empty() || app_id.is_empty() {
                continue;
            }

            let icon_base64 = if include_icons {
                extract_shell_item_icon_base64(&item, 32)
            } else {
                None
            };
            let category = aurora_core::classify_tidy_category(&name).label_tr().to_string();
            let keywords = format!("{} {}", name.to_ascii_lowercase(), app_id.to_ascii_lowercase());
            results.push(InstalledAppEntry {
                id: format!("appsfolder-{idx}"),
                name,
                launch_path: format!("appsfolder:{app_id}"),
                category,
                keywords,
                kind: "app".into(),
                icon_base64,
            });
            idx += 1;
            if idx >= 400 {
                break;
            }
        }
    }
    results
}

fn merge_shortcuts_from_roots(by_name: &mut HashMap<String, InstalledAppEntry>, include_icons: bool) {
    let mut roots: Vec<(PathBuf, &str, usize)> = Vec::new();
    if let Some(up) = std::env::var_os("USERPROFILE") {
        roots.push((PathBuf::from(&up).join("Desktop"), "Masaüstü", 0));
    }
    if let Some(pub_dir) = std::env::var_os("PUBLIC") {
        roots.push((PathBuf::from(pub_dir).join("Desktop"), "Masaüstü", 0));
    }
    if let Some(ad) = std::env::var_os("APPDATA") {
        roots.push((PathBuf::from(ad).join(r"Microsoft\Windows\Start Menu\Programs"), "Uygulama", 3));
    }
    if let Some(pd) = std::env::var_os("ProgramData") {
        roots.push((PathBuf::from(pd).join(r"Microsoft\Windows\Start Menu\Programs"), "Uygulama", 3));
    }

    for (root, default_cat, max_depth) in roots {
        scan_shortcut_dir(&root, default_cat, 0, max_depth, by_name, include_icons);
    }
}

fn scan_shortcut_dir(
    dir: &Path,
    default_cat: &str,
    depth: usize,
    max_depth: usize,
    by_name: &mut HashMap<String, InstalledAppEntry>,
    include_icons: bool,
) {
    if depth > max_depth || by_name.len() >= 480 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if depth < max_depth {
                let s = p.to_string_lossy();
                if !s.contains("Windows Kits") && !s.contains("Maintenance") {
                    scan_shortcut_dir(&p, default_cat, depth + 1, max_depth, by_name, include_icons);
                }
            }
            continue;
        }
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !ext.eq_ignore_ascii_case("lnk") && !ext.eq_ignore_ascii_case("url") {
            continue;
        }
        let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else { continue };
        let name = stem.trim();
        let low = name.to_ascii_lowercase();
        if name.len() < 2 || name.starts_with('$') || NOISE_KEYWORDS.iter().any(|k| low.contains(k)) {
            continue;
        }
        if by_name.contains_key(&low) {
            continue;
        }
        let path_str = p.to_string_lossy().to_string();
        let icon_base64 = if include_icons {
            extract_shell_path_icon_base64(&path_str, 32).or_else(|| extract_icon_png_base64(None, &path_str, None))
        } else {
            None
        };
        let cat = if default_cat == "Masaüstü" {
            "Masaüstü".to_string()
        } else {
            aurora_core::classify_tidy_category(name).label_tr().to_string()
        };
        let id = format!("lnk-{}", by_name.len());
        by_name.insert(
            low.clone(),
            InstalledAppEntry {
                id,
                name: name.to_string(),
                launch_path: path_str,
                category: cat.clone(),
                keywords: format!("{low} {}", cat.to_ascii_lowercase()),
                kind: "app".into(),
                icon_base64,
            },
        );
    }
}

pub(crate) unsafe fn pwstr_to_string_and_free(pw: windows::core::PWSTR) -> Option<String> {
    if pw.0.is_null() {
        return None;
    }
    let s = pw.to_string().ok();
    CoTaskMemFree(Some(pw.0 as *const _));
    s
}

/// Extracts a crisp transparent ARGB PNG (base64) directly from an `IShellItem` via `IShellItemImageFactory`.
unsafe fn extract_shell_item_icon_base64(item: &IShellItem, size: i32) -> Option<String> {
    let factory: IShellItemImageFactory = item.cast().ok()?;
    let hbm = factory
        .GetImage(
            SIZE { cx: size, cy: size },
            SIIGBF_ICONONLY | SIIGBF_RESIZETOFIT | SIIGBF_BIGGERSIZEOK,
        )
        .or_else(|_| factory.GetImage(SIZE { cx: size, cy: size }, SIIGBF_RESIZETOFIT))
        .ok()?;
    let res = hbitmap_to_png_base64(hbm);
    let _ = DeleteObject(hbm);
    res
}

pub fn extract_shell_path_icon_base64(path: &str, size: i32) -> Option<String> {
    if path.trim().is_empty() {
        return None;
    }
    unsafe {
        let _com = ComGuard::init_sta();
        let wide = HSTRING::from(path);
        let item: IShellItem = SHCreateItemFromParsingName(&wide, None).ok()?;
        extract_shell_item_icon_base64(&item, size)
    }
}

unsafe fn hbitmap_to_png_base64(hbm: HBITMAP) -> Option<String> {
    let mut bm = BITMAP::default();
    if GetObjectW(hbm, std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _)) == 0 {
        return None;
    }
    let w = bm.bmWidth.clamp(1, 512);
    let h = bm.bmHeight.abs().clamp(1, 512);
    let hdc = CreateCompatibleDC(None);
    if hdc.0.is_null() {
        return None;
    }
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
    let byte_len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
    let mut bgra = vec![0u8; byte_len];
    // MSDN: HBITMAP must NOT be selected into the DC when calling GetDIBits.
    let lines = GetDIBits(hdc, hbm, 0, h as u32, Some(bgra.as_mut_ptr() as *mut _), &mut bmi, DIB_RGB_COLORS);
    let _ = DeleteDC(hdc);
    if lines <= 0 {
        return None;
    }
    if w > 128 || h > 128 {
        let any_alpha = bgra.as_chunks::<4>().0.iter().any(|px| px[3] != 0);
        let mut rgba = Vec::with_capacity(byte_len);
        let mut visible = 0usize;
        for px in bgra.as_chunks::<4>().0 {
            let a = if !any_alpha {
                if px[0] != 0 || px[1] != 0 || px[2] != 0 { 255 } else { 0 }
            } else {
                px[3]
            };
            if a >= 16 {
                visible += 1;
            }
            rgba.extend_from_slice(&[px[2], px[1], px[0], a]);
        }
        if visible < 12 {
            return None;
        }
        let img = image::RgbaImage::from_raw(w as u32, h as u32, rgba)?;
        let resized = image::DynamicImage::ImageRgba8(img)
            .resize_exact(128, 128, image::imageops::FilterType::Lanczos3);
        let mut out = Cursor::new(Vec::with_capacity(2048));
        resized.write_to(&mut out, image::ImageFormat::Png).ok()?;
        return Some(base64::engine::general_purpose::STANDARD.encode(out.into_inner()));
    }
    encode_bgra_to_png_base64(w as u32, h as u32, &bgra, false)
}

pub(crate) fn expand_env_vars(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after_start = &rest[start + 1..];
        if let Some(end) = after_start.find('%') {
            let var_name = &after_start[..end];
            if !var_name.is_empty() {
                if let Some(val) = std::env::var_os(var_name) {
                    out.push_str(&val.to_string_lossy());
                } else {
                    out.push('%');
                    out.push_str(var_name);
                    out.push('%');
                }
                rest = &after_start[end + 1..];
                continue;
            }
        }
        out.push('%');
        rest = after_start;
    }
    out.push_str(rest);
    out
}

fn query_app_paths_registry(exe_name: &str) -> Option<String> {
    let key_name = if exe_name.to_ascii_lowercase().ends_with(".exe") {
        exe_name.to_string()
    } else {
        format!("{exe_name}.exe")
    };
    let subkey = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{key_name}");
    let w_sub = HSTRING::from(&subkey);
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        unsafe {
            let mut hk = HKEY::default();
            if RegOpenKeyExW(root, PCWSTR(w_sub.as_ptr()), 0, KEY_READ, &mut hk).is_ok() {
                let mut reg_type = REG_VALUE_TYPE::default();
                let mut buf = vec![0u16; 1024];
                let mut sz = (buf.len() * 2) as u32;
                let mut ok = RegQueryValueExW(
                    hk,
                    PCWSTR::null(),
                    None,
                    Some(&mut reg_type),
                    Some(buf.as_mut_ptr() as *mut u8),
                    Some(&mut sz),
                );
                if ok.0 == 234 /* ERROR_MORE_DATA */ && sz > 2 && sz <= 65_536 {
                    buf.resize((sz as usize).div_ceil(2), 0);
                    ok = RegQueryValueExW(
                        hk,
                        PCWSTR::null(),
                        None,
                        Some(&mut reg_type),
                        Some(buf.as_mut_ptr() as *mut u8),
                        Some(&mut sz),
                    );
                }
                let _ = RegCloseKey(hk);
                if ok.is_ok() && sz >= 2 && (reg_type == REG_SZ || reg_type == REG_EXPAND_SZ) {
                    let u16_len = (sz as usize / 2).min(buf.len());
                    let raw_str = String::from_utf16_lossy(&buf[..u16_len])
                        .trim_end_matches('\0')
                        .trim()
                        .trim_matches('"')
                        .to_string();
                    let expanded = if reg_type == REG_EXPAND_SZ {
                        expand_env_vars(&raw_str)
                    } else {
                        raw_str
                    };
                    if !expanded.is_empty() && Path::new(&expanded).exists() {
                        return Some(expanded);
                    }
                }
            }
        }
    }
    None
}

/// Resolves bare executable names (e.g. `msedge.exe`, `powershell.exe`, `wt.exe`, `notepad.exe`)
/// to real filesystem paths using App Paths registry + Windows standard directories so icon extraction
/// never falls back to generic monogram squares!
pub(crate) fn resolve_executable_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.is_empty() {
        return None;
    }
    if Path::new(trimmed).exists() {
        return Some(trimmed.to_string());
    }
    if !trimmed.contains('\\') && !trimmed.contains('/') && !trimmed.contains(':') {
        if let Some(p) = query_app_paths_registry(trimmed) {
            return Some(p);
        }
    }
    let exe_name = if trimmed.to_ascii_lowercase().ends_with(".exe") {
        trimmed.to_string()
    } else {
        format!("{trimmed}.exe")
    };

    // Check standard Windows system & PowerShell & WindowsApps paths
    let win_dir = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let local_app = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let mut dirs = vec![
        win_dir.clone(),
        win_dir.join("System32"),
        win_dir.join(r"System32\WindowsPowerShell\v1.0"),
        win_dir.join("SysWOW64"),
    ];
    if let Some(la) = local_app {
        dirs.push(la.join(r"Microsoft\WindowsApps"));
    }
    for d in dirs {
        let cand = d.join(&exe_name);
        if cand.exists() {
            return Some(cand.to_string_lossy().to_string());
        }
    }
    None
}

/// Extracts a crisp high-DPI PNG (base64) icon for any running HWND, executable path, native MSIX `aumid_opt`,
/// `appsfolder:<AUMID>`, or `ms-settings:` URI — guaranteed never to return a blank or generic WindowsApps `.exe` placeholder!
pub fn extract_icon_png_base64(hwnd_opt: Option<isize>, exe_path: &str, aumid_opt: Option<&str>) -> Option<String> {
    let trimmed = exe_path.trim();
    let lower = trimmed.to_ascii_lowercase();

    // 0. Priority #1: Native MSIX / UWP / Store AppUserModelID (`GetApplicationUserModelId`) -> crisp full-color AppsFolder icon!
    if let Some(aumid) = aumid_opt.map(str::trim).filter(|s| !s.is_empty()) {
        let shell_uri = format!(r"shell:AppsFolder\{aumid}");
        if let Some(b64) = extract_shell_path_icon_base64(&shell_uri, 48) {
            return Some(b64);
        }
    }

    // 1. Direct UWP / MSIX / Store AppsFolder AUMID (`appsfolder:...`) or `ms-settings:`
    if let Some(aumid) = trimmed
        .strip_prefix("appsfolder:")
        .or_else(|| trimmed.strip_prefix("APPSFOLDER:"))
    {
        let shell_uri = format!(r"shell:AppsFolder\{}", aumid.trim());
        if let Some(b64) = extract_shell_path_icon_base64(&shell_uri, 48) {
            return Some(b64);
        }
    }
    if lower.starts_with("ms-settings:") {
        if let Some(b64) = extract_shell_path_icon_base64(
            r"shell:AppsFolder\windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel",
            48,
        ) {
            return Some(b64);
        }
    }
    if lower == "wt" || lower == "wt.exe" || lower.ends_with(r"\wt.exe") || lower.ends_with(r"\windowsterminal.exe") {
        if let Some(b64) = extract_shell_path_icon_base64(
            r"shell:AppsFolder\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App",
            48,
        ) {
            return Some(b64);
        }
    }

    // 1b. ACL-protected `\WindowsApps\<PackageFullName>\...` protection:
    //     Read `AppxManifest.xml` logo asset directly & NEVER cache a generic white `.exe` placeholder icon!
    let is_windows_apps_pkg = lower.contains(r"\windowsapps\");
    if is_windows_apps_pkg {
        if let Some(b64) = extract_windowsapps_manifest_logo_base64(trimmed) {
            return Some(b64);
        }
        // Only try live HWND window icon (never SHGetFileInfoW on ACL-protected WindowsApps exe!)
        if let Some(h) = hwnd_opt {
            if let Some((w, h_px, premul)) = extract_icon_bgra(Some(h), "") {
                if let Some(b64) = encode_bgra_to_png_base64(w, h_px, &premul, true) {
                    return Some(b64);
                }
            }
        }
        return None;
    }

    // 2. Resolve bare filenames (`msedge.exe`, `powershell.exe`, `notepad.exe`) to full real paths
    let resolved = resolve_executable_path(trimmed);
    let best_path = resolved.as_deref().unwrap_or(trimmed);

    // 3. For non-UWP-host binaries, try native Windows 11 48x48 IShellItemImageFactory first (sharpest!)
    let is_app_frame_host = best_path
        .to_ascii_lowercase()
        .ends_with(r"\applicationframehost.exe");
    if !best_path.is_empty() && !is_app_frame_host && Path::new(best_path).exists() {
        if let Some(b64) = extract_shell_path_icon_base64(best_path, 48) {
            return Some(b64);
        }
    }

    // 4. Fall back to live HWND icon (handles UWP ApplicationFrameHost & custom PWA window icons!)
    if let Some((w, h, premul)) = extract_icon_bgra(hwnd_opt, best_path) {
        if let Some(b64) = encode_bgra_to_png_base64(w, h, &premul, true) {
            return Some(b64);
        }
    }

    // 5. Final shell fallback on original string (never extract generic ApplicationFrameHost icon!)
    if !best_path.is_empty() && !is_app_frame_host {
        return extract_shell_path_icon_base64(best_path, 48);
    }
    None
}

/// Fallback for MSIX packages under `\WindowsApps\<PackageFullName>\...`:
/// Reads `AppxManifest.xml` to locate `Square44x44Logo` / `Logo` high-DPI PNG assets.
fn extract_windowsapps_manifest_logo_base64(exe_path: &str) -> Option<String> {
    let mut cur = Path::new(exe_path).parent()?;
    let mut pkg_root = None;
    for _ in 0..4 {
        if cur.join("AppxManifest.xml").is_file() {
            pkg_root = Some(cur.to_path_buf());
            break;
        }
        let Some(p) = cur.parent() else { break };
        cur = p;
    }
    let root = pkg_root?;
    let xml = std::fs::read_to_string(root.join("AppxManifest.xml")).ok()?;
    let candidates = [
        extract_xml_attr(&xml, "Square44x44Logo"),
        extract_xml_attr(&xml, "Square150x150Logo"),
        extract_xml_tag(&xml, "Logo"),
    ];
    for rel in candidates.into_iter().flatten() {
        let rel_clean = rel.replace('/', "\\");
        let full = root.join(&rel_clean);
        if let Some(b64) = load_best_scaled_png_base64(&full) {
            return Some(b64);
        }
    }
    None
}

fn extract_xml_attr(xml: &str, attr: &str) -> Option<String> {
    let needle = format!("{attr}=\"");
    let start = xml.find(&needle)? + needle.len();
    let end = xml[start..].find('"')?;
    Some(xml[start..start + end].trim().to_string())
}

fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)?;
    Some(xml[start..start + end].trim().to_string())
}

fn load_best_scaled_png_base64(base_path: &Path) -> Option<String> {
    let parent = base_path.parent()?;
    let stem = base_path.file_stem()?.to_string_lossy().to_string();
    let ext = base_path.extension().and_then(|s| s.to_str()).unwrap_or("png");
    let try_names = [
        format!("{stem}.targetsize-48_altform-unplated.{ext}"),
        format!("{stem}.targetsize-48.{ext}"),
        format!("{stem}.scale-200.{ext}"),
        format!("{stem}.scale-150.{ext}"),
        format!("{stem}.scale-125.{ext}"),
        format!("{stem}.scale-100.{ext}"),
        format!("{stem}.{ext}"),
    ];
    for name in try_names {
        let cand = parent.join(name);
        if cand.is_file() {
            if let Ok(img) = image::open(&cand) {
                let resized = img.resize_exact(48, 48, image::imageops::FilterType::Lanczos3);
                let mut out = Cursor::new(Vec::with_capacity(2048));
                if resized.write_to(&mut out, image::ImageFormat::Png).is_ok() {
                    return Some(base64::engine::general_purpose::STANDARD.encode(out.into_inner()));
                }
            }
        }
    }
    None
}

pub fn encode_bgra_to_png_base64(w: u32, h: u32, bgra: &[u8], premultiplied: bool) -> Option<String> {
    if w == 0 || h == 0 || bgra.len() < (w * h * 4) as usize {
        return None;
    }
    let any_alpha = bgra.as_chunks::<4>().0.iter().any(|px| px[3] != 0);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    let mut visible_pixels = 0usize;
    for px in bgra.as_chunks::<4>().0 {
        let a = if !any_alpha {
            if px[0] != 0 || px[1] != 0 || px[2] != 0 { 255 } else { 0 }
        } else {
            px[3]
        };
        if a >= 16 {
            visible_pixels += 1;
        }
        if premultiplied && a > 0 && a < 255 {
            let inv = 255.0 / a as f32;
            let r = ((px[2] as f32) * inv).min(255.0) as u8;
            let g = ((px[1] as f32) * inv).min(255.0) as u8;
            let b = ((px[0] as f32) * inv).min(255.0) as u8;
            rgba.extend_from_slice(&[r, g, b, a]);
        } else {
            rgba.extend_from_slice(&[px[2], px[1], px[0], a]);
        }
    }
    // Never emit a completely transparent/blank PNG icon!
    if visible_pixels < 12 {
        return None;
    }
    let img = image::RgbaImage::from_raw(w, h, rgba)?;
    let mut out = Cursor::new(Vec::with_capacity(2048));
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(base64::engine::general_purpose::STANDARD.encode(out.into_inner()))
}

/// Activates a UWP / MSIX / Store application via native Windows COM
/// `IApplicationActivationManager::ActivateApplication` (with ShellExecuteW & explorer fallback).
pub fn activate_aumid(aumid: &str, args: &str) -> Result<(), String> {
    let id = aumid.trim();
    if id.is_empty() {
        return Err("Boş uygulama kimliği (AUMID).".into());
    }

    // Primary path: Official Windows COM IApplicationActivationManager (works reliably for Store/MSIX/Electron AUMIDs)
    let com_ok = unsafe {
        let _com = ComGuard::init_sta();
        let mgr_res: windows::core::Result<IApplicationActivationManager> =
            CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER)
                .or_else(|_| CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL));
        if let Ok(mgr) = mgr_res {
            let w_id = HSTRING::from(id);
            let w_args = HSTRING::from(args.trim());
            let args_ptr = if args.trim().is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(w_args.as_ptr())
            };
            mgr.ActivateApplication(&w_id, args_ptr, AO_NONE).is_ok()
        } else {
            false
        }
    };
    if com_ok {
        return Ok(());
    }

    // Secondary path: ShellExecuteW on shell:AppsFolder\<id>
    let shell_uri = format!("shell:AppsFolder\\{id}");
    let w_uri = HSTRING::from(&shell_uri);
    let h = unsafe { ShellExecuteW(None, PCWSTR::null(), &w_uri, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    if h.0 as isize > 32 {
        return Ok(());
    }

    // Final fallback: explorer.exe shell:AppsFolder\<id>
    std::process::Command::new("explorer.exe")
        .arg(&shell_uri)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("MSIX/Store uygulaması başlatılamadı ({id}): {e}"))
}

/// Checks Windows `App Paths` registry keys (HKCU + HKLM) to resolve bare app names like `chrome.exe`.
fn resolve_app_paths_registry(exe_name: &str) -> Option<String> {
    let trimmed = exe_name.trim().trim_matches('"');
    if trimmed.is_empty() || trimmed.contains('\\') || trimmed.contains('/') || trimmed.contains(':') {
        return None;
    }
    query_app_paths_registry(trimmed)
}

/// Deterministically reconstructs a backslash-stripped Windows path such as
/// `C:UsersLenovoAppDataLocalProgramsantigravityAntigravity.exe` by matching actual
/// filesystem directory entries segment-by-segment from the drive root!
pub fn repair_corrupted_windows_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"');
    let bytes = trimmed.as_bytes();
    if bytes.len() < 4 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' {
        return None;
    }
    if Path::new(trimmed).exists() {
        return None;
    }
    if trimmed.contains('\\') || trimmed.contains('/') {
        return None;
    }
    let drive_root = PathBuf::from(format!("{}:\\", trimmed.chars().next()?));
    if !drive_root.is_dir() {
        return None;
    }
    let remainder = &trimmed[2..];
    if remainder.is_empty() {
        return None;
    }

    fn walk_reconstruct(
        dir: &Path,
        rem_lower: &str,
        depth: usize,
        budget: &mut usize,
    ) -> Option<PathBuf> {
        if rem_lower.is_empty() {
            return Some(dir.to_path_buf());
        }
        if depth >= 16 || *budget == 0 {
            return None;
        }
        *budget -= 1;

        let rd = std::fs::read_dir(dir).ok()?;
        let mut candidates: Vec<(String, PathBuf, bool)> = Vec::new();
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.is_empty() {
                continue;
            }
            let name_low = name.to_ascii_lowercase();
            if rem_lower.starts_with(&name_low) {
                let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
                candidates.push((name_low, entry.path(), is_dir));
            }
        }
        candidates.sort_by_key(|a| std::cmp::Reverse(a.0.len()));
        for (name_low, path, is_dir) in candidates {
            let next_rem = &rem_lower[name_low.len()..];
            if next_rem.is_empty() {
                if path.exists() {
                    return Some(path);
                }
            } else if is_dir {
                if let Some(found) = walk_reconstruct(&path, next_rem, depth + 1, budget) {
                    return Some(found);
                }
            }
        }
        None
    }

    let rem_lower = remainder.to_ascii_lowercase();
    let mut budget = 256usize;
    walk_reconstruct(&drive_root, &rem_lower, 0, &mut budget)
        .map(|p| p.to_string_lossy().to_string())
}

/// Returns true if a path points inside the protected `C:\Program Files\WindowsApps\` sandbox
/// where direct `ShellExecuteW` fails with `ERROR_ACCESS_DENIED` and `appsfolder:<AUMID>` must be used.
pub fn is_windows_apps_sandbox_path(path: &str) -> bool {
    let low = path.to_ascii_lowercase();
    low.contains("\\windowsapps\\") || low.contains("/windowsapps/")
}

/// Validates whether an external URI uses a strictly safe allowlisted scheme.
/// Blocks `file:`, `ms-msdt:`, `search-ms:`, `shell:`, `javascript:`, `vbscript:`, `data:`,
/// `cmdrun:`, `reveal:`, `appsfolder:`, and UNC `\\` paths.
pub fn is_safe_external_uri(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 4096 || trimmed.chars().any(|c| c.is_control()) {
        return false;
    }
    if trimmed.starts_with(r"\\") || trimmed.starts_with("//") {
        return false;
    }
    let low = trimmed.to_ascii_lowercase();
    for blocked in [
        "ms-msdt:",
        "search-ms:",
        "shell:",
        "javascript:",
        "vbscript:",
        "data:",
        "file:",
        "hcp:",
        "ms-appinstaller:",
        "cmdrun:",
        "reveal:",
        "appsfolder:",
    ] {
        if low.starts_with(blocked) {
            return false;
        }
    }
    low.starts_with("https://")
        || low.starts_with("http://")
        || low.starts_with("ms-settings:")
        || low.starts_with("ms-screenclip:")
        || low.starts_with("windowsdefender:")
        || low.starts_with("mailto:")
}

/// Isolated execution path for explicit OmniSearch `> <cmd>` commands.
/// Never reachable from untrusted `openUri` or notification toast activation.
pub fn run_quick_shell_command(cmd: &str) -> Result<(), String> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return Err("Boş komut.".into());
    }
    std::process::Command::new("powershell.exe")
        .args(["-NoExit", "-Command", trimmed])
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Komut başlatılamadı: {e}"))
}

/// Safely reveals an existing local file or folder in File Explorer via `SHOpenFolderAndSelectItems`.
pub fn reveal_local_path(raw_path: &str) -> Result<(), String> {
    let p = raw_path.trim().trim_matches('"');
    if p.is_empty() || p.contains('\0') || p.starts_with(r"\\") || p.starts_with("//") {
        return Err("Geçersiz veya ağ yolu (UNC) engellendi.".into());
    }
    let path_obj = Path::new(p);
    if !path_obj.exists() {
        return Err("Dosya veya klasör bulunamadı.".into());
    }
    let canonical = std::fs::canonicalize(path_obj).unwrap_or_else(|_| path_obj.to_path_buf());
    let clean_str = canonical.to_string_lossy();
    let clean_path = clean_str.strip_prefix(r"\\?\").unwrap_or(&clean_str);
    if clean_path.starts_with(r"\\") {
        return Err("UNC ağ yolları engellendi.".into());
    }
    unsafe {
        let _com = ComGuard::init_sta();
        let w_path = HSTRING::from(clean_path);
        let pidl = ILCreateFromPathW(&w_path);
        if pidl.is_null() {
            return Err("Dosya kimliği (PIDL) oluşturulamadı.".into());
        }
        let hr = SHOpenFolderAndSelectItems(pidl, None, 0);
        ILFree(Some(pidl as *const _));
        if hr.is_ok() {
            Ok(())
        } else {
            Err(format!("Dosya Gezgini açılamadı: {hr:?}"))
        }
    }
}

pub(crate) fn looks_like_uri_scheme(target: &str) -> bool {
    let Some((prefix, _)) = target.split_once(':') else {
        return false;
    };
    let bytes = prefix.as_bytes();
    // Single ASCII letter before ':' is a Windows drive letter (e.g. C:\...), not a URI scheme.
    if bytes.len() == 1 && bytes[0].is_ascii_alphabetic() {
        return false;
    }
    !prefix.is_empty()
        && !prefix.contains('\\')
        && !prefix.contains('/')
        && !prefix.contains(char::is_whitespace)
}

/// Full OmniSearch / Dock / Tray launcher supporting `appsfolder:<AUMID>`,
/// `reveal:<path>`, `exe|args`, `.lnk`, `.exe`, `ms-settings:`, `https://`, and folders,
/// returning a detailed `Result<(), String>` so callers can fall back or show feedback!
pub fn launch_target_with_args(raw_target: &str, extra_args: &str) -> Result<(), String> {
    let target = raw_target.trim();
    if target.is_empty() || target.contains('\0') {
        return Err("Boş başlatma hedefi.".into());
    }
    if target.starts_with(r"\\") || target.starts_with("//") {
        return Err("Güvenlik nedeniyle UNC ağ yolları engellendi.".into());
    }

    // 1. UWP / MSIX / Store AppsFolder AUMID (COM IApplicationActivationManager!)
    if let Some(app_id) = target.strip_prefix("appsfolder:").or_else(|| target.strip_prefix("APPSFOLDER:")) {
        return activate_aumid(app_id, extra_args);
    }

    // 2. Isolate `cmdrun:` — never execute arbitrary PowerShell via generic `launch_target`!
    if target.to_ascii_lowercase().starts_with("cmdrun:") {
        return Err("cmdrun hedefi genel başlatıcıda izole edildi.".into());
    }

    // 3. Reveal file in File Explorer (`reveal:<path>`) via safe `SHOpenFolderAndSelectItems`
    if let Some(path) = target.strip_prefix("reveal:") {
        return reveal_local_path(path);
    }

    // 4. Compound `exe|arguments`
    let (exe_raw, combined_args) = if let Some((exe, inline_args)) = target.split_once('|') {
        let a = inline_args.trim();
        let b = extra_args.trim();
        let merged = match (a.is_empty(), b.is_empty()) {
            (true, true) => String::new(),
            (false, true) => a.to_string(),
            (true, false) => b.to_string(),
            (false, false) => format!("{a} {b}"),
        };
        (exe.trim().to_string(), merged)
    } else {
        (target.to_string(), extra_args.trim().to_string())
    };

    if exe_raw.starts_with(r"\\") || exe_raw.starts_with("//") {
        return Err("Güvenlik nedeniyle UNC ağ yolları engellendi.".into());
    }

    // 5. Auto-repair backslash-stripped local paths on the fly if encountered
    let resolved_exe = if let Some(repaired) = repair_corrupted_windows_path(&exe_raw) {
        repaired
    } else {
        exe_raw
    };

    // Enforce strict URI scheme allowlist if target looks like a URI scheme (`scheme:...`)
    if looks_like_uri_scheme(&resolved_exe) && !is_safe_external_uri(&resolved_exe) {
        return Err(format!("Engellenmiş URI şeması: {resolved_exe}"));
    }

    // 6. Standard ShellExecuteW (with working directory if file exists)
    let w_target = HSTRING::from(&resolved_exe);
    let w_args = HSTRING::from(&combined_args);
    let args_ptr = if combined_args.is_empty() {
        PCWSTR::null()
    } else {
        PCWSTR(w_args.as_ptr())
    };
    let w_dir = Path::new(&resolved_exe)
        .parent()
        .filter(|d| d.is_dir())
        .map(|d| HSTRING::from(d.to_string_lossy().as_ref()));
    let dir_ptr = w_dir.as_ref().map_or(PCWSTR::null(), |s| PCWSTR(s.as_ptr()));
    let h = unsafe { ShellExecuteW(None, PCWSTR::null(), &w_target, args_ptr, dir_ptr, SW_SHOWNORMAL) };
    let code = h.0 as isize;
    if code > 32 {
        return Ok(());
    }

    // 7. Bare command fallback via Windows App Paths registry (e.g. `chrome.exe`, `winword.exe`)
    if let Some(reg_path) = resolve_app_paths_registry(&resolved_exe) {
        let w_reg = HSTRING::from(&reg_path);
        let w_rdir = Path::new(&reg_path)
            .parent()
            .filter(|d| d.is_dir())
            .map(|d| HSTRING::from(d.to_string_lossy().as_ref()));
        let rdir_ptr = w_rdir.as_ref().map_or(PCWSTR::null(), |s| PCWSTR(s.as_ptr()));
        let h2 = unsafe { ShellExecuteW(None, PCWSTR::null(), &w_reg, args_ptr, rdir_ptr, SW_SHOWNORMAL) };
        if h2.0 as isize > 32 {
            return Ok(());
        }
    }

    Err(format!(
        "Uygulama başlatılamadı (kod {code}): {resolved_exe}"
    ))
}

/// Backward-compatible boolean launcher wrapper.
pub fn launch_target(raw_target: &str) -> bool {
    launch_target_with_args(raw_target, "").is_ok()
}

/// Native Windows COM Folder Picker (`IFileOpenDialog` + `FOS_PICKFOLDERS`) for `+ Klasör Ekle`!
pub fn pick_folder_dialog(title: &str) -> Option<String> {
    pick_shell_dialog(title, true)
}

/// Native Windows COM File Picker (`IFileOpenDialog`) for `+ Dosya Ekle` / `QR Paylaş`!
pub fn pick_file_dialog(title: &str) -> Option<String> {
    pick_shell_dialog(title, false)
}

/// Native Windows COM Save File Picker (`IFileSaveDialog`) for Backup Export.
pub fn save_file_dialog(title: &str, default_name: &str, filter_label: &str, filter_pattern: &str) -> Option<String> {
    let title_owned = title.to_string();
    let def_owned = default_name.to_string();
    let label_owned = filter_label.to_string();
    let pat_owned = filter_pattern.to_string();
    std::thread::spawn(move || unsafe {
        let _com = ComGuard::init_sta();
        let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let mut opts = dialog.GetOptions().unwrap_or_default();
        opts |= FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT;
        let _ = dialog.SetOptions(opts);
        let w_title = HSTRING::from(title_owned);
        let _ = dialog.SetTitle(&w_title);
        let w_def = HSTRING::from(def_owned);
        let _ = dialog.SetFileName(&w_def);
        if !label_owned.is_empty() && !pat_owned.is_empty() {
            let w_lbl = HSTRING::from(label_owned);
            let w_pat = HSTRING::from(pat_owned);
            let spec = [COMDLG_FILTERSPEC {
                pszName: PCWSTR(w_lbl.as_ptr()),
                pszSpec: PCWSTR(w_pat.as_ptr()),
            }];
            let _ = dialog.SetFileTypes(&spec);
            let _ = dialog.SetDefaultExtension(&HSTRING::from("json"));
        }
        if dialog.Show(None).is_err() {
            return None;
        }
        let item = dialog.GetResult().ok()?;
        let pw = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        pwstr_to_string_and_free(pw)
    })
    .join()
    .ok()
    .flatten()
}

fn pick_shell_dialog(title: &str, folder_only: bool) -> Option<String> {
    let title_owned = title.to_string();
    // Run on dedicated STA thread so COM dialog never clashes with WebView2 pump!
    std::thread::spawn(move || unsafe {
        let _com = ComGuard::init_sta();
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let mut opts = dialog.GetOptions().unwrap_or_default();
        opts |= FOS_FORCEFILESYSTEM;
        if folder_only {
            opts |= FOS_PICKFOLDERS;
        }
        let _ = dialog.SetOptions(opts);
        let w_title = HSTRING::from(title_owned);
        let _ = dialog.SetTitle(&w_title);
        if dialog.Show(None).is_err() {
            return None;
        }
        let item = dialog.GetResult().ok()?;
        let pw = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        pwstr_to_string_and_free(pw)
    })
    .join()
    .ok()
    .flatten()
}

pub fn friendly_folder_name(path: &str) -> String {
    let p = Path::new(path);
    let name = p.file_name().and_then(|s| s.to_str()).unwrap_or(path);
    match name.to_ascii_lowercase().as_str() {
        "desktop" => "Masaüstü".into(),
        "downloads" => "İndirilenler".into(),
        "documents" => "Belgeler".into(),
        "pictures" => "Resimler".into(),
        "videos" => "Videolar".into(),
        "music" => "Müzik".into(),
        _ => name.to_string(),
    }
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderEntryDto {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_label: String,
    pub ext: String,
}

pub fn read_folder_stack_entries_full(folder_path: &str, limit: usize) -> Vec<FolderEntryDto> {
    let dir = Path::new(folder_path);
    let mut items = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return items;
    };
    for ent in rd.flatten().take(1024) {
        let p = ent.path();
        let name = ent.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name.eq_ignore_ascii_case("desktop.ini") || name.eq_ignore_ascii_case("thumbs.db") {
            continue;
        }
        let meta = ent.metadata().ok();
        let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
        let size_label = if is_dir {
            "Klasör".into()
        } else {
            format_size(meta.map(|m| m.len()).unwrap_or(0))
        };
        let ext = if is_dir {
            "dir".into()
        } else {
            p.extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase()
        };
        items.push(FolderEntryDto {
            name,
            path: p.to_string_lossy().to_string(),
            is_dir,
            size_label,
            ext,
        });
    }
    items.sort_by_key(|a| (!a.is_dir, a.name.to_ascii_lowercase()));
    items.truncate(limit.max(1));
    items
}

/// Checks whether Project Aurora is registered in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
pub fn is_startup_enabled() -> bool {
    unsafe {
        let sub = HSTRING::from(r"Software\Microsoft\Windows\CurrentVersion\Run");
        let val = HSTRING::from("ProjectAurora");
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &sub, 0, KEY_READ, &mut hkey).is_err() {
            return false;
        }
        let mut sz = 0u32;
        let ok = RegQueryValueExW(hkey, &val, None, None, None, Some(&mut sz)).is_ok() && sz > 2;
        let _ = RegCloseKey(hkey);
        ok
    }
}

/// Registers or removes Project Aurora from Windows User Startup cleanly (zero UAC).
pub fn set_startup_enabled(enabled: bool) -> bool {
    unsafe {
        let sub = HSTRING::from(r"Software\Microsoft\Windows\CurrentVersion\Run");
        let val = HSTRING::from("ProjectAurora");
        let mut hkey = HKEY::default();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &sub,
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .is_err()
        {
            return false;
        }
        let ok = if enabled {
            if let Ok(exe) = std::env::current_exe() {
                let cmd = format!("\"{}\"", exe.to_string_lossy());
                let wide: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
                let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
                RegSetValueExW(hkey, &val, 0, REG_SZ, Some(bytes)).is_ok()
            } else {
                false
            }
        } else {
            let res = RegDeleteValueW(hkey, &val);
            res.is_ok() || res == ERROR_FILE_NOT_FOUND
        };
        let _ = RegCloseKey(hkey);
        ok
    }
}

/// Converts a Drop Shelf image file (`png` / `jpg` / `bmp`) next to the original file.
pub fn convert_image_file(src_path: &str, target_format: &str) -> Result<String, String> {
    let src = Path::new(src_path);
    if !src.is_file() {
        return Err("Dosya bulunamadı".into());
    }
    let img = image::open(src).map_err(|e| format!("Görsel açılamadı: {e}"))?;
    let (ext, fmt) = match target_format.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => ("jpg", image::ImageFormat::Jpeg),
        "bmp" => ("bmp", image::ImageFormat::Bmp),
        _ => ("png", image::ImageFormat::Png),
    };
    let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("converted");
    let parent = src.parent().unwrap_or_else(|| Path::new("."));
    let out = parent.join(format!("{stem}_aurora.{ext}"));
    if fmt == image::ImageFormat::Jpeg {
        img.to_rgb8().save_with_format(&out, fmt).map_err(|e| e.to_string())?;
    } else {
        img.save_with_format(&out, fmt).map_err(|e| e.to_string())?;
    }
    Ok(out.to_string_lossy().to_string())
}

/// Generates a crisp inline SVG markup for LAN QR AirDrop (matches `CrownScript`'s `qrShare.svg`).
pub fn render_qr_svg(modules: &[bool], size: usize) -> String {
    let Some(cell_count) = size.checked_mul(size) else {
        return String::new();
    };
    if size == 0 || modules.len() < cell_count {
        return String::new();
    }
    let quiet = 2usize;
    let total = size + quiet * 2;
    let mut path = String::with_capacity(size * size * 8);
    for r in 0..size {
        for c in 0..size {
            if modules[r * size + c] {
                path.push_str(&format!("M{},{}h1v1h-1z", c + quiet, r + quiet));
            }
        }
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {total} {total}\" shape-rendering=\"crispEdges\"><rect width=\"{total}\" height=\"{total}\" fill=\"#FFFFFF\" rx=\"1\"/><path d=\"{path}\" fill=\"#0A0F1D\"/></svg>"
    )
}

pub fn open_recycle_bin() {
    let w = HSTRING::from("shell:RecycleBinFolder");
    unsafe {
        let _ = ShellExecuteW(None, PCWSTR::null(), &w, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

pub fn open_task_view() {
    send_key_combo(&[VK_LWIN, VK_TAB]);
}

/// Opens Windows 11's native Notification Center (Win+N) reliably with zero duplicate toasts.
pub fn open_windows_notification_center() {
    send_key_combo(&[VK_LWIN, VIRTUAL_KEY(b'N' as u16)]);
}

pub fn create_virtual_desktop() {
    send_key_combo(&[VK_LWIN, VK_CONTROL, VIRTUAL_KEY(b'D' as u16)]);
}

/// Computes `(move_right, bounded_steps)` for switching from `current` to `target` virtual desktop.
pub fn compute_virtual_desktop_steps(current: u32, target: u32) -> (bool, u32) {
    if current == target {
        return (true, 0);
    }
    let steps = current.abs_diff(target).min(16);
    (target > current, steps)
}

/// Switches Windows Virtual Desktop from `current` index to `target` index using safe,
/// bounded, non-blocking `Ctrl+Win+Left/Right` stepping via a single atomic `SendInput` batch.
pub fn switch_virtual_desktop_to_index(current: u32, target: u32) {
    let (move_right, steps) = compute_virtual_desktop_steps(current, target);
    if steps == 0 {
        return;
    }
    let arrow = if move_right { VK_RIGHT } else { VK_LEFT };
    let make = |vk: VIRTUAL_KEY, up: bool, extended: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: match (up, extended) {
                    (false, false) => Default::default(),
                    (true, false) => KEYEVENTF_KEYUP,
                    (false, true) => KEYEVENTF_EXTENDEDKEY,
                    (true, true) => KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP,
                },
                ..Default::default()
            },
        },
    };
    let mut seq = Vec::with_capacity(4 + (steps as usize) * 2);
    seq.push(make(VK_CONTROL, false, false));
    seq.push(make(VK_LWIN, false, false));
    for _ in 0..steps {
        seq.push(make(arrow, false, true));
        seq.push(make(arrow, true, true));
    }
    seq.push(make(VK_LWIN, true, false));
    seq.push(make(VK_CONTROL, true, false));
    unsafe {
        let _ = SendInput(&seq, std::mem::size_of::<INPUT>() as i32);
    }
}

pub fn send_ctrl_v_paste() {
    send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'V' as u16)]);
}

fn send_key_combo(keys: &[VIRTUAL_KEY]) {
    let make = |vk: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() },
                ..Default::default()
            },
        },
    };
    let mut seq = Vec::with_capacity(keys.len() * 2);
    for &k in keys {
        seq.push(make(k, false));
    }
    for &k in keys.iter().rev() {
        seq.push(make(k, true));
    }
    unsafe {
        let _ = SendInput(&seq, std::mem::size_of::<INPUT>() as i32);
    }
}

/// Extracts an active progress percentage (`0..=100`) from window titles like `"Copying... 42%"`.
pub fn extract_title_progress_percent(title: &str) -> Option<u8> {
    let bytes = title.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'%' && i > 0 {
            let mut start = i;
            while start > 0 && bytes[start - 1].is_ascii_digit() {
                start -= 1;
            }
            if start < i {
                if let Ok(v) = title[start..i].parse::<u16>() {
                    if v <= 100 {
                        return Some(v as u8);
                    }
                }
            }
        }
    }
    None
}

/// Reads CF_DIB clipboard image if present and returns `(width, height, png_bytes, thumb_base64)`.
pub fn try_get_clipboard_image_png() -> Option<(i32, i32, Vec<u8>, String)> {
    const CF_DIB: u32 = 8;
    const BI_RGB_U32: u32 = 0;
    const BI_BITFIELDS_U32: u32 = 3;

    let copied = unsafe {
        if !open_clipboard_retry() {
            return None;
        }
        let copied_opt = GetClipboardData(CF_DIB).ok().and_then(|h| {
            let hglob = HGLOBAL(h.0);
            let dib_size = GlobalSize(hglob);
            if dib_size == 0 || dib_size < std::mem::size_of::<BITMAPINFOHEADER>() {
                return None;
            }
            let ptr = GlobalLock(hglob) as *const u8;
            if ptr.is_null() {
                return None;
            }
            let hdr = std::ptr::read_unaligned(ptr as *const BITMAPINFOHEADER);
            let w = hdr.biWidth;
            let h_abs = hdr.biHeight.abs();
            let top_down = hdr.biHeight < 0;
            let bpp = hdr.biBitCount;
            let compression = hdr.biCompression;
            let bi_size = hdr.biSize as usize;

            let out = if w > 0
                && w <= 4096
                && h_abs > 0
                && h_abs <= 4096
                && (bpp == 24 || bpp == 32)
                && bi_size >= std::mem::size_of::<BITMAPINFOHEADER>()
                && bi_size <= dib_size
                && (compression == BI_RGB_U32 || compression == BI_BITFIELDS_U32)
                && hdr.biClrUsed <= 256
            {
                let mask_bytes = if compression == BI_BITFIELDS_U32
                    && bi_size == std::mem::size_of::<BITMAPINFOHEADER>()
                {
                    12usize
                } else {
                    0usize
                };
                let palette_bytes = (hdr.biClrUsed as usize).saturating_mul(4);
                let header_bytes = bi_size
                    .checked_add(mask_bytes)
                    .and_then(|v| v.checked_add(palette_bytes));
                let stride = (w as usize)
                    .checked_mul(bpp as usize)
                    .map(|bits| bits.div_ceil(32) * 4);
                let pixel_bytes = stride.and_then(|s| s.checked_mul(h_abs as usize));
                let required = header_bytes.and_then(|hb| pixel_bytes.and_then(|pb| hb.checked_add(pb)));
                if let (Some(hb), Some(pb), Some(req), Some(stride_val)) =
                    (header_bytes, pixel_bytes, required, stride)
                {
                    if dib_size >= req {
                        let raw_pixels = std::slice::from_raw_parts(ptr.add(hb), pb).to_vec();
                        Some((w, h_abs, top_down, bpp, stride_val, raw_pixels))
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };
            let _ = GlobalUnlock(hglob);
            out
        });
        let _ = CloseClipboard();
        copied_opt
    };

    let (w, h_abs, top_down, bpp, stride, raw_pixels) = copied?;
    let w_usize = w as usize;
    let h_usize = h_abs as usize;
    let bytes_per_px = (bpp as usize) / 8;
    let mut rgba = vec![0u8; w_usize.checked_mul(h_usize)?.checked_mul(4)?];
    for y in 0..h_usize {
        let sy = if top_down { y } else { h_usize - 1 - y };
        let row = &raw_pixels[sy * stride..sy * stride + w_usize * bytes_per_px];
        for x in 0..w_usize {
            let dst_i = (y * w_usize + x) * 4;
            let src_i = x * bytes_per_px;
            rgba[dst_i] = row[src_i + 2];
            rgba[dst_i + 1] = row[src_i + 1];
            rgba[dst_i + 2] = row[src_i];
            rgba[dst_i + 3] = 255;
        }
    }
    let img = image::RgbaImage::from_raw(w as u32, h_abs as u32, rgba)?;
    let dyn_img = image::DynamicImage::ImageRgba8(img);
    let mut full_png = Cursor::new(Vec::new());
    dyn_img.write_to(&mut full_png, image::ImageFormat::Png).ok()?;
    let thumb = dyn_img.thumbnail(140, 84);
    let mut thumb_png = Cursor::new(Vec::new());
    thumb.write_to(&mut thumb_png, image::ImageFormat::Png).ok()?;
    let thumb_b64 = base64::engine::general_purpose::STANDARD.encode(thumb_png.into_inner());
    Some((w, h_abs, full_png.into_inner(), thumb_b64))
}

/// Ensures unique deduplicated folder list with friendly default fallback (`Documents`) if empty.
pub fn effective_dock_folders(configured: Option<&[String]>) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    if let Some(paths) = configured {
        for p in paths {
            let trimmed = p.trim();
            if !trimmed.is_empty() && Path::new(trimmed).is_dir() && seen.insert(trimmed.to_ascii_lowercase()) {
                out.push(trimmed.to_string());
            }
        }
    }
    if out.is_empty() {
        if let Some(up) = std::env::var_os("USERPROFILE") {
            let docs = PathBuf::from(up).join("Documents");
            if docs.is_dir() {
                out.push(docs.to_string_lossy().to_string());
            }
        }
    }
    out.truncate(4);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_contains_settings_tools_and_apps() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let items = build_full_installed_app_catalog(false);
        assert!(items.len() >= 48, "Expected at least 48 settings/tools/apps, got {}", items.len());
        assert!(items.iter().any(|a| a.kind == "setting"), "Missing Windows 11 Settings entries");
        assert!(items.iter().any(|a| a.kind == "tool"), "Missing Windows Admin Tools entries");
        assert!(items.iter().any(|a| a.kind == "app"), "Missing installed apps from AppsFolder/StartMenu");
    }

    #[test]
    fn title_progress_and_helpers_work() {
        assert_eq!(extract_title_progress_percent("Downloading 74% — Chrome"), Some(74));
        assert_eq!(extract_title_progress_percent("Project Aurora"), None);
        assert_eq!(friendly_folder_name(r"C:\Users\Demo\Documents"), "Belgeler");
        assert_eq!(friendly_folder_name(r"C:\Users\Demo\Downloads"), "İndirilenler");
        let svg = render_qr_svg(&[true, false, false, true], 2);
        assert!(svg.starts_with("<svg") && svg.contains("<rect"));
        assert_eq!(compute_virtual_desktop_steps(1, 1), (true, 0));
        assert_eq!(compute_virtual_desktop_steps(1, 4), (true, 3));
        assert_eq!(compute_virtual_desktop_steps(5, 2), (false, 3));
        assert_eq!(compute_virtual_desktop_steps(0, 999), (true, 16));
    }

    #[test]
    fn external_uri_allowlist_blocks_dangerous_schemes_and_unc() {
        assert!(is_safe_external_uri("ms-settings:bluetooth"));
        assert!(is_safe_external_uri("https://github.com/MuharremDidici/ProjectAurora"));
        assert!(is_safe_external_uri("mailto:team@aurora.local"));
        assert!(!is_safe_external_uri("ms-msdt:id PCWDiagnostic"));
        assert!(!is_safe_external_uri("search-ms:query=secret"));
        assert!(!is_safe_external_uri("shell:AppsFolder"));
        assert!(!is_safe_external_uri("javascript:alert(1)"));
        assert!(!is_safe_external_uri("file:///C:/Windows/System32/cmd.exe"));
        assert!(!is_safe_external_uri("cmdrun:calc"));
        assert!(!is_safe_external_uri(r"\\attacker-smb\share\payload.exe"));
    }
}
