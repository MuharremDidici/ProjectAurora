use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};

use aurora_core::InstalledAppEntry;
use base64::Engine;
use windows::core::{w, Interface, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, HGLOBAL, SIZE};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC,
};
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE,
    REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
    VIRTUAL_KEY, VK_CONTROL, VK_LEFT, VK_LWIN, VK_RIGHT, VK_TAB,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    ApplicationActivationManager, BHID_EnumItems, FOLDERID_AppsFolder, FileOpenDialog,
    FileSaveDialog, IApplicationActivationManager, IEnumShellItems, IFileOpenDialog,
    IFileSaveDialog, ILCreateFromPathW, ILFree, IShellItem, IShellItemImageFactory,
    SHCreateItemFromParsingName, SHGetFileInfoW, SHGetKnownFolderItem, SHOpenFolderAndSelectItems,
    ShellExecuteExW, ShellExecuteW, AO_NONE, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT,
    FOS_PICKFOLDERS, KF_FLAG_DEFAULT, SEE_MASK_INVOKEIDLIST, SHELLEXECUTEINFOW, SHFILEINFOW,
    SHGFI_ICON, SHGFI_LARGEICON, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY,
    SIGDN_PARENTRELATIVEPARSING, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, GetIconInfo, HICON, ICONINFO, SW_SHOW, SW_SHOWNORMAL,
};

use crate::productivity::{format_size, open_clipboard_retry};
use crate::windows_catalog::extract_icon_bgra;

/// Raw premultiplied-alpha BGRA pixel buffer for direct GPU upload into `aurora-render::IconAtlas`
/// (`DXGI_FORMAT_B8G8R8A8_UNORM`, `D2D1_ALPHA_MODE_PREMULTIPLIED`) with zero PNG/base64 overhead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BgraIcon {
    pub width: u32,
    pub height: u32,
    /// Top-down premultiplied BGRA pixels (`width * height * 4` bytes; `b, g, r <= a`).
    pub pixels: Vec<u8>,
}

impl BgraIcon {
    #[inline]
    pub fn byte_len(&self) -> usize {
        self.pixels.len()
    }

    #[inline]
    pub fn is_valid(&self) -> bool {
        self.width > 0
            && self.height > 0
            && (self.width as usize)
                .checked_mul(self.height as usize)
                .and_then(|px| px.checked_mul(4))
                == Some(self.pixels.len())
    }
}

struct ComGuard(bool);

impl ComGuard {
    unsafe fn init_sta() -> Self {
        // SAFETY: Initializes an STA COM apartment on the calling thread; `hr.is_ok()` covers
        // both `S_OK` and `S_FALSE` (both require balanced `CoUninitialize`), while `RPC_E_CHANGED_MODE`
        // returns `Err` and must not uninitialize.
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self(hr.is_ok())
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: Balanced with the successful `CoInitializeEx` call on this thread.
            unsafe { CoUninitialize() };
        }
    }
}

/// Deterministic RAII guard for owned GDI `HBITMAP` handles.
struct OwnedHbitmap(HBITMAP);

impl OwnedHbitmap {
    #[inline]
    fn new(hbm: HBITMAP) -> Option<Self> {
        if hbm.0.is_null() {
            None
        } else {
            Some(Self(hbm))
        }
    }

    #[inline]
    fn raw(&self) -> HBITMAP {
        self.0
    }
}

impl Drop for OwnedHbitmap {
    fn drop(&mut self) {
        if !self.0 .0.is_null() {
            // SAFETY: `self.0` is an owned GDI bitmap handle not currently selected into any DC.
            unsafe {
                let _ = DeleteObject(self.0);
            }
        }
    }
}

/// Deterministic RAII guard for owned memory `HDC` handles created via `CreateCompatibleDC`.
struct OwnedHdc(HDC);

impl OwnedHdc {
    #[inline]
    fn new_memory_dc() -> Option<Self> {
        // SAFETY: `CreateCompatibleDC(None)` allocates a screen-compatible memory DC owned by caller.
        let hdc = unsafe { CreateCompatibleDC(None) };
        if hdc.0.is_null() {
            None
        } else {
            Some(Self(hdc))
        }
    }

    #[inline]
    fn raw(&self) -> HDC {
        self.0
    }
}

impl Drop for OwnedHdc {
    fn drop(&mut self) {
        if !self.0 .0.is_null() {
            // SAFETY: `self.0` was created via `CreateCompatibleDC` and is exclusively owned.
            unsafe {
                let _ = DeleteDC(self.0);
            }
        }
    }
}

/// Deterministic RAII guard for owned Win32 `HICON` handles returned by `SHGetFileInfoW`.
struct OwnedHicon(HICON);

impl OwnedHicon {
    #[inline]
    fn new(hicon: HICON) -> Option<Self> {
        if hicon.0.is_null() {
            None
        } else {
            Some(Self(hicon))
        }
    }

    #[inline]
    fn raw(&self) -> HICON {
        self.0
    }
}

impl Drop for OwnedHicon {
    fn drop(&mut self) {
        if !self.0 .0.is_null() {
            // SAFETY: `self.0` is an owned icon handle created by `SHGetFileInfoW`.
            unsafe {
                let _ = DestroyIcon(self.0);
            }
        }
    }
}

/// Deterministic RAII guard for owned Win32 registry `HKEY` handles.
struct OwnedHkey(HKEY);

impl OwnedHkey {
    fn open_read(root: HKEY, subkey: &str) -> Option<Self> {
        let wide = HSTRING::from(subkey);
        Self::open_read_wide(root, PCWSTR(wide.as_ptr()))
    }

    fn open_read_wide(root: HKEY, subkey: PCWSTR) -> Option<Self> {
        let mut hk = HKEY::default();
        // SAFETY: `subkey` is a valid NUL-terminated UTF-16 string; returned `hk` is closed on Drop.
        if unsafe { RegOpenKeyExW(root, subkey, 0, KEY_READ, &mut hk) }.is_ok() && !hk.is_invalid()
        {
            Some(Self(hk))
        } else {
            None
        }
    }

    #[inline]
    fn raw(&self) -> HKEY {
        self.0
    }
}

impl Drop for OwnedHkey {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is an owned `HKEY` opened via `RegOpenKeyExW`.
            unsafe {
                let _ = RegCloseKey(self.0);
            }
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

const PRIORITY_KEYWORDS_LOWER: &[&str] = &[
    "dosya gezgini",
    "brave",
    "chrome",
    "opera",
    "firefox",
    "edge",
    "chatgpt",
    "claude",
    "visual studio",
    "code",
    "antigravity",
    "android studio",
    "cursor",
    "discord",
    "spotify",
    "steam",
    "teams",
    "whatsapp",
    "telegram",
    "ayarlar",
    "görev yöneticisi",
    "ekran alıntısı",
    "hesap makinesi",
    "not defteri",
    "powershell",
    "terminal",
    "fotoğraflar",
    "microsoft store",
    "word",
    "excel",
    "powerpoint",
    "paint",
];

const BUILTIN_SETTINGS_AND_TOOLS: &[(&str, &str, &str, &str, &str)] = &[
    (
        "Dosya Gezgini",
        "explorer.exe",
        "Sistem",
        "file explorer klasor dosyalar bilgisayarim this pc",
        "app",
    ),
    (
        "Windows Ayarları",
        "ms-settings:",
        "Ayarlar",
        "settings sistem ayarlar denetim",
        "setting",
    ),
    (
        "Görev Yöneticisi",
        "taskmgr.exe",
        "Sistem",
        "task manager performans cpu ram islemler",
        "tool",
    ),
    (
        "Ekran Alıntısı Al",
        "ms-screenclip:",
        "Araçlar",
        "snipping tool screenshot ekran goruntusu kirp",
        "tool",
    ),
    (
        "Hesap Makinesi",
        "calc.exe",
        "Araçlar",
        "calculator hesapla matematik",
        "app",
    ),
    (
        "Not Defteri",
        "notepad.exe",
        "Araçlar",
        "notepad metin not text",
        "app",
    ),
    ("Paint", "mspaint.exe", "Araçlar", "resim cizim boya", "app"),
    (
        "Denetim Masası",
        "control.exe",
        "Sistem",
        "control panel klasik ayarlar",
        "tool",
    ),
    (
        "Komut İstemi (CMD)",
        "cmd.exe",
        "Geliştirme",
        "command prompt terminal konsol",
        "tool",
    ),
    (
        "PowerShell",
        "powershell.exe",
        "Geliştirme",
        "terminal ps komut kabuk",
        "tool",
    ),
    (
        "Windows Terminal",
        "wt.exe",
        "Geliştirme",
        "terminal powershell cmd wt",
        "app",
    ),
    (
        "Ekran & Çözünürlük Ayarları",
        "ms-settings:display",
        "Ayarlar",
        "monitor parlaklik cozunurluk olcek gece isigi hdr hz",
        "setting",
    ),
    (
        "Ses & Mikrofon Ayarları",
        "ms-settings:sound",
        "Ayarlar",
        "audio hoparlor kulaklik mikrofon volume ses",
        "setting",
    ),
    (
        "Wi-Fi & Kablosuz Ağ",
        "ms-settings:network-wifi",
        "Ayarlar",
        "internet wifi kablosuz ag baglanti",
        "setting",
    ),
    (
        "Ağ ve İnternet Ayarları",
        "ms-settings:network-status",
        "Ayarlar",
        "ethernet lan dns ip network",
        "setting",
    ),
    (
        "Bluetooth ve Cihazlar",
        "ms-settings:bluetooth",
        "Ayarlar",
        "kulaklik fare klavye eslestir bluetooth",
        "setting",
    ),
    (
        "Yüklü Uygulamalar & Kaldır",
        "ms-settings:appsfeatures",
        "Ayarlar",
        "program kaldir apps features uninstall",
        "setting",
    ),
    (
        "Başlangıç Uygulamaları",
        "ms-settings:startupapps",
        "Ayarlar",
        "startup acilis otomatik baslat",
        "setting",
    ),
    (
        "Depolama & Disk Alanı",
        "ms-settings:storagesense",
        "Ayarlar",
        "storage disk temizle alan ssd",
        "setting",
    ),
    (
        "Güç, Uyku ve Pil",
        "ms-settings:powersleep",
        "Ayarlar",
        "battery power uyku ekran suresi enerji",
        "setting",
    ),
    (
        "Windows Update (Güncelleme)",
        "ms-settings:windowsupdate",
        "Ayarlar",
        "guncelleme update yama",
        "setting",
    ),
    (
        "Kişiselleştirme & Duvar Kağıdı",
        "ms-settings:personalization",
        "Ayarlar",
        "wallpaper arka plan tema personalization",
        "setting",
    ),
    (
        "Renkler & Koyu/Açık Mod",
        "ms-settings:colors",
        "Ayarlar",
        "dark light tema renk accent",
        "setting",
    ),
    (
        "Saat, Tarih ve Dil",
        "ms-settings:dateandtime",
        "Ayarlar",
        "clock time saat tarih bolge klavye dil",
        "setting",
    ),
    (
        "Fare & Dokunmatik Yüzey",
        "ms-settings:mousetouchpad",
        "Ayarlar",
        "mouse imlec hiz touchpad",
        "setting",
    ),
    (
        "Gizlilik ve Güvenlik",
        "ms-settings:privacy",
        "Ayarlar",
        "privacy kamera mikrofon konum izin",
        "setting",
    ),
    (
        "Windows Güvenliği (Defender)",
        "windowsdefender:",
        "Ayarlar",
        "antivirus virus guvenlik duvari firewall",
        "setting",
    ),
    (
        "Sistem Hakkında (Özellikler)",
        "ms-settings:about",
        "Ayarlar",
        "about bilgisayar adi ram islemci sistem ozellikleri",
        "setting",
    ),
    (
        "Bildirim Ayarları",
        "ms-settings:notifications",
        "Ayarlar",
        "notifications odak rahatsiz etme",
        "setting",
    ),
    (
        "VPN Ayarları",
        "ms-settings:network-vpn",
        "Ayarlar",
        "vpn baglanti ozel ag",
        "setting",
    ),
    (
        "Proxy Ayarları",
        "ms-settings:network-proxy",
        "Ayarlar",
        "proxy vekil sunucu",
        "setting",
    ),
    (
        "Oyun Modu",
        "ms-settings:gaming-gamemode",
        "Ayarlar",
        "game mode oyun performans",
        "setting",
    ),
    (
        "Geliştirici Ayarları",
        "ms-settings:developers",
        "Ayarlar",
        "developer mode gelistirici sudo",
        "setting",
    ),
    (
        "Varsayılan Uygulamalar",
        "ms-settings:defaultapps",
        "Ayarlar",
        "default browser varsayilan tarayici",
        "setting",
    ),
    (
        "Yazıcılar ve Tarayıcılar",
        "ms-settings:printers",
        "Ayarlar",
        "printer yazici tarayici",
        "setting",
    ),
    (
        "Hesaplar ve Oturum",
        "ms-settings:yourinfo",
        "Ayarlar",
        "account hesap parola pin",
        "setting",
    ),
    (
        "Cihaz Yöneticisi",
        "devmgmt.msc",
        "Sistem",
        "device manager surucu driver donanim",
        "tool",
    ),
    (
        "Hizmetler (Services)",
        "services.msc",
        "Sistem",
        "services servisler arka plan",
        "tool",
    ),
    (
        "Disk Yönetimi",
        "diskmgmt.msc",
        "Sistem",
        "disk management bolum partition surucu",
        "tool",
    ),
    (
        "Kayıt Defteri (Regedit)",
        "regedit.exe",
        "Sistem",
        "registry editor kayit defteri",
        "tool",
    ),
    (
        "Sistem Bilgisi (msinfo32)",
        "msinfo32.exe",
        "Sistem",
        "system information bios anakart donanim",
        "tool",
    ),
    (
        "DirectX Tanılama (dxdiag)",
        "dxdiag.exe",
        "Sistem",
        "gpu ekran karti directx",
        "tool",
    ),
    (
        "Program Ekle veya Kaldır",
        "appwiz.cpl",
        "Sistem",
        "klasik program kaldir",
        "tool",
    ),
    (
        "Ağ Bağlantıları (ncpa.cpl)",
        "ncpa.cpl",
        "Sistem",
        "adapter ethernet wifi dns",
        "tool",
    ),
    (
        "Uzak Masaüstü (RDP)",
        "mstsc.exe",
        "Araçlar",
        "remote desktop uzak baglanti rdp",
        "tool",
    ),
    (
        "Kaynak İzleyici",
        "resmon.exe",
        "Sistem",
        "resource monitor cpu disk ag izle",
        "tool",
    ),
    (
        "Windows Sürümü (winver)",
        "winver.exe",
        "Sistem",
        "build version surum",
        "tool",
    ),
    (
        "Ortam Değişkenleri",
        "rundll32.exe|sysdm.cpl,EditEnvironmentVariables",
        "Geliştirme",
        "path environment variables env",
        "tool",
    ),
    (
        "Olay Görüntüleyicisi",
        "eventvwr.msc",
        "Sistem",
        "event viewer olay gunlugu loglar eventvwr",
        "tool",
    ),
    (
        "Disk Temizleme",
        "cleanmgr.exe",
        "Sistem",
        "disk cleanup temizle cleanmgr depolama",
        "tool",
    ),
    (
        "Sistem Yapılandırması",
        "msconfig.exe",
        "Sistem",
        "system configuration msconfig baslangic boot",
        "tool",
    ),
];

const OMNI_EXTRA_NOISE_KEYWORDS: &[&str] = &[
    "faq",
    "online scores",
    "support center",
    "module docs",
    "manuals",
    "website",
    "install additional",
    "scores comparative",
];

/// Returns `true` when an app/shortcut entry is web/documentation/uninstaller noise that
/// Windows Search hides from top application results.
pub(crate) fn is_omni_app_noise(name: &str, target: &str) -> bool {
    let low_name = name.trim().to_ascii_lowercase();
    let low_target = target.trim().to_ascii_lowercase();
    if low_name.len() < 2 || low_name.starts_with('$') {
        return true;
    }
    if NOISE_KEYWORDS.iter().any(|k| low_name.contains(k))
        || OMNI_EXTRA_NOISE_KEYWORDS
            .iter()
            .any(|k| low_name.contains(k))
    {
        return true;
    }
    let stripped = low_target
        .strip_prefix("appsfolder:")
        .unwrap_or(&low_target);
    if stripped.starts_with("http://")
        || stripped.starts_with("https://")
        || stripped.starts_with("mailto:")
    {
        return true;
    }
    for ext in [".html", ".htm", ".chm", ".pdf", ".txt"] {
        if stripped.ends_with(ext) {
            return true;
        }
    }
    false
}

/// Builds clean bilingual (Turkish + English) searchable aliases without leaking raw
/// `Microsoft.AutoGenerated.{GUID}` or `!App` AUMID strings into OmniSearch scoring.
pub(crate) fn clean_app_keywords(name: &str, target: &str) -> String {
    let mut parts: Vec<&str> = Vec::with_capacity(4);
    let norm_name = aurora_core::normalize_tr(name);
    let stripped = target
        .trim()
        .strip_prefix("appsfolder:")
        .or_else(|| target.trim().strip_prefix("APPSFOLDER:"))
        .unwrap_or(target.trim());
    let low_t = stripped.to_ascii_lowercase();

    let is_exe_path = low_t.ends_with(".exe")
        && !low_t.starts_with("microsoft.autogenerated.")
        && !stripped.contains('!');
    let stem_buf;
    if is_exe_path {
        let norm_p = stripped.replace('/', "\\");
        let fname = norm_p.rsplit('\\').next().unwrap_or(stripped);
        let stem = &fname[..fname.len().saturating_sub(4)];
        if stem.len() >= 2 && !stem.eq_ignore_ascii_case("app") {
            stem_buf = stem.to_ascii_lowercase();
            parts.push(stem_buf.as_str());
        }
    }

    for (needle, aliases) in [
        ("hesap makinesi", "calculator calc matematik"),
        ("calculator", "hesap makinesi calc"),
        ("not defteri", "notepad metin note"),
        ("notepad", "not defteri metin"),
        ("ayarlar", "settings sistem ayar"),
        ("settings", "ayarlar sistem"),
        ("fotograflar", "photos galeri resim"),
        ("photos", "fotograflar galeri"),
        ("ekran alintisi", "snipping tool screenshot ekran goruntusu"),
        ("snipping tool", "ekran alintisi screenshot"),
        ("buyutec", "magnify magnifier yakinlastir"),
        ("magnifier", "buyutec magnify"),
        ("ekran okuyucusu", "narrator sesli okuma"),
        ("narrator", "ekran okuyucusu"),
        ("ekran klavyesi", "osk on-screen keyboard klavye"),
        ("on-screen keyboard", "ekran klavyesi osk"),
        ("olay goruntuleyicisi", "eventvwr event viewer loglar"),
        ("event viewer", "olay goruntuleyicisi eventvwr"),
        ("gorev yoneticisi", "taskmgr task manager performans"),
        ("task manager", "gorev yoneticisi taskmgr"),
        ("denetim masasi", "control panel klasik ayarlar"),
        ("control panel", "denetim masasi"),
        ("microsoft store", "store magaza uwp"),
        ("kamera", "camera webcam"),
        ("camera", "kamera webcam"),
        ("saat", "clock alarm kronometre"),
        ("hava durumu", "weather forecast"),
        ("dosya gezgini", "explorer file klasor"),
        ("file explorer", "dosya gezgini explorer"),
        ("komut istemi", "cmd command prompt terminal"),
        ("command prompt", "komut istemi cmd"),
        ("windows terminal", "wt terminal powershell cmd"),
        ("ses kaydedicisi", "sound recorder mikrofon"),
        ("telefon baglantisi", "phone link your phone"),
        ("disk temizleme", "cleanmgr disk cleanup"),
        ("sistem yapilandirmasi", "msconfig system configuration"),
    ] {
        if norm_name.contains(needle) {
            parts.push(aliases);
        }
    }
    parts.join(" ")
}

/// Canonical metadata-only Windows 11 app catalog matching Windows Search (`shell:AppsFolder`
/// first for real localized Turkish names, plus Start Menu/Desktop shortcuts, Registry MSIX,
/// `App Paths`, and curated Settings/Admin Tools — zero eager icon decoding).
pub fn build_windows_apps_catalog_metadata() -> Vec<InstalledAppEntry> {
    let mut by_name: HashMap<String, InstalledAppEntry> = HashMap::with_capacity(512);

    // 1. Authoritative shell:AppsFolder COM catalog (UWP, Store, PWA, localized Windows apps)
    for app in enumerate_shell_apps_folder(false) {
        let key = aurora_core::normalize_tr(&app.name);
        if is_omni_app_noise(&app.name, &app.launch_path) {
            continue;
        }
        by_name.entry(key).or_insert(app);
    }

    // 2. Desktop + Start Menu shortcuts (.lnk / game .url)
    merge_shortcuts_from_roots(&mut by_name, false);

    // 3. Registry MSIX fallback for any Store app omitted by AppsFolder
    for app in enumerate_msix_apps_fast_registry() {
        let key = aurora_core::normalize_tr(&app.name);
        if is_omni_app_noise(&app.name, &app.launch_path) {
            continue;
        }
        by_name.entry(key).or_insert(app);
    }

    // 4. App Paths CLI/dev executables (wt, code, pwsh, ...)
    merge_app_paths_fast_registry(&mut by_name);

    // 5. Curated Windows Settings & Admin Tools (merges bilingual aliases into matching entries)
    merge_builtin_settings_and_tools(&mut by_name, false);

    sort_installed_app_catalog(by_name)
}

/// Fast metadata-only Windows 11 installed app catalog (`v9.0 Pure Native` startup path).
///
/// Discovers 200+ Win32, MSIX/Store, and curated Windows 11 Settings/Tools entries using pure
/// Win32 Registry (`AppModel\Repository\Packages`, `Windows.Launch`, `App Paths`) plus Start
/// Menu & Desktop shortcuts — completely bypassing slow out-of-proc `shell:AppsFolder` COM
/// MUI activation and performing ZERO eager icon extraction or base64 PNG encoding
/// (`icon_base64` is always `None`, targeting `< 15 ms`).
///
/// Icons are decoded lazily on demand as raw premultiplied BGRA via
/// [`extract_icon_bgra_premultiplied`].
pub fn build_fast_installed_app_catalog() -> Vec<InstalledAppEntry> {
    // Run Win32 Registry MSIX/AppPaths scans and Start Menu/Desktop shortcut scans concurrently
    // so registry + NTFS metadata latency overlap cleanly.
    let (msix_apps, mut by_name) = std::thread::scope(|s| {
        let msix_handle = s.spawn(enumerate_msix_apps_fast_registry);
        let mut shortcuts: HashMap<String, InstalledAppEntry> = HashMap::with_capacity(512);
        merge_shortcuts_from_roots(&mut shortcuts, false);
        merge_app_paths_fast_registry(&mut shortcuts);
        let msix = msix_handle.join().unwrap_or_default();
        (msix, shortcuts)
    });

    for app in msix_apps {
        if is_omni_app_noise(&app.name, &app.launch_path) {
            continue;
        }
        let key = aurora_core::normalize_tr(&app.name);
        // Prefer MSIX `appsfolder:<AUMID>` launch target over `.lnk` when both exist for same app.
        by_name.insert(key, app);
    }

    // 51 curated Windows 11 Settings pages & Admin Power Tools
    merge_builtin_settings_and_tools(&mut by_name, false);

    sort_installed_app_catalog(by_name)
}

/// Full Windows 11 Installed Apps catalog via native `shell:AppsFolder` COM (discovers ALL UWP,
/// MSIX, Store, WhatsApp, Photos, Settings, Terminal, Electron & Win32 apps WITH crisp PNG icons!)
/// plus Desktop/Start Menu shortcuts and 48 curated Windows 11 Settings & Power Tools.
pub fn build_full_installed_app_catalog(include_icons: bool) -> Vec<InstalledAppEntry> {
    let mut by_name: HashMap<String, InstalledAppEntry> = HashMap::with_capacity(512);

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
    merge_builtin_settings_and_tools(&mut by_name, include_icons);

    sort_installed_app_catalog(by_name)
}

fn merge_builtin_settings_and_tools(
    by_name: &mut HashMap<String, InstalledAppEntry>,
    include_icons: bool,
) {
    let mut seen_settings_icon: Option<String> = None;
    if include_icons {
        seen_settings_icon = by_name
            .values()
            .find(|a| {
                a.name.eq_ignore_ascii_case("Ayarlar") || a.name.eq_ignore_ascii_case("Settings")
            })
            .and_then(|a| a.icon_base64.clone());
    }

    for &(name, target, cat, kw, kind) in BUILTIN_SETTINGS_AND_TOOLS {
        let key = aurora_core::normalize_tr(name);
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
}

fn sort_installed_app_catalog(
    by_name: HashMap<String, InstalledAppEntry>,
) -> Vec<InstalledAppEntry> {
    let mut list: Vec<InstalledAppEntry> = by_name.into_values().collect();
    list.sort_by_cached_key(|a| {
        let low = a.name.to_ascii_lowercase();
        let is_app = a.kind == "app";
        let is_pri = PRIORITY_KEYWORDS_LOWER.iter().any(|p| low.contains(p));
        let has_ic = a.icon_base64.is_some();
        (!is_app, !is_pri, !has_ic, low)
    });
    list
}

/// Derives `PackageFamilyName` (`<Name>_<PublisherId>`) from an AppX `PackageFullName`
/// (`<Name>_<Version>_<Arch>_<ResourceId>_<PublisherId>`).
pub(crate) fn package_full_name_to_family_name(full_name: &str) -> Option<String> {
    let trimmed = full_name.trim();
    if trimmed.split('_').count() < 5 {
        return None;
    }
    let name = trimmed.split('_').next()?;
    let publisher_id = trimmed.rsplit('_').next()?;
    if name.is_empty() || publisher_id.len() != 13 {
        return None;
    }
    Some(format!("{name}_{publisher_id}"))
}

fn should_skip_msix_package(full_name: &str) -> bool {
    let low = full_name.to_ascii_lowercase();
    low.contains("_neutral_split.")
        || low.contains(".vclibs.")
        || low.contains(".ui.xaml.")
        || low.contains(".net.native.")
        || low.contains(".winappruntime.")
        || low.contains(".windowsappruntime.")
        || low.contains(".services.store.")
        || low.contains("languageexperiencepack")
        || low.contains("extension_")
        || low.contains("codec")
        || low.contains("directx")
        || low.starts_with("microsoft.advertising.")
        || low.starts_with("microsoft.aad.")
        || low.starts_with("microsoft.accounts")
        || low.starts_with("microsoft.asynctextservice")
        || low.starts_with("microsoft.bioenrollment")
        || low.starts_with("microsoft.creddialoghost")
        || low.starts_with("microsoft.ecapp")
        || low.starts_with("microsoft.lockapp")
        || low.starts_with("microsoft.win32webviewhost")
        || low.starts_with("microsoft.windows.shellexperiencehost")
        || low.starts_with("microsoft.windows.startmenuexperiencehost")
        || low.starts_with("microsoft.windows.search")
        || low.starts_with("microsoft.windows.oobe")
        || low.starts_with("microsoft.windows.cloudexperiencehost")
        || low.starts_with("microsoft.windows.parentalcontrols")
        || low.starts_with("microsoft.windows.peopleexperiencehost")
        || low.starts_with("microsoft.windows.pinningconfirmationdialog")
        || low.starts_with("microsoft.windows.sechealthui")
        || low.starts_with("microsoft.windows.xgpuejectdialog")
        || low.starts_with("windows.cbs")
        || low.starts_with("windows.printdialog")
}

/// Produces a crisp human-readable app label from a registry `DisplayName`/`ApplicationName`
/// without invoking slow MUI resource DLL loads (`SHLoadIndirectString`).
pub(crate) fn humanize_msix_display_name(
    raw_display: Option<&str>,
    pkg_full_name: &str,
) -> Option<String> {
    if let Some(raw) = raw_display.map(str::trim) {
        if !raw.is_empty()
            && !raw.starts_with('@')
            && !raw.to_ascii_lowercase().starts_with("ms-resource:")
        {
            return Some(raw.to_string());
        }
    }

    let pkg_name = pkg_full_name.split('_').next().unwrap_or(pkg_full_name);
    let low = pkg_name.to_ascii_lowercase();
    let known = match low.as_str() {
        "microsoft.windowscalculator" => Some("Hesap Makinesi"),
        "microsoft.windowsterminal" => Some("Windows Terminal"),
        "microsoft.windowsstore" => Some("Microsoft Store"),
        "microsoft.windows.photos" => Some("Fotoğraflar"),
        "microsoft.screensketch" => Some("Ekran Alıntısı Aracı"),
        "microsoft.windowsnotepad" => Some("Not Defteri"),
        "microsoft.paint" => Some("Paint"),
        "microsoft.windowscamera" => Some("Kamera"),
        "microsoft.windowsalarms" => Some("Saat"),
        "microsoft.windowssoundrecorder" => Some("Ses Kaydedicisi"),
        "microsoft.bingweather" => Some("Hava Durumu"),
        "microsoft.bingnews" => Some("Haberler"),
        "microsoft.yourphone" => Some("Telefon Bağlantısı"),
        "microsoft.zunemusic" => Some("Medya Oynatıcı"),
        "microsoft.zunevideo" => Some("Filmler ve TV"),
        "microsoft.outlookforwindows" => Some("Outlook"),
        "microsoft.todos" => Some("Microsoft To Do"),
        "microsoft.microsoftstickynotes" => Some("Yapışkan Notlar"),
        "microsoft.gamingapp" => Some("Xbox"),
        "microsoft.powerautomate" => Some("Power Automate"),
        "microsoft.copilot" => Some("Copilot"),
        "microsoft.whiteboard" => Some("Microsoft Whiteboard"),
        "msteams" => Some("Microsoft Teams"),
        "clipchamp.clipchamp" => Some("Clipchamp"),
        "spotifyab.spotifymusic" => Some("Spotify"),
        _ => None,
    };
    if let Some(label) = known {
        return Some(label.to_string());
    }

    let tail = pkg_name.rsplit('.').next().unwrap_or(pkg_name).trim();
    if tail.len() < 2 || tail.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        return None;
    }
    let cleaned = tail
        .strip_prefix("Windows")
        .filter(|rest| rest.len() >= 3)
        .unwrap_or(tail);
    let mut spaced = String::with_capacity(cleaned.len() + 4);
    for (i, ch) in cleaned.chars().enumerate() {
        if i > 0 && ch.is_uppercase() && spaced.chars().last().is_some_and(|p| p.is_lowercase()) {
            spaced.push(' ');
        }
        spaced.push(ch);
    }
    let out = spaced.trim().to_string();
    (out.len() >= 2).then_some(out)
}

fn read_reg_sz_value(hk: &OwnedHkey, value_name: &str) -> Option<String> {
    let w_name = HSTRING::from(value_name);
    let mut reg_type = REG_VALUE_TYPE::default();
    let mut buf = [0u16; 320];
    let mut sz = (buf.len() * 2) as u32;
    let name_ptr = if value_name.is_empty() {
        PCWSTR::null()
    } else {
        PCWSTR(w_name.as_ptr())
    };
    // SAFETY: `hk.raw()` is a valid open `HKEY`; `buf` is stack-allocated with exact byte length `sz`.
    let rc = unsafe {
        RegQueryValueExW(
            hk.raw(),
            name_ptr,
            None,
            Some(&mut reg_type),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut sz),
        )
    };
    if rc.is_err() || sz < 2 || (reg_type != REG_SZ && reg_type != REG_EXPAND_SZ) {
        return None;
    }
    let u16_len = (sz as usize / 2).min(buf.len());
    let end = buf[..u16_len]
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(u16_len);
    let s = String::from_utf16_lossy(&buf[..end]).trim().to_string();
    (!s.is_empty()).then_some(s)
}

fn enumerate_msix_apps_fast_registry() -> Vec<InstalledAppEntry> {
    let mut results = Vec::with_capacity(128);
    let mut seen_aumids: HashSet<String> = HashSet::with_capacity(128);

    // Source A: AppModel Repository packages containing `<AppId>\Capabilities` (MSIX/Store apps).
    if let Some(repo_hk) = OwnedHkey::open_read(
        HKEY_CURRENT_USER,
        r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages",
    ) {
        let mut idx = 0u32;
        let mut pkg_buf = [0u16; 260];
        let mut app_buf = [0u16; 128];
        let cap_w = HSTRING::from("Capabilities");
        loop {
            let mut pkg_len = pkg_buf.len() as u32;
            // SAFETY: `repo_hk.raw()` is valid; `pkg_buf` has `pkg_len` UTF-16 code units.
            let rc = unsafe {
                RegEnumKeyExW(
                    repo_hk.raw(),
                    idx,
                    PWSTR(pkg_buf.as_mut_ptr()),
                    &mut pkg_len,
                    None,
                    PWSTR::null(),
                    None,
                    None,
                )
            };
            if rc.is_err() {
                break;
            }
            idx += 1;
            let pkg_full = String::from_utf16_lossy(&pkg_buf[..pkg_len as usize]);
            if should_skip_msix_package(&pkg_full) {
                continue;
            }
            let Some(family) = package_full_name_to_family_name(&pkg_full) else {
                continue;
            };
            let Some(pkg_hk) = OwnedHkey::open_read_wide(repo_hk.raw(), PCWSTR(pkg_buf.as_ptr()))
            else {
                continue;
            };

            let mut sub_idx = 0u32;
            let mut pkg_disp_cached: Option<Option<String>> = None;
            loop {
                let mut app_len = app_buf.len() as u32;
                // SAFETY: `pkg_hk.raw()` is valid; `app_buf` has `app_len` UTF-16 code units.
                let rc2 = unsafe {
                    RegEnumKeyExW(
                        pkg_hk.raw(),
                        sub_idx,
                        PWSTR(app_buf.as_mut_ptr()),
                        &mut app_len,
                        None,
                        PWSTR::null(),
                        None,
                        None,
                    )
                };
                if rc2.is_err() {
                    break;
                }
                sub_idx += 1;
                let Some(app_hk) =
                    OwnedHkey::open_read_wide(pkg_hk.raw(), PCWSTR(app_buf.as_ptr()))
                else {
                    continue;
                };
                let Some(cap_hk) = OwnedHkey::open_read_wide(app_hk.raw(), PCWSTR(cap_w.as_ptr()))
                else {
                    continue;
                };

                let app_id = String::from_utf16_lossy(&app_buf[..app_len as usize]);
                let aumid = format!("{family}!{app_id}");
                if !seen_aumids.insert(aumid.to_ascii_lowercase()) {
                    continue;
                }

                let cap_name = read_reg_sz_value(&cap_hk, "ApplicationName");
                let pkg_disp = pkg_disp_cached
                    .get_or_insert_with(|| read_reg_sz_value(&pkg_hk, "DisplayName"))
                    .as_deref();
                let raw_name = cap_name
                    .as_deref()
                    .filter(|s| {
                        !s.starts_with('@') && !s.to_ascii_lowercase().starts_with("ms-resource:")
                    })
                    .or(pkg_disp);
                let Some(display_name) = humanize_msix_display_name(raw_name, &pkg_full) else {
                    continue;
                };

                let category = aurora_core::classify_tidy_category(&display_name)
                    .label_tr()
                    .to_string();
                let keywords = clean_app_keywords(&display_name, &aumid);
                results.push(InstalledAppEntry {
                    id: format!("msix-{}", results.len()),
                    name: display_name,
                    launch_path: format!("appsfolder:{aumid}"),
                    category,
                    keywords,
                    kind: "uwp".into(),
                    icon_base64: None,
                });
            }
        }
    }

    // Source B: `Windows.Launch\PackageId` catches Store apps registered without `Capabilities`.
    if let Some(launch_hk) = OwnedHkey::open_read(
        HKEY_CURRENT_USER,
        r"Software\Classes\Extensions\ContractId\Windows.Launch\PackageId",
    ) {
        let mut idx = 0u32;
        let mut pkg_buf = [0u16; 260];
        let mut cls_buf = [0u16; 128];
        let ac_w = HSTRING::from("ActivatableClassId");
        loop {
            let mut pkg_len = pkg_buf.len() as u32;
            // SAFETY: `launch_hk.raw()` is valid; `pkg_buf` has `pkg_len` UTF-16 code units.
            if unsafe {
                RegEnumKeyExW(
                    launch_hk.raw(),
                    idx,
                    PWSTR(pkg_buf.as_mut_ptr()),
                    &mut pkg_len,
                    None,
                    PWSTR::null(),
                    None,
                    None,
                )
            }
            .is_err()
            {
                break;
            }
            idx += 1;
            let pkg_full = String::from_utf16_lossy(&pkg_buf[..pkg_len as usize]);
            if should_skip_msix_package(&pkg_full) {
                continue;
            }
            let Some(family) = package_full_name_to_family_name(&pkg_full) else {
                continue;
            };
            let Some(pkg_hk) = OwnedHkey::open_read_wide(launch_hk.raw(), PCWSTR(pkg_buf.as_ptr()))
            else {
                continue;
            };
            let Some(ac_hk) = OwnedHkey::open_read_wide(pkg_hk.raw(), PCWSTR(ac_w.as_ptr())) else {
                continue;
            };

            let mut c_idx = 0u32;
            loop {
                let mut cls_len = cls_buf.len() as u32;
                // SAFETY: `ac_hk.raw()` is valid; `cls_buf` has `cls_len` UTF-16 code units.
                if unsafe {
                    RegEnumKeyExW(
                        ac_hk.raw(),
                        c_idx,
                        PWSTR(cls_buf.as_mut_ptr()),
                        &mut cls_len,
                        None,
                        PWSTR::null(),
                        None,
                        None,
                    )
                }
                .is_err()
                {
                    break;
                }
                c_idx += 1;
                let app_id = String::from_utf16_lossy(&cls_buf[..cls_len as usize]);
                let aumid = format!("{family}!{app_id}");
                if !seen_aumids.insert(aumid.to_ascii_lowercase()) {
                    continue;
                }
                let disp = OwnedHkey::open_read_wide(ac_hk.raw(), PCWSTR(cls_buf.as_ptr()))
                    .and_then(|hk| read_reg_sz_value(&hk, "DisplayName"));
                let Some(display_name) = humanize_msix_display_name(disp.as_deref(), &pkg_full)
                else {
                    continue;
                };
                let category = aurora_core::classify_tidy_category(&display_name)
                    .label_tr()
                    .to_string();
                let keywords = clean_app_keywords(&display_name, &aumid);
                results.push(InstalledAppEntry {
                    id: format!("msix-{}", results.len()),
                    name: display_name,
                    launch_path: format!("appsfolder:{aumid}"),
                    category,
                    keywords,
                    kind: "uwp".into(),
                    icon_base64: None,
                });
            }
        }
    }

    results
}

fn merge_app_paths_fast_registry(by_name: &mut HashMap<String, InstalledAppEntry>) {
    const SUBKEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths";
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let Some(root_hk) = OwnedHkey::open_read(root, SUBKEY) else {
            continue;
        };
        let mut idx = 0u32;
        let mut name_buf = [0u16; 160];
        loop {
            let mut name_len = name_buf.len() as u32;
            // SAFETY: `root_hk.raw()` is valid; `name_buf` has `name_len` UTF-16 code units.
            if unsafe {
                RegEnumKeyExW(
                    root_hk.raw(),
                    idx,
                    PWSTR(name_buf.as_mut_ptr()),
                    &mut name_len,
                    None,
                    PWSTR::null(),
                    None,
                    None,
                )
            }
            .is_err()
            {
                break;
            }
            idx += 1;
            let key_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            let stem = key_name
                .trim_end_matches(".exe")
                .trim_end_matches(".EXE")
                .trim();
            let low = stem.to_ascii_lowercase();
            if stem.len() < 2
                || by_name.contains_key(&low)
                || NOISE_KEYWORDS.iter().any(|k| low.contains(k))
            {
                continue;
            }
            let Some(item_hk) = OwnedHkey::open_read_wide(root_hk.raw(), PCWSTR(name_buf.as_ptr()))
            else {
                continue;
            };
            let Some(raw_path) = read_reg_sz_value(&item_hk, "") else {
                continue;
            };
            let cleaned = expand_env_vars(raw_path.trim_matches('"'));
            if cleaned.is_empty() {
                continue;
            }
            let mut ch = stem.chars();
            let pretty = match ch.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), ch.as_str()),
                None => continue,
            };
            let cat = aurora_core::classify_tidy_category(&pretty)
                .label_tr()
                .to_string();
            let id = format!("apppath-{}", by_name.len());
            by_name.insert(
                low.clone(),
                InstalledAppEntry {
                    id,
                    name: pretty,
                    launch_path: cleaned,
                    category: cat.clone(),
                    keywords: format!("{low} {}", cat.to_ascii_lowercase()),
                    kind: "app".into(),
                    icon_base64: None,
                },
            );
        }
    }
}

fn enumerate_shell_apps_folder(include_icons: bool) -> Vec<InstalledAppEntry> {
    let mut results = Vec::with_capacity(320);
    // SAFETY: `ComGuard::init_sta()` guarantees STA COM lifetime for `SHGetKnownFolderItem`
    // and `IEnumShellItems`; every returned `PWSTR` is immediately freed via `CoTaskMemFree`.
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
        const BATCH_SIZE: usize = 32;
        const MAX_APPS_FOLDER_ITEMS: usize = 512;
        loop {
            let mut batch: [Option<IShellItem>; BATCH_SIZE] = [const { None }; BATCH_SIZE];
            let mut fetched = 0u32;
            if enumerator.Next(&mut batch, Some(&mut fetched)).is_err() || fetched == 0 {
                break;
            }
            let count = (fetched as usize).min(BATCH_SIZE);
            for slot in &mut batch[..count] {
                let Some(item) = slot.take() else {
                    continue;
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
                if is_omni_app_noise(&name, &app_id) {
                    continue;
                }

                let icon_base64 = if include_icons {
                    extract_shell_item_icon_base64(&item, 32)
                } else {
                    None
                };
                let category = aurora_core::classify_tidy_category(&name)
                    .label_tr()
                    .to_string();
                let keywords = clean_app_keywords(&name, &app_id);
                let low_aid = app_id.to_ascii_lowercase();
                let is_uwp = !app_id.contains('\\')
                    && !low_aid.ends_with(".exe")
                    && !low_aid.ends_with(".lnk");
                results.push(InstalledAppEntry {
                    id: format!("appsfolder-{idx}"),
                    name,
                    launch_path: format!("appsfolder:{app_id}"),
                    category,
                    keywords,
                    kind: if is_uwp { "uwp".into() } else { "app".into() },
                    icon_base64,
                });
                idx += 1;
                if idx >= MAX_APPS_FOLDER_ITEMS {
                    return results;
                }
            }
            if count < BATCH_SIZE {
                break;
            }
        }
    }
    results
}

fn merge_shortcuts_from_roots(
    by_name: &mut HashMap<String, InstalledAppEntry>,
    include_icons: bool,
) {
    let mut roots: Vec<(PathBuf, &str, usize)> = Vec::new();
    if let Some(up) = std::env::var_os("USERPROFILE") {
        roots.push((PathBuf::from(&up).join("Desktop"), "Masaüstü", 0));
    }
    if let Some(pub_dir) = std::env::var_os("PUBLIC") {
        roots.push((PathBuf::from(pub_dir).join("Desktop"), "Masaüstü", 0));
    }
    if let Some(ad) = std::env::var_os("APPDATA") {
        roots.push((
            PathBuf::from(ad).join(r"Microsoft\Windows\Start Menu\Programs"),
            "Uygulama",
            3,
        ));
    }
    if let Some(pd) = std::env::var_os("ProgramData") {
        roots.push((
            PathBuf::from(pd).join(r"Microsoft\Windows\Start Menu\Programs"),
            "Uygulama",
            3,
        ));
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
    if depth > max_depth || by_name.len() >= 560 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        let p = entry.path();
        if is_dir {
            if depth < max_depth {
                let s = p.to_string_lossy();
                if !s.contains("Windows Kits") && !s.contains("Maintenance") {
                    scan_shortcut_dir(
                        &p,
                        default_cat,
                        depth + 1,
                        max_depth,
                        by_name,
                        include_icons,
                    );
                }
            }
            continue;
        }
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !ext.eq_ignore_ascii_case("lnk") && !ext.eq_ignore_ascii_case("url") {
            continue;
        }
        let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let name = stem.trim();
        let path_str = p.to_string_lossy().to_string();
        let key = aurora_core::normalize_tr(name);
        if is_omni_app_noise(name, &path_str) || by_name.contains_key(&key) {
            continue;
        }
        let icon_base64 = if include_icons {
            extract_shell_path_icon_base64(&path_str, 32)
                .or_else(|| extract_icon_png_base64(None, &path_str, None))
        } else {
            None
        };
        let cat = if default_cat == "Masaüstü" {
            "Masaüstü".to_string()
        } else {
            aurora_core::classify_tidy_category(name)
                .label_tr()
                .to_string()
        };
        let keywords = clean_app_keywords(name, &path_str);
        let id = format!("lnk-{}", by_name.len());
        by_name.insert(
            key,
            InstalledAppEntry {
                id,
                name: name.to_string(),
                launch_path: path_str,
                category: cat,
                keywords,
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
    // SAFETY: Caller passes a COM task-allocated NUL-terminated UTF-16 `PWSTR`; converted to a
    // Rust `String` and immediately freed with `CoTaskMemFree`.
    unsafe {
        let s = pw.to_string().ok();
        CoTaskMemFree(Some(pw.0 as *const _));
        s
    }
}

/// Extracts a crisp transparent ARGB PNG (base64) directly from an `IShellItem` via `IShellItemImageFactory`.
unsafe fn extract_shell_item_icon_base64(item: &IShellItem, size: i32) -> Option<String> {
    let factory: IShellItemImageFactory = item.cast().ok()?;
    // SAFETY: Caller has initialized COM on this thread (`ComGuard`); the returned `HBITMAP`
    // is wrapped immediately in `OwnedHbitmap` so `DeleteObject` runs on all paths.
    let raw_hbm = unsafe {
        factory
            .GetImage(
                SIZE { cx: size, cy: size },
                SIIGBF_ICONONLY | SIIGBF_RESIZETOFIT | SIIGBF_BIGGERSIZEOK,
            )
            .or_else(|_| factory.GetImage(SIZE { cx: size, cy: size }, SIIGBF_RESIZETOFIT))
            .ok()?
    };
    let hbm = OwnedHbitmap::new(raw_hbm)?;
    // SAFETY: `hbm.raw()` is a valid owned `HBITMAP` not selected into any DC.
    unsafe { hbitmap_to_png_base64(hbm.raw()) }
}

pub fn extract_shell_path_icon_base64(path: &str, size: i32) -> Option<String> {
    if path.trim().is_empty() {
        return None;
    }
    // SAFETY: STA COM apartment initialized via `ComGuard`; `SHCreateItemFromParsingName`
    // returns an owned COM `IShellItem` dropped cleanly on scope exit.
    unsafe {
        let _com = ComGuard::init_sta();
        let wide = HSTRING::from(path);
        let item: IShellItem = SHCreateItemFromParsingName(&wide, None).ok()?;
        extract_shell_item_icon_base64(&item, size)
    }
}

unsafe fn hbitmap_to_png_base64(hbm: HBITMAP) -> Option<String> {
    let mut bm = BITMAP::default();
    // SAFETY: `hbm` is a valid `HBITMAP` passed by caller; `&mut bm` has exact `BITMAP` size.
    if unsafe {
        GetObjectW(
            hbm,
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bm as *mut _ as *mut _),
        )
    } == 0
    {
        return None;
    }
    let w = bm.bmWidth.clamp(1, 512);
    let h = bm.bmHeight.abs().clamp(1, 512);
    let hdc = OwnedHdc::new_memory_dc()?;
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
    // SAFETY: MSDN requires `hbm` NOT to be selected into `hdc.raw()` during `GetDIBits`;
    // `bgra` is sized to exact `w * h * 4` bytes matching `bmiHeader`.
    let lines = unsafe {
        GetDIBits(
            hdc.raw(),
            hbm,
            0,
            h as u32,
            Some(bgra.as_mut_ptr() as *mut _),
            &mut bmi,
            DIB_RGB_COLORS,
        )
    };
    if lines <= 0 {
        return None;
    }
    if w > 128 || h > 128 {
        let any_alpha = bgra.as_chunks::<4>().0.iter().any(|px| px[3] != 0);
        let mut rgba = Vec::with_capacity(byte_len);
        let mut visible = 0usize;
        for px in bgra.as_chunks::<4>().0 {
            let a = if !any_alpha {
                if px[0] != 0 || px[1] != 0 || px[2] != 0 {
                    255
                } else {
                    0
                }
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
        let resized = image::DynamicImage::ImageRgba8(img).resize_exact(
            128,
            128,
            image::imageops::FilterType::Lanczos3,
        );
        let mut out = Cursor::new(Vec::with_capacity(2048));
        resized.write_to(&mut out, image::ImageFormat::Png).ok()?;
        return Some(base64::engine::general_purpose::STANDARD.encode(out.into_inner()));
    }
    encode_bgra_to_png_base64(w as u32, h as u32, &bgra, false)
}

#[inline]
pub(crate) fn premultiply_channel(c: u8, a: u8) -> u8 {
    ((u16::from(c) * u16::from(a) + 127) / 255) as u8
}

/// Converts straight-alpha RGBA bytes (`w * h * 4`) to a premultiplied-alpha [`BgraIcon`],
/// resizing to `target_size_px` when needed and rejecting completely transparent/blank icons.
pub(crate) fn rgba_to_premultiplied_bgra_icon(
    w: u32,
    h: u32,
    rgba: &[u8],
    target_size_px: u32,
) -> Option<BgraIcon> {
    let target = target_size_px.clamp(16, 256);
    let expected = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
    if w == 0 || h == 0 || rgba.len() < expected {
        return None;
    }

    let resized_rgba: Vec<u8> = if w != target || h != target {
        let img = image::RgbaImage::from_raw(w, h, rgba[..expected].to_vec())?;
        image::DynamicImage::ImageRgba8(img)
            .resize_exact(target, target, image::imageops::FilterType::Lanczos3)
            .to_rgba8()
            .into_raw()
    } else {
        rgba[..expected].to_vec()
    };

    let out_len = (target as usize)
        .checked_mul(target as usize)?
        .checked_mul(4)?;
    let mut pixels = Vec::with_capacity(out_len);
    let mut visible_pixels = 0usize;
    for px in resized_rgba.as_chunks::<4>().0 {
        let a = px[3];
        if a >= 16 {
            visible_pixels += 1;
        }
        pixels.push(premultiply_channel(px[2], a)); // B
        pixels.push(premultiply_channel(px[1], a)); // G
        pixels.push(premultiply_channel(px[0], a)); // R
        pixels.push(a); // A
    }
    if visible_pixels < 12 {
        return None;
    }
    Some(BgraIcon {
        width: target,
        height: target,
        pixels,
    })
}

/// Converts a 32-bpp straight-alpha BGRA DIB buffer (with optional Win32 AND mask for legacy
/// zero-alpha icons) into a premultiplied [`BgraIcon`] sized to `target_size_px`.
pub(crate) fn straight_bgra_to_premultiplied_icon(
    w: u32,
    h: u32,
    bgra: &[u8],
    mask_bgra: Option<&[u8]>,
    target_size_px: u32,
) -> Option<BgraIcon> {
    let expected = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
    if w == 0 || h == 0 || bgra.len() < expected {
        return None;
    }
    let slice = &bgra[..expected];
    let any_alpha = slice.as_chunks::<4>().0.iter().any(|px| px[3] != 0);
    let mut rgba = Vec::with_capacity(expected);
    let mut visible_pixels = 0usize;
    for (idx, px) in slice.as_chunks::<4>().0.iter().enumerate() {
        let a = if !any_alpha {
            let opaque = if let Some(mask) = mask_bgra.filter(|m| m.len() >= (idx + 1) * 4) {
                // In Win32 AND masks, 0 = opaque pixel and 255 = transparent pixel.
                mask[idx * 4] == 0
            } else {
                px[0] != 0 || px[1] != 0 || px[2] != 0
            };
            if opaque {
                255
            } else {
                0
            }
        } else {
            px[3]
        };
        if a >= 16 {
            visible_pixels += 1;
        }
        rgba.push(px[2]); // R
        rgba.push(px[1]); // G
        rgba.push(px[0]); // B
        rgba.push(a); // A
    }
    if visible_pixels < 12 {
        return None;
    }
    rgba_to_premultiplied_bgra_icon(w, h, &rgba, target_size_px)
}

/// Resizes an already-premultiplied BGRA icon cleanly to `target_size_px` while strictly
/// preserving the Direct2D premultiplied invariant (`b, g, r <= a`).
fn resize_premultiplied_bgra_icon(
    w: u32,
    h: u32,
    premul_bgra: Vec<u8>,
    target_size_px: u32,
) -> Option<BgraIcon> {
    let target = target_size_px.clamp(16, 256);
    let expected = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
    if w == 0 || h == 0 || premul_bgra.len() < expected {
        return None;
    }
    if w == target && h == target && premul_bgra.len() == expected {
        let mut pixels = premul_bgra;
        let mut visible = 0usize;
        for px in pixels.as_chunks_mut::<4>().0 {
            let a = px[3];
            px[0] = px[0].min(a);
            px[1] = px[1].min(a);
            px[2] = px[2].min(a);
            if a >= 16 {
                visible += 1;
            }
        }
        return (visible >= 12).then_some(BgraIcon {
            width: target,
            height: target,
            pixels,
        });
    }
    // Un-premultiply to straight RGBA, high-quality Lanczos3 resize, then re-premultiply.
    let mut straight_rgba = Vec::with_capacity(expected);
    for px in premul_bgra[..expected].as_chunks::<4>().0 {
        let a = px[3];
        if a > 0 && a < 255 {
            let inv = 255.0 / f32::from(a);
            straight_rgba.push((f32::from(px[2]) * inv).min(255.0) as u8);
            straight_rgba.push((f32::from(px[1]) * inv).min(255.0) as u8);
            straight_rgba.push((f32::from(px[0]) * inv).min(255.0) as u8);
            straight_rgba.push(a);
        } else {
            straight_rgba.push(px[2]);
            straight_rgba.push(px[1]);
            straight_rgba.push(px[0]);
            straight_rgba.push(a);
        }
    }
    rgba_to_premultiplied_bgra_icon(w, h, &straight_rgba, target)
}

fn hbitmap_to_bgra_premultiplied(hbm: &OwnedHbitmap, size_px: u32) -> Option<BgraIcon> {
    let mut bm = BITMAP::default();
    // SAFETY: `hbm.raw()` is a valid owned `HBITMAP`; `&mut bm` has exact `BITMAP` size.
    if unsafe {
        GetObjectW(
            hbm.raw(),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bm as *mut _ as *mut _),
        )
    } == 0
    {
        return None;
    }
    let w = bm.bmWidth.clamp(1, 512);
    let h = bm.bmHeight.saturating_abs().clamp(1, 512);
    let hdc = OwnedHdc::new_memory_dc()?;
    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let byte_len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
    let mut bgra = vec![0u8; byte_len];
    // SAFETY: `hbm.raw()` is not selected into `hdc.raw()`; `bgra` has exact `w * h * 4` capacity.
    let lines = unsafe {
        GetDIBits(
            hdc.raw(),
            hbm.raw(),
            0,
            h as u32,
            Some(bgra.as_mut_ptr() as *mut _),
            &mut bmi,
            DIB_RGB_COLORS,
        )
    };
    if lines <= 0 {
        return None;
    }
    straight_bgra_to_premultiplied_icon(w as u32, h as u32, &bgra, None, size_px)
}

fn hicon_to_bgra_premultiplied(hicon: &OwnedHicon, size_px: u32) -> Option<BgraIcon> {
    let mut info = ICONINFO::default();
    // SAFETY: `hicon.raw()` is a valid owned `HICON`; `GetIconInfo` allocates owned `hbmColor`
    // and `hbmMask` bitmaps that we wrap immediately in `OwnedHbitmap` RAII guards.
    if unsafe { GetIconInfo(hicon.raw(), &mut info) }.is_err() {
        return None;
    }
    let hbm_color = OwnedHbitmap::new(info.hbmColor);
    let hbm_mask = OwnedHbitmap::new(info.hbmMask);
    let color = hbm_color.as_ref()?;

    let mut bm = BITMAP::default();
    // SAFETY: `color.raw()` is a valid owned `HBITMAP`.
    let (w, h) = if unsafe {
        GetObjectW(
            color.raw(),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bm as *mut _ as *mut _),
        )
    } != 0
    {
        (
            bm.bmWidth.clamp(16, 512),
            bm.bmHeight.saturating_abs().clamp(16, 512),
        )
    } else {
        (32, 32)
    };

    let hdc = OwnedHdc::new_memory_dc()?;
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
    // SAFETY: `color.raw()` is not selected into `hdc.raw()`; `bgra` matches `bmiHeader` dimensions.
    let lines = unsafe {
        GetDIBits(
            hdc.raw(),
            color.raw(),
            0,
            h as u32,
            Some(bgra.as_mut_ptr() as *mut _),
            &mut bmi,
            DIB_RGB_COLORS,
        )
    };
    if lines <= 0 {
        return None;
    }

    let any_alpha = bgra.as_chunks::<4>().0.iter().any(|px| px[3] != 0);
    let mask_buf = if !any_alpha {
        hbm_mask.as_ref().and_then(|mask| {
            let mut m = vec![0u8; byte_len];
            let mut mask_bmi = bmi;
            // SAFETY: `mask.raw()` is not selected into `hdc.raw()`; `m` matches `mask_bmi`.
            let ml = unsafe {
                GetDIBits(
                    hdc.raw(),
                    mask.raw(),
                    0,
                    h as u32,
                    Some(m.as_mut_ptr() as *mut _),
                    &mut mask_bmi,
                    DIB_RGB_COLORS,
                )
            };
            (ml > 0).then_some(m)
        })
    } else {
        None
    };

    straight_bgra_to_premultiplied_icon(w as u32, h as u32, &bgra, mask_buf.as_deref(), size_px)
}

fn extract_shell_path_icon_bgra_premultiplied(path: &str, size_px: u32) -> Option<BgraIcon> {
    if path.trim().is_empty() {
        return None;
    }
    let size = size_px.clamp(16, 256) as i32;
    // SAFETY: STA COM apartment initialized via `ComGuard`; returned `HBITMAP` is immediately
    // wrapped in `OwnedHbitmap` for deterministic GDI cleanup.
    let hbm = unsafe {
        let _com = ComGuard::init_sta();
        let wide = HSTRING::from(path);
        let item: IShellItem = SHCreateItemFromParsingName(&wide, None).ok()?;
        let factory: IShellItemImageFactory = item.cast().ok()?;
        let raw_hbm = factory
            .GetImage(
                SIZE { cx: size, cy: size },
                SIIGBF_ICONONLY | SIIGBF_RESIZETOFIT | SIIGBF_BIGGERSIZEOK,
            )
            .or_else(|_| factory.GetImage(SIZE { cx: size, cy: size }, SIIGBF_RESIZETOFIT))
            .ok()?;
        OwnedHbitmap::new(raw_hbm)?
    };
    hbitmap_to_bgra_premultiplied(&hbm, size_px)
}

fn extract_shgetfileinfo_icon_bgra_premultiplied(path: &str, size_px: u32) -> Option<BgraIcon> {
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let mut shfi = SHFILEINFOW::default();
    // SAFETY: `wide` is NUL-terminated UTF-16; `shfi` has exact struct size; any returned `hIcon`
    // is wrapped immediately in `OwnedHicon` so `DestroyIcon` always runs.
    let ret = unsafe {
        SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut shfi),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    if ret == 0 {
        return None;
    }
    let hicon = OwnedHicon::new(shfi.hIcon)?;
    hicon_to_bgra_premultiplied(&hicon, size_px)
}

fn looks_like_bare_aumid(s: &str) -> bool {
    s.contains('!')
        && !s.contains('\\')
        && !s.contains('/')
        && !s.to_ascii_lowercase().starts_with("http://")
        && !s.to_ascii_lowercase().starts_with("https://")
        && !s.to_ascii_lowercase().starts_with("ms-settings:")
}

fn extract_windowsapps_manifest_logo_bgra(exe_path: &str, size_px: u32) -> Option<BgraIcon> {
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
    let target = size_px.clamp(16, 256);
    for rel in candidates.into_iter().flatten() {
        let rel_clean = rel.replace('/', "\\");
        let full = root.join(&rel_clean);
        let Some(parent) = full.parent() else {
            continue;
        };
        let Some(stem) = full.file_stem().map(|s| s.to_string_lossy().to_string()) else {
            continue;
        };
        let ext = full.extension().and_then(|s| s.to_str()).unwrap_or("png");
        let try_names = [
            format!("{stem}.targetsize-{target}_altform-unplated.{ext}"),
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
                    let rgba = img.to_rgba8();
                    if let Some(icon) = rgba_to_premultiplied_bgra_icon(
                        rgba.width(),
                        rgba.height(),
                        rgba.as_raw(),
                        target,
                    ) {
                        return Some(icon);
                    }
                }
            }
        }
    }
    None
}

/// Extracts a raw premultiplied-alpha BGRA icon (`width == size_px`, `height == size_px`,
/// `pixels.len() == width * height * 4`) directly from a Win32 executable path, `.lnk` shortcut,
/// `appsfolder:<AUMID>`, `shell:AppsFolder\<AUMID>`, bare MSIX AUMID, or `ms-settings:` URI.
///
/// Designed for direct GPU upload into `aurora-render::IconAtlas` with zero PNG encoding,
/// zero base64 conversion, and deterministic RAII `HICON`/`HBITMAP`/`HDC` cleanup.
pub fn extract_icon_bgra_premultiplied(path_or_aumid: &str, size_px: u32) -> Option<BgraIcon> {
    extract_icon_bgra_premultiplied_for_hwnd(None, path_or_aumid, None, size_px)
}

/// Extended premultiplied BGRA icon extractor supporting an optional live `HWND` and explicit `aumid_opt`.
pub fn extract_icon_bgra_premultiplied_for_hwnd(
    hwnd_opt: Option<isize>,
    path_or_aumid: &str,
    aumid_opt: Option<&str>,
    size_px: u32,
) -> Option<BgraIcon> {
    let target = size_px.clamp(16, 256);
    let trimmed = path_or_aumid.trim();
    let lower = trimmed.to_ascii_lowercase();

    // 0. Priority #1: explicit native MSIX / UWP / Store AUMID
    if let Some(aumid) = aumid_opt.map(str::trim).filter(|s| !s.is_empty()) {
        let shell_uri = format!(r"shell:AppsFolder\{aumid}");
        if let Some(icon) = extract_shell_path_icon_bgra_premultiplied(&shell_uri, target) {
            return Some(icon);
        }
    }

    // 1. Direct `appsfolder:<AUMID>`, `shell:AppsFolder\<AUMID>`, bare AUMID, `ms-settings:`, or Windows Terminal
    if let Some(aumid) = trimmed
        .strip_prefix("appsfolder:")
        .or_else(|| trimmed.strip_prefix("APPSFOLDER:"))
    {
        let shell_uri = format!(r"shell:AppsFolder\{}", aumid.trim());
        if let Some(icon) = extract_shell_path_icon_bgra_premultiplied(&shell_uri, target) {
            return Some(icon);
        }
    }
    if lower.starts_with(r"shell:appsfolder\") {
        if let Some(icon) = extract_shell_path_icon_bgra_premultiplied(trimmed, target) {
            return Some(icon);
        }
    }
    if looks_like_bare_aumid(trimmed) {
        let shell_uri = format!(r"shell:AppsFolder\{trimmed}");
        if let Some(icon) = extract_shell_path_icon_bgra_premultiplied(&shell_uri, target) {
            return Some(icon);
        }
    }
    if lower.starts_with("ms-settings:") {
        if let Some(icon) = extract_shell_path_icon_bgra_premultiplied(
            r"shell:AppsFolder\windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel",
            target,
        ) {
            return Some(icon);
        }
    }
    if lower == "wt"
        || lower == "wt.exe"
        || lower.ends_with(r"\wt.exe")
        || lower.ends_with(r"\windowsterminal.exe")
    {
        if let Some(icon) = extract_shell_path_icon_bgra_premultiplied(
            r"shell:AppsFolder\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App",
            target,
        ) {
            return Some(icon);
        }
    }

    // 1b. ACL-protected `\WindowsApps\<PackageFullName>\...`: read manifest PNG or live HWND icon only.
    if lower.contains(r"\windowsapps\") {
        if let Some(icon) = extract_windowsapps_manifest_logo_bgra(trimmed, target) {
            return Some(icon);
        }
        if let Some(h) = hwnd_opt {
            if let Some((w, h_px, premul)) = extract_icon_bgra(Some(h), "") {
                if let Some(icon) = resize_premultiplied_bgra_icon(w, h_px, premul, target) {
                    return Some(icon);
                }
            }
        }
        return None;
    }

    // 2. Resolve bare filenames (`notepad.exe`, `powershell.exe`, etc.) to full paths
    let resolved = resolve_executable_path(trimmed);
    let best_path = resolved.as_deref().unwrap_or(trimmed);
    let is_app_frame_host = best_path
        .to_ascii_lowercase()
        .ends_with(r"\applicationframehost.exe");

    // 3. Sharpest high-DPI native Windows 11 shell icon (`IShellItemImageFactory`)
    if !best_path.is_empty() && !is_app_frame_host && Path::new(best_path).exists() {
        if let Some(icon) = extract_shell_path_icon_bgra_premultiplied(best_path, target) {
            return Some(icon);
        }
    }

    // 4. Live HWND icon fallback (UWP ApplicationFrameHost & custom PWA windows)
    if let Some(h) = hwnd_opt {
        if let Some((w, h_px, premul)) = extract_icon_bgra(Some(h), best_path) {
            if let Some(icon) = resize_premultiplied_bgra_icon(w, h_px, premul, target) {
                return Some(icon);
            }
        }
    }

    // 5. Fallback via `SHGetFileInfoW` (`OwnedHicon` -> `OwnedHbitmap` -> `OwnedHdc`)
    if !best_path.is_empty() && !is_app_frame_host && Path::new(best_path).exists() {
        if let Some(icon) = extract_shgetfileinfo_icon_bgra_premultiplied(best_path, target) {
            return Some(icon);
        }
    }

    None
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
        // SAFETY: Opens HKCU/HKLM `App Paths` subkey read-only, queries into a sized `Vec<u16>`,
        // and closes `hk` unconditionally via `RegCloseKey`.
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
pub fn resolve_executable_path(raw: &str) -> Option<String> {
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

/// Resolves a bare executable name preferring non-sandboxed Win32 system directories when
/// `App Paths` points to a `WindowsApps` execution alias (e.g. Windows 11 `notepad.exe`).
pub fn resolve_local_non_sandbox_exe(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.is_empty() || trimmed.contains('\0') {
        return None;
    }
    if Path::new(trimmed).exists() {
        return (!is_windows_apps_sandbox_path(trimmed)).then(|| trimmed.to_string());
    }
    if let Some(found) = resolve_executable_path(trimmed) {
        if !is_windows_apps_sandbox_path(&found) {
            return Some(found);
        }
    }
    if !trimmed.contains('\\') && !trimmed.contains('/') && !trimmed.contains(':') {
        let exe_name = if trimmed.to_ascii_lowercase().ends_with(".exe") {
            trimmed.to_string()
        } else {
            format!("{trimmed}.exe")
        };
        let win_dir = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        for d in [
            win_dir.clone(),
            win_dir.join("System32"),
            win_dir.join("SysWOW64"),
        ] {
            let cand = d.join(&exe_name);
            let cand_str = cand.to_string_lossy();
            if cand.exists() && !is_windows_apps_sandbox_path(&cand_str) {
                return Some(cand_str.to_string());
            }
        }
    }
    None
}

/// Extracts a crisp high-DPI PNG (base64) icon for any running HWND, executable path, native MSIX `aumid_opt`,
/// `appsfolder:<AUMID>`, or `ms-settings:` URI — guaranteed never to return a blank or generic WindowsApps `.exe` placeholder!
pub fn extract_icon_png_base64(
    hwnd_opt: Option<isize>,
    exe_path: &str,
    aumid_opt: Option<&str>,
) -> Option<String> {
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
    if lower == "wt"
        || lower == "wt.exe"
        || lower.ends_with(r"\wt.exe")
        || lower.ends_with(r"\windowsterminal.exe")
    {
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
    let ext = base_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("png");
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
                    return Some(
                        base64::engine::general_purpose::STANDARD.encode(out.into_inner()),
                    );
                }
            }
        }
    }
    None
}

pub fn encode_bgra_to_png_base64(
    w: u32,
    h: u32,
    bgra: &[u8],
    premultiplied: bool,
) -> Option<String> {
    if w == 0 || h == 0 || bgra.len() < (w * h * 4) as usize {
        return None;
    }
    let any_alpha = bgra.as_chunks::<4>().0.iter().any(|px| px[3] != 0);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    let mut visible_pixels = 0usize;
    for px in bgra.as_chunks::<4>().0 {
        let a = if !any_alpha {
            if px[0] != 0 || px[1] != 0 || px[2] != 0 {
                255
            } else {
                0
            }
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
    // SAFETY: Initializes COM STA via `ComGuard` and invokes `ActivateApplication` with valid `HSTRING`s.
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
    // SAFETY: `w_uri` stays alive for the synchronous `ShellExecuteW` call.
    let h = unsafe {
        ShellExecuteW(
            None,
            PCWSTR::null(),
            &w_uri,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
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
    if trimmed.is_empty()
        || trimmed.contains('\\')
        || trimmed.contains('/')
        || trimmed.contains(':')
    {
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

fn resolve_safe_existing_local_path(
    raw_path: &str,
    block_windows_apps: bool,
) -> Result<String, String> {
    let p = raw_path.trim().trim_matches('"');
    if p.is_empty() || p.contains('\0') || p.starts_with(r"\\") || p.starts_with("//") {
        return Err("Geçersiz veya ağ yolu (UNC) engellendi.".into());
    }
    if looks_like_uri_scheme(p) {
        return Err(format!("URI şeması engellendi: {p}"));
    }
    if block_windows_apps && is_windows_apps_sandbox_path(p) {
        return Err("Korumalı Microsoft Store / WindowsApps yolu desteklenmiyor.".into());
    }
    let resolved = if Path::new(p).exists() {
        p.to_string()
    } else if block_windows_apps {
        repair_corrupted_windows_path(p)
            .filter(|r| !is_windows_apps_sandbox_path(r))
            .or_else(|| resolve_local_non_sandbox_exe(p))
            .ok_or_else(|| "Dosya veya klasör bulunamadı.".to_string())?
    } else if let Some(found) =
        repair_corrupted_windows_path(p).or_else(|| resolve_executable_path(p))
    {
        found
    } else {
        return Err("Dosya veya klasör bulunamadı.".into());
    };
    if resolved.starts_with(r"\\") || resolved.starts_with("//") {
        return Err("UNC ağ yolları engellendi.".into());
    }
    if block_windows_apps && is_windows_apps_sandbox_path(&resolved) {
        return Err("Korumalı Microsoft Store / WindowsApps yolu desteklenmiyor.".into());
    }
    let path_obj = Path::new(&resolved);
    if !path_obj.exists() {
        return Err("Dosya veya klasör bulunamadı.".into());
    }
    let canonical = std::fs::canonicalize(path_obj).unwrap_or_else(|_| path_obj.to_path_buf());
    let clean_str = canonical.to_string_lossy();
    let clean_path = clean_str.strip_prefix(r"\\?\").unwrap_or(&clean_str);
    if clean_path.starts_with(r"\\") || clean_path.starts_with("//") {
        return Err("UNC ağ yolları engellendi.".into());
    }
    if block_windows_apps && is_windows_apps_sandbox_path(clean_path) {
        return Err("Korumalı Microsoft Store / WindowsApps yolu desteklenmiyor.".into());
    }
    Ok(clean_path.to_string())
}

/// Opens the native Windows File Properties dialog (`ShellExecuteExW` `"properties"` verb)
/// for a validated local non-sandboxed executable, shortcut, file, or folder.
pub fn open_file_properties(raw_path: &str) -> Result<(), String> {
    let clean_path = resolve_safe_existing_local_path(raw_path, true)?;
    let w_path = HSTRING::from(&clean_path);
    // SAFETY: Initializes COM STA via `ComGuard`; `w_path` and static `w!("properties")` stay
    // alive across the synchronous `ShellExecuteExW` call with a properly sized `SHELLEXECUTEINFOW`.
    unsafe {
        let _com = ComGuard::init_sta();
        let mut sei = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_INVOKEIDLIST,
            lpVerb: w!("properties"),
            lpFile: PCWSTR(w_path.as_ptr()),
            nShow: SW_SHOW.0,
            ..Default::default()
        };
        ShellExecuteExW(&mut sei).map_err(|e| format!("Dosya özellikleri açılamadı: {e}"))
    }
}

/// Safely reveals an existing local file or folder in File Explorer via `SHOpenFolderAndSelectItems`.
pub fn reveal_local_path(raw_path: &str) -> Result<(), String> {
    let clean_path = resolve_safe_existing_local_path(raw_path, false)?;
    // SAFETY: Initializes COM STA via `ComGuard`, creates a PIDL from `w_path`, selects it in
    // Explorer, and frees `pidl` deterministically via `ILFree`.
    unsafe {
        let _com = ComGuard::init_sta();
        let w_path = HSTRING::from(&clean_path);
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
    if let Some(app_id) = target
        .strip_prefix("appsfolder:")
        .or_else(|| target.strip_prefix("APPSFOLDER:"))
    {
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
    let dir_ptr = w_dir
        .as_ref()
        .map_or(PCWSTR::null(), |s| PCWSTR(s.as_ptr()));
    // SAFETY: `w_target`, `w_args`, and `w_dir` stay alive across the synchronous `ShellExecuteW` call.
    let h = unsafe {
        ShellExecuteW(
            None,
            PCWSTR::null(),
            &w_target,
            args_ptr,
            dir_ptr,
            SW_SHOWNORMAL,
        )
    };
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
        let rdir_ptr = w_rdir
            .as_ref()
            .map_or(PCWSTR::null(), |s| PCWSTR(s.as_ptr()));
        // SAFETY: `w_reg`, `w_args`, and `w_rdir` stay alive across the synchronous `ShellExecuteW` call.
        let h2 = unsafe {
            ShellExecuteW(
                None,
                PCWSTR::null(),
                &w_reg,
                args_ptr,
                rdir_ptr,
                SW_SHOWNORMAL,
            )
        };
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
pub fn save_file_dialog(
    title: &str,
    default_name: &str,
    filter_label: &str,
    filter_pattern: &str,
) -> Option<String> {
    let title_owned = title.to_string();
    let def_owned = default_name.to_string();
    let label_owned = filter_label.to_string();
    let pat_owned = filter_pattern.to_string();
    std::thread::spawn(move || {
        // SAFETY: Dedicated STA thread initializes COM via `ComGuard`, displays `IFileSaveDialog`,
        // and frees any returned `PWSTR` path via `pwstr_to_string_and_free`.
        unsafe {
            let _com = ComGuard::init_sta();
            let dialog: IFileSaveDialog =
                CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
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
        }
    })
    .join()
    .ok()
    .flatten()
}

fn pick_shell_dialog(title: &str, folder_only: bool) -> Option<String> {
    let title_owned = title.to_string();
    // Run on dedicated STA thread so COM dialog never clashes with the shell UI message pump!
    std::thread::spawn(move || {
        // SAFETY: Dedicated STA thread initializes COM via `ComGuard`, displays `IFileOpenDialog`,
        // and frees any returned `PWSTR` path via `pwstr_to_string_and_free`.
        unsafe {
            let _com = ComGuard::init_sta();
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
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
        }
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
        if name.starts_with('.')
            || name.eq_ignore_ascii_case("desktop.ini")
            || name.eq_ignore_ascii_case("thumbs.db")
        {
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
    // SAFETY: Opens HKCU Run key read-only, checks value existence, and closes `hkey`.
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
    // SAFETY: Creates/opens HKCU Run key, writes NUL-terminated UTF-16 byte slice or deletes
    // value, and closes `hkey` before returning.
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
    let stem = src
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("converted");
    let parent = src.parent().unwrap_or_else(|| Path::new("."));
    let out = parent.join(format!("{stem}_aurora.{ext}"));
    if fmt == image::ImageFormat::Jpeg {
        img.to_rgb8()
            .save_with_format(&out, fmt)
            .map_err(|e| e.to_string())?;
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
    // SAFETY: `w` is a valid NUL-terminated `HSTRING` for the synchronous `ShellExecuteW` call.
    unsafe {
        let _ = ShellExecuteW(
            None,
            PCWSTR::null(),
            &w,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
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
    // SAFETY: `seq` holds valid `INPUT_KEYBOARD` structs passed with exact `size_of::<INPUT>()`.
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
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    Default::default()
                },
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
    // SAFETY: `seq` holds valid `INPUT_KEYBOARD` structs passed with exact `size_of::<INPUT>()`.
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

    // SAFETY: Opens clipboard, bounds DIB header/pixel reads against `GlobalSize`, unlocks
    // `hglob`, and always closes the clipboard before returning.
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
                let required =
                    header_bytes.and_then(|hb| pixel_bytes.and_then(|pb| hb.checked_add(pb)));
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
    dyn_img
        .write_to(&mut full_png, image::ImageFormat::Png)
        .ok()?;
    let thumb = dyn_img.thumbnail(140, 84);
    let mut thumb_png = Cursor::new(Vec::new());
    thumb
        .write_to(&mut thumb_png, image::ImageFormat::Png)
        .ok()?;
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
            if !trimmed.is_empty()
                && Path::new(trimmed).is_dir()
                && seen.insert(trimmed.to_ascii_lowercase())
            {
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
// Test assertions may use unwrap/expect/panic per AGENTS.md §2.1.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn catalog_contains_settings_tools_and_apps() {
        // SAFETY: Initializes COM STA on this test thread before enumerating AppsFolder.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let items = build_full_installed_app_catalog(false);
        assert!(
            items.len() >= 48,
            "Expected at least 48 settings/tools/apps, got {}",
            items.len()
        );
        assert!(
            items.iter().any(|a| a.kind == "setting"),
            "Missing Windows 11 Settings entries"
        );
        assert!(
            items.iter().any(|a| a.kind == "tool"),
            "Missing Windows Admin Tools entries"
        );
        assert!(
            items.iter().any(|a| a.kind == "app"),
            "Missing installed apps from AppsFolder/StartMenu"
        );
    }

    #[test]
    fn title_progress_and_helpers_work() {
        assert_eq!(
            extract_title_progress_percent("Downloading 74% — Chrome"),
            Some(74)
        );
        assert_eq!(extract_title_progress_percent("Project Aurora"), None);
        assert_eq!(friendly_folder_name(r"C:\Users\Demo\Documents"), "Belgeler");
        assert_eq!(
            friendly_folder_name(r"C:\Users\Demo\Downloads"),
            "İndirilenler"
        );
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
        assert!(is_safe_external_uri(
            "https://github.com/MuharremDidici/ProjectAurora"
        ));
        assert!(is_safe_external_uri("mailto:team@aurora.local"));
        assert!(!is_safe_external_uri("ms-msdt:id PCWDiagnostic"));
        assert!(!is_safe_external_uri("search-ms:query=secret"));
        assert!(!is_safe_external_uri("shell:AppsFolder"));
        assert!(!is_safe_external_uri("javascript:alert(1)"));
        assert!(!is_safe_external_uri("file:///C:/Windows/System32/cmd.exe"));
        assert!(!is_safe_external_uri("cmdrun:calc"));
        assert!(!is_safe_external_uri(r"\\attacker-smb\share\payload.exe"));
    }

    #[test]
    fn fast_installed_app_catalog_is_metadata_only_and_complete() {
        assert_eq!(
            package_full_name_to_family_name(
                "5319275A.WhatsAppDesktop_2.2649.103.0_x64__cv1g1gvanyjgm"
            )
            .as_deref(),
            Some("5319275A.WhatsAppDesktop_cv1g1gvanyjgm")
        );
        assert_eq!(
            humanize_msix_display_name(
                Some("WhatsApp"),
                "5319275A.WhatsAppDesktop_2.2649.103.0_x64__cv1g1gvanyjgm"
            )
            .as_deref(),
            Some("WhatsApp")
        );
        assert_eq!(
            humanize_msix_display_name(
                Some("ms-resource:AppStoreName"),
                "Microsoft.WindowsCalculator_11.2607.0.0_x64__8wekyb3d8bbwe"
            )
            .as_deref(),
            Some("Hesap Makinesi")
        );

        // Warm second pass reflects steady-state OS metadata cache; log both cold and warm times.
        let started_cold = std::time::Instant::now();
        let items = build_fast_installed_app_catalog();
        let cold_ms = started_cold.elapsed().as_secs_f64() * 1000.0;
        let started_warm = std::time::Instant::now();
        let items_warm = build_fast_installed_app_catalog();
        let warm_ms = started_warm.elapsed().as_secs_f64() * 1000.0;
        eprintln!(
            "FAST_CATALOG: count={} cold_ms={cold_ms:.2} warm_ms={warm_ms:.2}",
            items.len()
        );
        assert_eq!(items.len(), items_warm.len());
        assert!(
            items.len() >= 48,
            "Expected >= 48 metadata entries, got {}",
            items.len()
        );
        assert!(items.iter().any(|a| a.kind == "setting"));
        assert!(items.iter().any(|a| a.kind == "tool"));
        assert!(items.iter().any(|a| a.kind == "app"));
        assert!(
            items.iter().all(|a| a.icon_base64.is_none()),
            "build_fast_installed_app_catalog must never eagerly encode base64 icons"
        );
    }

    #[test]
    fn straight_bgra_to_premultiplied_enforces_premultiplied_invariant_and_rejects_blank() {
        // 16x16 semi-transparent bright red-blue icon in straight BGRA (B=200, G=100, R=250, A=128)
        let mut straight = Vec::with_capacity(16 * 16 * 4);
        for _ in 0..(16 * 16) {
            straight.extend_from_slice(&[200, 100, 250, 128]);
        }
        let icon = straight_bgra_to_premultiplied_icon(16, 16, &straight, None, 16)
            .expect("valid semi-transparent icon must convert");
        assert!(icon.is_valid());
        assert_eq!((icon.width, icon.height), (16, 16));
        for px in icon.pixels.as_chunks::<4>().0 {
            assert_eq!(px[3], 128);
            assert!(px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3]);
            assert_eq!(px[0], premultiply_channel(200, 128));
            assert_eq!(px[1], premultiply_channel(100, 128));
            assert_eq!(px[2], premultiply_channel(250, 128));
        }

        // Completely transparent 16x16 icon -> rejected cleanly as None
        let blank = vec![0u8; 16 * 16 * 4];
        assert!(straight_bgra_to_premultiplied_icon(16, 16, &blank, None, 16).is_none());

        // Legacy 0-alpha icon with Win32 AND mask (top half opaque=0, bottom half transparent=255)
        let mut legacy = Vec::with_capacity(16 * 16 * 4);
        let mut mask = Vec::with_capacity(16 * 16 * 4);
        for row in 0..16 {
            for _ in 0..16 {
                legacy.extend_from_slice(&[10, 20, 30, 0]);
                let m = if row < 8 { 0u8 } else { 255u8 };
                mask.extend_from_slice(&[m, m, m, 0]);
            }
        }
        let masked = straight_bgra_to_premultiplied_icon(16, 16, &legacy, Some(&mask), 16)
            .expect("legacy masked icon must convert cleanly");
        assert_eq!(&masked.pixels[0..4], &[10, 20, 30, 255]);
        let bottom_off = 12 * 16 * 4;
        assert_eq!(&masked.pixels[bottom_off..bottom_off + 4], &[0, 0, 0, 0]);
    }

    #[test]
    fn extract_icon_bgra_premultiplied_extracts_live_win32_and_rejects_bogus_windowsapps() {
        let icon32 = extract_icon_bgra_premultiplied(r"C:\Windows\System32\notepad.exe", 32)
            .expect("notepad.exe 32px BGRA icon must extract cleanly");
        assert!(icon32.is_valid());
        assert_eq!((icon32.width, icon32.height), (32, 32));
        assert_eq!(icon32.byte_len(), 32 * 32 * 4);
        for px in icon32.pixels.as_chunks::<4>().0 {
            assert!(
                px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3],
                "every pixel must satisfy premultiplied alpha invariant (b,g,r <= a): {px:?}"
            );
        }

        let icon48 = extract_icon_bgra_premultiplied("notepad.exe", 48)
            .expect("bare notepad.exe 48px BGRA icon must resolve and extract");
        assert!(icon48.is_valid());
        assert_eq!((icon48.width, icon48.height), (48, 48));

        if std::env::var_os("GITHUB_ACTIONS").is_none() {
            let settings = extract_icon_bgra_premultiplied(
                "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel",
                48,
            )
            .expect("bare Store Settings AUMID must extract BGRA icon cleanly");
            assert!(settings.is_valid());
            assert_eq!((settings.width, settings.height), (48, 48));
        }

        // Unreadable/missing WindowsApps sandbox binary must NEVER return a bogus generic icon.
        assert!(extract_icon_bgra_premultiplied(
            r"C:\Program Files\WindowsApps\Fake.MissingPkg_1.0\WhatsApp.Root.exe",
            48
        )
        .is_none());
    }

    #[test]
    fn omni_app_noise_filter_and_windows_apps_catalog_metadata_stay_clean() {
        assert!(is_omni_app_noise(
            "Discord",
            "https://www.geeks3d.com/discord/"
        ));
        assert!(is_omni_app_noise(
            "Uninstall DBeaver",
            r"C:\Users\u\DBeaver\Uninstall.exe"
        ));
        assert!(is_omni_app_noise(
            "Python 3.12 Manuals (64-bit)",
            r"C:\Python\Doc\html\index.html"
        ));
        assert!(!is_omni_app_noise(
            "Discord",
            "com.squirrel.Discord.Discord"
        ));
        assert!(!is_omni_app_noise("Brave", "Brave"));
        assert!(!is_omni_app_noise(
            "Aether",
            r"C:\Program Files\Aether\aether.exe"
        ));
        assert!(!is_omni_app_noise("Antigravity", "Google.Antigravity"));
        assert!(!is_omni_app_noise("CS2", "steam://rungameid/730"));

        let kw = clean_app_keywords(
            "Olay Görüntüleyicisi",
            "Microsoft.AutoGenerated.{06BD7DD2-CF25-5B8B-CC06-A72A19BDFC6B}",
        );
        assert!(kw.contains("event viewer"));
        assert!(!kw.contains("autogenerated"));

        let apps = build_windows_apps_catalog_metadata();
        assert!(apps.len() >= 48);
        assert!(apps.iter().all(|a| a.icon_base64.is_none()));
        let noisy: Vec<_> = apps
            .iter()
            .filter(|a| {
                (a.kind == "app" || a.kind == "uwp") && is_omni_app_noise(&a.name, &a.launch_path)
            })
            .map(|a| format!("{} -> {}", a.name, a.launch_path))
            .collect();
        assert!(noisy.is_empty(), "unexpected noisy apps: {noisy:?}");
    }

    #[test]
    fn open_file_properties_blocks_invalid_uri_unc_sandbox_and_missing_paths() {
        for bad in [
            "",
            "   ",
            "C:\\Windows\\notepad.exe\0evil",
            r"\\attacker\share\app.exe",
            "//attacker/share/app.exe",
            "cmdrun:calc.exe",
            "https://example.com",
            "javascript:alert(1)",
            "appsfolder:Microsoft.WindowsTerminal_8wekyb3d8bbwe!App",
            r"C:\Program Files\WindowsApps\Fake.Pkg_1.0\app.exe",
            r"C:\NonExistent\AuroraMissing_987654.exe",
        ] {
            assert!(
                open_file_properties(bad).is_err(),
                "open_file_properties must reject '{bad}'"
            );
        }
        let resolved = resolve_safe_existing_local_path("notepad.exe", true)
            .expect("bare notepad.exe should resolve to System32");
        assert!(resolved.to_ascii_lowercase().ends_with("notepad.exe"));
    }
}
