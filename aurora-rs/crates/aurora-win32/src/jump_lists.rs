use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};

use aurora_core::{AppJumpListSnapshot, JumpListCategory, JumpListItem};
use base64::Engine;
use windows::core::{Interface, GUID, HSTRING, PCWSTR, PROPVARIANT};
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, HWND};
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::StructuredStorage::{IStorage, StgOpenStorageEx, STGFMT_STORAGE};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, IPersistStream,
    IStream, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ, STGM_SHARE_DENY_NONE,
    STGM_SHARE_DENY_WRITE, STGM_SHARE_EXCLUSIVE, STGM_TRANSACTED, STREAM_SEEK_CUR,
};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::PropertiesSystem::{
    IPropertyStore, SHGetPropertyStoreForWindow, PROPERTYKEY,
};
use windows::Win32::UI::Shell::{
    ExtractIconExW, FOLDERID_LocalAppData, FOLDERID_Profile, FOLDERID_ProgramFiles,
    FOLDERID_ProgramFilesX64, FOLDERID_ProgramFilesX86, FOLDERID_RoamingAppData, FOLDERID_System,
    FOLDERID_SystemX86, FOLDERID_UserProgramFiles, FOLDERID_Windows, IShellItem, IShellLinkW,
    SHCreateItemFromIDList, SHCreateMemStream, SHGetKnownFolderPath, SHGetPathFromIDListW,
    SHLoadIndirectString, ShellExecuteW, ShellLink, KF_FLAG_DEFAULT, SIGDN_DESKTOPABSOLUTEPARSING,
    SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY, SLGP_RAWPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, GetWindowThreadProcessId, HICON, SW_SHOWNORMAL,
};

use crate::shell_extras::{
    activate_aumid, encode_bgra_to_png_base64, expand_env_vars, extract_shell_path_icon_base64,
    is_safe_external_uri, is_windows_apps_sandbox_path, launch_target_with_args,
    looks_like_uri_scheme, pwstr_to_string_and_free, repair_corrupted_windows_path,
    resolve_executable_path,
};
use crate::windows_catalog::hicon_to_premultiplied_bgra;

const MAX_DEST_FILE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_CUSTOM_CATEGORIES: usize = 32;
const MAX_ITEMS_PER_CATEGORY: usize = 64;
const MAX_DESTLIST_ENTRIES: usize = 512;
const MAX_AUTO_ITEMS_PER_BUCKET: usize = 12;
const CUSTOM_CATEGORY_FOOTER: u32 = 0xBABF_FBAB;
const CLSID_SHELL_LINK_BYTES: [u8; 16] = [
    0x01, 0x14, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46,
];

/// `PKEY_AppUserModel_ID` = `{9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3}`, pid `5`
const PKEY_APPUSERMODEL_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3),
    pid: 5,
};

/// `PKEY_AppUserModel_IsDestListSeparator` = `{9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3}`, pid `6`
const PKEY_APPUSERMODEL_IS_DEST_LIST_SEPARATOR: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3),
    pid: 6,
};

/// `PKEY_Title` (`FMTID_SummaryInformation`) = `{F29F85E0-4FF9-1068-AB91-08002B27B3D9}`, pid `2`
const PKEY_TITLE: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xF29F85E0_4FF9_1068_AB91_08002B27B3D9),
    pid: 2,
};

const CRC64_POLY: u64 = 0x92C6_4265_D321_39A4;

const fn build_crc64_table() -> [u64; 256] {
    let mut table = [0u64; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut crc = i as u64;
        let mut j = 0;
        while j < 8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ CRC64_POLY;
            } else {
                crc >>= 1;
            }
            j += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

const CRC64_TABLE: [u64; 256] = build_crc64_table();

struct ComGuard(bool);

impl ComGuard {
    unsafe fn init_sta() -> Self {
        // SAFETY: Initializes COM STA on the calling thread; `Drop` calls `CoUninitialize` only
        // when `CoInitializeEx` succeeded (`S_OK` / `S_FALSE`).
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self(hr.is_ok())
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: Balanced with the successful `CoInitializeEx` on this exact thread.
            unsafe { CoUninitialize() };
        }
    }
}

struct HandleGuard(HANDLE);

impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() && !self.0 .0.is_null() {
            // SAFETY: Exclusively owns kernel handle `self.0` and closes it once on Drop.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

struct PidlGuard(*mut ITEMIDLIST);

impl Drop for PidlGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: Exclusively owns the COM task-allocated PIDL and frees it once on Drop.
            unsafe {
                CoTaskMemFree(Some(self.0 as *const _));
            }
        }
    }
}

/// Computes Windows' exact 64-bit Jump List AppID CRC-64 hash over the uppercased UTF-16LE
/// representation of `app_id` (matching `%APPDATA%\Microsoft\Windows\Recent\{Custom,Automatic}Destinations`).
pub fn compute_windows_appid_hash(app_id: &str) -> u64 {
    let mut hash = u64::MAX;
    let mut utf16_buf = [0u16; 2];
    for ch in app_id.chars() {
        for uc in ch.to_uppercase() {
            for unit in uc.encode_utf16(&mut utf16_buf) {
                for b in unit.to_le_bytes() {
                    let idx = ((hash ^ u64::from(b)) & 0xFF) as usize;
                    hash = (hash >> 8) ^ CRC64_TABLE[idx];
                }
            }
        }
    }
    hash
}

/// Resolves Windows indirect resource strings (e.g. `@%SystemRoot%\system32\shell32.dll,-21769`
/// or `@msedge.exe,-1234`) via `SHLoadIndirectString`, falling back cleanly to the trimmed input.
pub fn resolve_indirect_string(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if !trimmed.starts_with('@') {
        return trimmed.to_string();
    }

    if let Some(resolved) = try_sh_load_indirect_string(trimmed) {
        return resolved;
    }

    // If bare module name like `@msedge.exe,-1234`, try resolving module via App Paths / System32.
    if let Some((mod_part, res_id)) = trimmed[1..].split_once(',') {
        let mod_clean = mod_part.trim();
        if !mod_clean.contains('\\') && !mod_clean.contains('/') {
            if let Some(full_mod) = resolve_executable_path(mod_clean) {
                let qualified = format!("@{full_mod},{res_id}");
                if let Some(resolved) = try_sh_load_indirect_string(&qualified) {
                    return resolved;
                }
            }
        }
    }

    trimmed.to_string()
}

fn try_sh_load_indirect_string(source: &str) -> Option<String> {
    let wide_src = HSTRING::from(source);
    let mut out = vec![0u16; 512];
    // SAFETY: `wide_src` is NUL-terminated UTF-16 and `out` is a writable 512-unit UTF-16 slice.
    let hr = unsafe { SHLoadIndirectString(&wide_src, &mut out, None) };
    if hr.is_ok() {
        let len = out.iter().position(|&c| c == 0).unwrap_or(out.len());
        let s = String::from_utf16_lossy(&out[..len]).trim().to_string();
        if !s.is_empty() {
            return Some(s);
        }
    }
    None
}

/// Substitutes the longest matching KnownFolder path prefix in `exe_path` with its `{GUID}` token,
/// enforcing directory-separator boundaries so `C:\Program Files2` never matches `C:\Program Files`.
pub fn substitute_known_folder_guid(
    exe_path: &str,
    known_folders: &[(&str, &str)],
) -> Option<String> {
    let normalized = normalize_win_path(exe_path);
    if normalized.is_empty() {
        return None;
    }
    let norm_low = normalized.to_ascii_lowercase();

    let mut best: Option<(usize, &str)> = None;
    for &(guid, folder_raw) in known_folders {
        let folder = normalize_win_path(folder_raw);
        let folder = folder.trim_end_matches('\\');
        if folder.is_empty() {
            continue;
        }
        let folder_low = folder.to_ascii_lowercase();
        if (norm_low == folder_low
            || (norm_low.starts_with(&folder_low)
                && normalized.as_bytes().get(folder.len()) == Some(&b'\\')))
            && best.is_none_or(|(best_len, _)| folder.len() > best_len)
        {
            best = Some((folder.len(), guid));
        }
    }

    best.map(|(prefix_len, guid)| {
        let suffix = &normalized[prefix_len..];
        format!("{guid}{suffix}")
    })
}

fn normalize_win_path(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"');
    let stripped = trimmed.strip_prefix(r"\\?\").unwrap_or(trimmed);
    stripped.replace('/', "\\")
}

fn collect_live_known_folders() -> Vec<(&'static str, String)> {
    let specs: &[(&str, &GUID)] = &[
        (
            "{6D809377-6AF0-444B-8957-A3773F02200E}",
            &FOLDERID_ProgramFilesX64,
        ),
        (
            "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}",
            &FOLDERID_ProgramFilesX86,
        ),
        (
            "{905E63B6-C1BF-494E-B29C-65B732D3D21A}",
            &FOLDERID_ProgramFiles,
        ),
        ("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}", &FOLDERID_System),
        (
            "{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}",
            &FOLDERID_SystemX86,
        ),
        ("{F38BF404-1D43-42F2-9305-67DE0B28FC23}", &FOLDERID_Windows),
        (
            "{F1B32785-6FBA-4FCF-9D55-7B8E7F157091}",
            &FOLDERID_LocalAppData,
        ),
        (
            "{3EB685DB-65F9-4CF6-A03A-E3EF65729F3D}",
            &FOLDERID_RoamingAppData,
        ),
        (
            "{5CD7AEE2-2219-4A67-B85D-6C9CE15660CB}",
            &FOLDERID_UserProgramFiles,
        ),
        ("{5E6C858F-0E22-4760-9AFE-EA3317B67173}", &FOLDERID_Profile),
    ];

    let mut out = Vec::with_capacity(specs.len());
    for &(guid_str, folder_id) in specs {
        // SAFETY: `folder_id` points to a static `FOLDERID_*` GUID; any returned `PWSTR` is
        // converted and freed via `pwstr_to_string_and_free`.
        let resolved = unsafe {
            SHGetKnownFolderPath(folder_id, KF_FLAG_DEFAULT, None)
                .ok()
                .and_then(|pw| pwstr_to_string_and_free(pw))
        };
        if let Some(path) = resolved.filter(|s| !s.trim().is_empty()) {
            out.push((guid_str, normalize_win_path(&path)));
        }
    }
    out
}

fn resolve_known_folder_candidates(exe_path: &str) -> Vec<String> {
    let live = collect_live_known_folders();
    let pairs: Vec<(&str, &str)> = live.iter().map(|(g, p)| (*g, p.as_str())).collect();
    let mut out = Vec::new();
    if let Some(primary) = substitute_known_folder_guid(exe_path, &pairs) {
        out.push(primary.clone());
        // On 64-bit Windows, FOLDERID_ProgramFilesX64 and FOLDERID_ProgramFiles share the same
        // physical directory; Windows may hash using either GUID depending on process bitness.
        if let Some(rest) = primary.strip_prefix("{6D809377-6AF0-444B-8957-A3773F02200E}") {
            out.push(format!("{{905E63B6-C1BF-494E-B29C-65B732D3D21A}}{rest}"));
        } else if let Some(rest) = primary.strip_prefix("{905E63B6-C1BF-494E-B29C-65B732D3D21A}") {
            out.push(format!("{{6D809377-6AF0-444B-8957-A3773F02200E}}{rest}"));
        }
    }
    out
}

unsafe fn read_prop_string(store: &IPropertyStore, key: &PROPERTYKEY) -> Option<String> {
    // SAFETY: Caller supplies a live COM `IPropertyStore` and valid `PROPERTYKEY` reference.
    let pv: PROPVARIANT = unsafe { store.GetValue(key) }.ok()?;
    if pv.is_empty() {
        return None;
    }
    let s = pv.to_string();
    let trimmed = s.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

unsafe fn read_prop_bool(store: &IPropertyStore, key: &PROPERTYKEY) -> bool {
    // SAFETY: Caller supplies a live COM `IPropertyStore` and valid `PROPERTYKEY` reference.
    let Ok(pv) = (unsafe { store.GetValue(key) }) else {
        return false;
    };
    bool::try_from(&pv).unwrap_or(false)
}

unsafe fn query_hwnd_aumid(raw_hwnd: isize) -> Option<String> {
    if raw_hwnd == 0 {
        return None;
    }
    let hwnd = HWND(raw_hwnd as *mut _);
    // SAFETY: `SHGetPropertyStoreForWindow` validates `hwnd` and returns a COM `IPropertyStore`.
    unsafe {
        if let Ok(store) = SHGetPropertyStoreForWindow::<_, IPropertyStore>(hwnd) {
            if let Some(id) = read_prop_string(&store, &PKEY_APPUSERMODEL_ID) {
                return Some(id);
            }
        }
    }
    None
}

unsafe fn query_hwnd_process_aumid(raw_hwnd: isize) -> Option<String> {
    if raw_hwnd == 0 {
        return None;
    }
    let hwnd = HWND(raw_hwnd as *mut _);
    // SAFETY: Queries `hwnd`'s PID, opens the process with limited query rights (closed by
    // `HandleGuard`), and reads its AUMID into a stack UTF-16 buffer of matching length.
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let Ok(hproc) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return None;
        };
        let _guard = HandleGuard(hproc);
        let mut buf = [0u16; 260];
        let mut len = buf.len() as u32;
        if GetApplicationUserModelId(hproc, &mut len, windows::core::PWSTR(buf.as_mut_ptr()))
            == ERROR_SUCCESS
            && len > 1
        {
            let slice_len = (len as usize).saturating_sub(1).min(buf.len());
            let s = String::from_utf16_lossy(&buf[..slice_len])
                .trim_end_matches('\0')
                .trim()
                .to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
        None
    }
}

unsafe fn read_lnk_metadata(lnk_path: &Path) -> (Option<String>, Option<String>, Option<String>) {
    // SAFETY: Caller has initialized COM STA; creates a `ShellLink`, loads `lnk_path` read-only,
    // and reads its property store, target path, and arguments into stack UTF-16 buffers.
    unsafe {
        let Ok(link): windows::core::Result<IShellLinkW> =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
        else {
            return (None, None, None);
        };
        let Ok(pf): windows::core::Result<IPersistFile> = link.cast() else {
            return (None, None, None);
        };
        let wide = HSTRING::from(lnk_path.to_string_lossy().as_ref());
        if pf.Load(&wide, STGM_READ).is_err() {
            return (None, None, None);
        }

        let aumid = link
            .cast::<IPropertyStore>()
            .ok()
            .and_then(|st| read_prop_string(&st, &PKEY_APPUSERMODEL_ID));

        let mut target_buf = [0u16; 1024];
        let target = if link
            .GetPath(&mut target_buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .is_ok()
        {
            let len = target_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(target_buf.len());
            let raw = String::from_utf16_lossy(&target_buf[..len]);
            let expanded = expand_env_vars(raw.trim());
            if expanded.is_empty() {
                None
            } else {
                Some(normalize_win_path(&expanded))
            }
        } else {
            None
        };

        let mut args_buf = [0u16; 1024];
        let arguments = if link.GetArguments(&mut args_buf).is_ok() {
            let len = args_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(args_buf.len());
            let s = String::from_utf16_lossy(&args_buf[..len])
                .trim()
                .to_string();
            (!s.is_empty()).then_some(s)
        } else {
            None
        };

        (aumid, target, arguments)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShortcutMatch {
    None,
    Exact,
    NameOrSquirrel,
}

fn classify_shortcut_match(
    shortcut_stem_low: &str,
    lnk_target_low: &str,
    lnk_args_low: &str,
    target_norm: &str,
    target_file: &str,
    proc_stem: &str,
    display_low: &str,
) -> ShortcutMatch {
    if !target_norm.is_empty() && lnk_target_low == target_norm {
        return ShortcutMatch::Exact;
    }
    let lnk_file = Path::new(lnk_target_low)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let lnk_stem = Path::new(lnk_target_low)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if (!target_file.is_empty() && lnk_file == target_file)
        || (!proc_stem.is_empty() && lnk_stem == proc_stem)
    {
        return ShortcutMatch::NameOrSquirrel;
    }
    // Squirrel / Electron launchers (e.g. Discord.lnk -> Update.exe --processStart Discord.exe)
    let is_squirrel_or_launcher = lnk_file == "update.exe" || lnk_file == "squirrel.exe";
    let stem_matches = (!proc_stem.is_empty() && shortcut_stem_low == proc_stem)
        || (!display_low.is_empty() && shortcut_stem_low == display_low);
    let args_match = is_squirrel_or_launcher
        && ((!target_file.is_empty() && lnk_args_low.contains(target_file))
            || (!proc_stem.is_empty() && lnk_args_low.contains(proc_stem)));
    if stem_matches || args_match {
        ShortcutMatch::NameOrSquirrel
    } else {
        ShortcutMatch::None
    }
}

fn find_shortcut_aumids(resolved_exe: &str, process_name: &str, display_name: &str) -> Vec<String> {
    let mut roots = Vec::new();
    if let Some(ad) = std::env::var_os("APPDATA") {
        let ad_path = PathBuf::from(ad);
        roots.push((
            ad_path.join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"),
            1usize,
        ));
        roots.push((
            ad_path.join(r"Microsoft\Windows\Start Menu\Programs"),
            3usize,
        ));
    }
    if let Some(pd) = std::env::var_os("ProgramData") {
        roots.push((
            PathBuf::from(pd).join(r"Microsoft\Windows\Start Menu\Programs"),
            3usize,
        ));
    }
    if let Some(up) = std::env::var_os("USERPROFILE") {
        roots.push((PathBuf::from(up).join("Desktop"), 0usize));
    }
    if let Some(pub_dir) = std::env::var_os("PUBLIC") {
        roots.push((PathBuf::from(pub_dir).join("Desktop"), 0usize));
    }

    let target_norm = normalize_win_path(resolved_exe).to_ascii_lowercase();
    let target_file = Path::new(&target_norm)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    let proc_stem = process_name
        .trim()
        .trim_end_matches(".exe")
        .trim_end_matches(".EXE")
        .to_ascii_lowercase();
    let display_low = display_name.trim().to_ascii_lowercase();

    let mut exact_matches = Vec::new();
    let mut name_matches = Vec::new();
    let mut budget = 450usize;

    for (root, max_depth) in roots {
        scan_lnk_tree(
            &root,
            0,
            max_depth,
            &mut budget,
            &target_norm,
            &target_file,
            &proc_stem,
            &display_low,
            &mut exact_matches,
            &mut name_matches,
        );
        if budget == 0 {
            break;
        }
    }

    exact_matches.extend(name_matches);
    exact_matches
}

#[allow(clippy::too_many_arguments)]
fn scan_lnk_tree(
    dir: &Path,
    depth: usize,
    max_depth: usize,
    budget: &mut usize,
    target_norm: &str,
    target_file: &str,
    proc_stem: &str,
    display_low: &str,
    exact_matches: &mut Vec<String>,
    name_matches: &mut Vec<String>,
) {
    if depth > max_depth || *budget == 0 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        if *budget == 0 {
            return;
        }
        let path = entry.path();
        if path.is_dir() {
            if depth < max_depth {
                let s = path.to_string_lossy();
                if !s.contains("Windows Kits") && !s.contains("Maintenance") {
                    scan_lnk_tree(
                        &path,
                        depth + 1,
                        max_depth,
                        budget,
                        target_norm,
                        target_file,
                        proc_stem,
                        display_low,
                        exact_matches,
                        name_matches,
                    );
                }
            }
            continue;
        }

        let is_lnk = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
        if !is_lnk {
            continue;
        }

        let stem_low = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if stem_low.contains("uninstall") || stem_low.contains("readme") {
            continue;
        }

        *budget = budget.saturating_sub(1);
        // SAFETY: Called under `ComGuard::init_sta()` from `query_app_jump_list_multi`.
        let (aumid_opt, lnk_target_opt, lnk_args_opt) = unsafe { read_lnk_metadata(&path) };
        let Some(aumid) = aumid_opt else {
            continue;
        };
        let lnk_low = lnk_target_opt.as_deref().unwrap_or("").to_ascii_lowercase();
        let args_low = lnk_args_opt.as_deref().unwrap_or("").to_ascii_lowercase();
        match classify_shortcut_match(
            &stem_low,
            &lnk_low,
            &args_low,
            target_norm,
            target_file,
            proc_stem,
            display_low,
        ) {
            ShortcutMatch::Exact => exact_matches.push(aumid),
            ShortcutMatch::NameOrSquirrel => name_matches.push(aumid),
            ShortcutMatch::None => {}
        }
    }
}

fn push_unique_candidate(out: &mut Vec<String>, seen: &mut HashSet<String>, cand: &str) {
    let trimmed = cand.trim();
    if trimmed.is_empty() {
        return;
    }
    let key = trimmed.to_ascii_lowercase();
    if seen.insert(key) {
        out.push(trimmed.to_string());
    }
}

fn well_known_fallback_app_ids(exe_stem: &str, proc_stem: &str) -> &'static [&'static str] {
    let match_key = |keys: &[&str]| keys.iter().any(|k| exe_stem == *k || proc_stem == *k);
    if match_key(&["chrome"]) {
        &["Chrome"]
    } else if match_key(&["msedge"]) {
        &["MSEdge"]
    } else if match_key(&["code"]) {
        &["Microsoft.VisualStudioCode"]
    } else if match_key(&["discord"]) {
        &["com.squirrel.Discord.Discord"]
    } else if match_key(&["spotify"]) {
        &["SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"]
    } else if match_key(&["notepad"]) {
        &["Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"]
    } else if match_key(&["mspaint"]) {
        &["Microsoft.Paint_8wekyb3d8bbwe!App"]
    } else {
        &[]
    }
}

fn resolve_app_id_candidates_multi(
    hwnds: &[isize],
    exe_path: &str,
    aumid: Option<&str>,
    process_name: &str,
    display_name: &str,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for &h in hwnds {
        if h == 0 {
            continue;
        }
        // SAFETY: Called under `ComGuard::init_sta()` to read window/process AUMIDs read-only.
        unsafe {
            if let Some(win_aumid) = query_hwnd_aumid(h) {
                push_unique_candidate(&mut out, &mut seen, &win_aumid);
            }
            if let Some(proc_aumid) = query_hwnd_process_aumid(h) {
                push_unique_candidate(&mut out, &mut seen, &proc_aumid);
            }
        }
    }

    if let Some(au) = aumid {
        push_unique_candidate(&mut out, &mut seen, au);
    }

    let trimmed_exe = exe_path.trim().trim_matches('"');
    if let Some(au) = trimmed_exe
        .strip_prefix("appsfolder:")
        .or_else(|| trimmed_exe.strip_prefix("APPSFOLDER:"))
    {
        push_unique_candidate(&mut out, &mut seen, au);
    }

    let mut effective_exe = trimmed_exe.to_string();
    if trimmed_exe.to_ascii_lowercase().ends_with(".lnk") && Path::new(trimmed_exe).is_file() {
        // SAFETY: Called under `ComGuard::init_sta()` to read shortcut AUMID and target path.
        let (lnk_aumid, lnk_target, _) = unsafe { read_lnk_metadata(Path::new(trimmed_exe)) };
        if let Some(au) = lnk_aumid {
            push_unique_candidate(&mut out, &mut seen, &au);
        }
        if let Some(tgt) = lnk_target {
            effective_exe = tgt;
        }
    }

    if let Some(repaired) = repair_corrupted_windows_path(&effective_exe) {
        effective_exe = repaired;
    } else if let Some(resolved) = resolve_executable_path(&effective_exe) {
        effective_exe = resolved;
    }

    let exe_stem = Path::new(&effective_exe)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let proc_stem = process_name
        .trim()
        .trim_end_matches(".exe")
        .trim_end_matches(".EXE")
        .to_ascii_lowercase();

    if exe_stem == "explorer" || proc_stem == "explorer" {
        push_unique_candidate(&mut out, &mut seen, "Microsoft.Windows.Explorer");
    }
    if matches!(exe_stem.as_str(), "wt" | "windowsterminal")
        || matches!(proc_stem.as_str(), "wt" | "windowsterminal")
    {
        push_unique_candidate(
            &mut out,
            &mut seen,
            "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App",
        );
    }

    for lnk_aumid in find_shortcut_aumids(&effective_exe, process_name, display_name) {
        push_unique_candidate(&mut out, &mut seen, &lnk_aumid);
    }

    for &fallback_id in well_known_fallback_app_ids(&exe_stem, &proc_stem) {
        push_unique_candidate(&mut out, &mut seen, fallback_id);
    }

    if !effective_exe.is_empty() && !looks_like_uri_scheme(&effective_exe) {
        for kf in resolve_known_folder_candidates(&effective_exe) {
            push_unique_candidate(&mut out, &mut seen, &kf);
        }
        push_unique_candidate(&mut out, &mut seen, &normalize_win_path(&effective_exe));
    }

    if !trimmed_exe.is_empty() && !looks_like_uri_scheme(trimmed_exe) {
        push_unique_candidate(&mut out, &mut seen, &normalize_win_path(trimmed_exe));
    }

    out
}

fn find_destination_file(dir: &Path, hash: u64, ext: &str) -> Option<PathBuf> {
    let unpadded = dir.join(format!("{hash:x}.{ext}"));
    if unpadded.is_file() {
        return Some(unpadded);
    }
    let padded = dir.join(format!("{hash:016x}.{ext}"));
    if padded.is_file() {
        return Some(padded);
    }
    None
}

#[derive(Debug, Clone)]
pub enum ParsedCustomCategory {
    Tasks(Vec<JumpListItem>),
    Custom {
        title: String,
        items: Vec<JumpListItem>,
    },
    Known(u32), // 1 = Frequent, 2 = Recent
}

unsafe fn stream_read_exact(stream: &IStream, buf: &mut [u8]) -> bool {
    let mut total = 0usize;
    while total < buf.len() {
        let mut read = 0u32;
        let rem = &mut buf[total..];
        // SAFETY: `rem` is a valid mutable slice of `rem.len()` bytes for `IStream::Read`.
        let hr = unsafe {
            stream.Read(
                rem.as_mut_ptr() as *mut _,
                rem.len() as u32,
                Some(&mut read),
            )
        };
        if hr.is_err() || read == 0 {
            return false;
        }
        total += read as usize;
    }
    true
}

unsafe fn stream_read_u16(stream: &IStream) -> Option<u16> {
    let mut b = [0u8; 2];
    // SAFETY: Caller supplies a live COM `IStream`.
    if unsafe { stream_read_exact(stream, &mut b) } {
        Some(u16::from_le_bytes(b))
    } else {
        None
    }
}

unsafe fn stream_read_u32(stream: &IStream) -> Option<u32> {
    let mut b = [0u8; 4];
    // SAFETY: Caller supplies a live COM `IStream`.
    if unsafe { stream_read_exact(stream, &mut b) } {
        Some(u32::from_le_bytes(b))
    } else {
        None
    }
}

/// Parses a Windows `.customDestinations-ms` binary buffer into structured categories
/// using COM `SHCreateMemStream` + `ShellLink` `IPersistStream::Load`.
pub fn parse_custom_destinations_bytes(
    bytes: &[u8],
    default_app_exe: &str,
    default_aumid: Option<&str>,
) -> Vec<ParsedCustomCategory> {
    if bytes.len() < 12 || bytes.len() as u64 > MAX_DEST_FILE_BYTES {
        return Vec::new();
    }
    let mut icon_cache = HashMap::new();
    // SAFETY: Initializes COM STA via `ComGuard`, wraps bounded `bytes` in `SHCreateMemStream`,
    // and reads bounded category/ShellLink counts from the stream.
    unsafe {
        let _com = ComGuard::init_sta();
        let Some(stream) = SHCreateMemStream(Some(bytes)) else {
            return Vec::new();
        };

        let Some(_version) = stream_read_u32(&stream) else {
            return Vec::new();
        };
        let Some(cat_count_raw) = stream_read_u32(&stream) else {
            return Vec::new();
        };
        let Some(_reserved) = stream_read_u32(&stream) else {
            return Vec::new();
        };

        let cat_count = (cat_count_raw as usize).min(MAX_CUSTOM_CATEGORIES);
        let mut out = Vec::with_capacity(cat_count);

        for _ in 0..cat_count {
            let Some(cat_type) = stream_read_u32(&stream) else {
                break;
            };
            match cat_type {
                0 => {
                    // Custom named category
                    let Some(char_len) = stream_read_u16(&stream) else {
                        break;
                    };
                    if char_len as usize > 1024 {
                        break;
                    }
                    let mut raw_title = vec![0u8; (char_len as usize) * 2];
                    if !raw_title.is_empty() && !stream_read_exact(&stream, &mut raw_title) {
                        break;
                    }
                    let u16s: Vec<u16> = raw_title
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|c| u16::from_le_bytes(*c))
                        .collect();
                    let title = resolve_indirect_string(
                        String::from_utf16_lossy(&u16s).trim_end_matches('\0'),
                    );

                    let Some(item_count_raw) = stream_read_u32(&stream) else {
                        break;
                    };
                    let item_count = (item_count_raw as usize).min(MAX_ITEMS_PER_CATEGORY);
                    let mut items = Vec::with_capacity(item_count);
                    let mut ok = true;
                    for _ in 0..item_count {
                        let Some(item) = load_prefixed_shell_link_from_stream(
                            &stream,
                            "custom",
                            default_app_exe,
                            default_aumid,
                            &mut icon_cache,
                        ) else {
                            ok = false;
                            break;
                        };
                        items.push(item);
                    }
                    if !ok {
                        if !items.is_empty() {
                            out.push(ParsedCustomCategory::Custom { title, items });
                        }
                        break;
                    }
                    let Some(footer) = stream_read_u32(&stream) else {
                        out.push(ParsedCustomCategory::Custom { title, items });
                        break;
                    };
                    out.push(ParsedCustomCategory::Custom { title, items });
                    if footer != CUSTOM_CATEGORY_FOOTER {
                        break;
                    }
                }
                1 => {
                    // Known category: 1 = Frequent, 2 = Recent
                    let Some(known_id) = stream_read_u32(&stream) else {
                        break;
                    };
                    let Some(footer) = stream_read_u32(&stream) else {
                        out.push(ParsedCustomCategory::Known(known_id));
                        break;
                    };
                    out.push(ParsedCustomCategory::Known(known_id));
                    if footer != CUSTOM_CATEGORY_FOOTER {
                        break;
                    }
                }
                2 => {
                    // Tasks category
                    let Some(item_count_raw) = stream_read_u32(&stream) else {
                        break;
                    };
                    let item_count = (item_count_raw as usize).min(MAX_ITEMS_PER_CATEGORY);
                    let mut items = Vec::with_capacity(item_count);
                    let mut ok = true;
                    for _ in 0..item_count {
                        let Some(item) = load_prefixed_shell_link_from_stream(
                            &stream,
                            "tasks",
                            default_app_exe,
                            default_aumid,
                            &mut icon_cache,
                        ) else {
                            ok = false;
                            break;
                        };
                        items.push(item);
                    }
                    if !ok {
                        if !items.is_empty() {
                            out.push(ParsedCustomCategory::Tasks(items));
                        }
                        break;
                    }
                    let Some(footer) = stream_read_u32(&stream) else {
                        out.push(ParsedCustomCategory::Tasks(items));
                        break;
                    };
                    out.push(ParsedCustomCategory::Tasks(items));
                    if footer != CUSTOM_CATEGORY_FOOTER {
                        break;
                    }
                }
                _ => break,
            }
        }

        out
    }
}

unsafe fn load_prefixed_shell_link_from_stream(
    stream: &IStream,
    category_kind: &str,
    default_app_exe: &str,
    default_aumid: Option<&str>,
    icon_cache: &mut HashMap<(String, i32), Option<String>>,
) -> Option<JumpListItem> {
    // SAFETY: Caller supplies a live COM `IStream` on a COM-initialized thread.
    unsafe {
        let mut clsid = [0u8; 16];
        if !stream_read_exact(stream, &mut clsid) || clsid != CLSID_SHELL_LINK_BYTES {
            return None;
        }
        load_shell_link_from_stream(
            stream,
            category_kind,
            None,
            default_app_exe,
            default_aumid,
            icon_cache,
        )
    }
}

unsafe fn load_shell_link_from_stream(
    stream: &IStream,
    category_kind: &str,
    fallback_label: Option<&str>,
    default_app_exe: &str,
    default_aumid: Option<&str>,
    icon_cache: &mut HashMap<(String, i32), Option<String>>,
) -> Option<JumpListItem> {
    // SAFETY: Caller has initialized COM STA; creates a `ShellLink` and loads it from `stream`.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let persist: IPersistStream = link.cast().ok()?;
        persist.Load(stream).ok()?;
        Some(extract_shell_link_item(
            &link,
            category_kind,
            fallback_label,
            default_app_exe,
            default_aumid,
            icon_cache,
        ))
    }
}

unsafe fn extract_shell_link_item(
    link: &IShellLinkW,
    category_kind: &str,
    fallback_label: Option<&str>,
    default_app_exe: &str,
    default_aumid: Option<&str>,
    icon_cache: &mut HashMap<(String, i32), Option<String>>,
) -> JumpListItem {
    // SAFETY: Caller supplies a loaded `IShellLinkW` on a COM-initialized thread; all string
    // out-buffers are stack-allocated, any returned PIDL is freed by `PidlGuard`, and any
    // returned `PWSTR` is freed by `pwstr_to_string_and_free`.
    unsafe {
        let prop_store = link.cast::<IPropertyStore>().ok();
        if let Some(ref st) = prop_store {
            if read_prop_bool(st, &PKEY_APPUSERMODEL_IS_DEST_LIST_SEPARATOR) {
                return JumpListItem {
                    id: String::new(),
                    title: String::new(),
                    target_path: String::new(),
                    arguments: String::new(),
                    working_dir: String::new(),
                    aumid: None,
                    icon_b64: None,
                    category_kind: category_kind.to_string(),
                    is_separator: true,
                };
            }
        }

        let prop_title = prop_store
            .as_ref()
            .and_then(|st| read_prop_string(st, &PKEY_TITLE));
        let prop_aumid = prop_store
            .as_ref()
            .and_then(|st| read_prop_string(st, &PKEY_APPUSERMODEL_ID));

        let mut path_buf = [0u16; 1024];
        let mut target_path = if link
            .GetPath(&mut path_buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .is_ok()
        {
            let len = path_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(path_buf.len());
            let raw = String::from_utf16_lossy(&path_buf[..len]);
            let expanded = expand_env_vars(raw.trim());
            normalize_win_path(&expanded)
        } else {
            String::new()
        };

        let mut pidl_display_name: Option<String> = None;
        if let Ok(raw_pidl) = link.GetIDList() {
            let _pidl_guard = PidlGuard(raw_pidl);
            if !raw_pidl.is_null() {
                if target_path.is_empty() {
                    let mut pbuf = [0u16; 260];
                    if SHGetPathFromIDListW(raw_pidl, &mut pbuf).as_bool() {
                        let len = pbuf.iter().position(|&c| c == 0).unwrap_or(pbuf.len());
                        target_path = normalize_win_path(&String::from_utf16_lossy(&pbuf[..len]));
                    }
                }
                if let Ok(item) = SHCreateItemFromIDList::<IShellItem>(raw_pidl) {
                    if target_path.is_empty() {
                        if let Some(p) = item
                            .GetDisplayName(SIGDN_FILESYSPATH)
                            .ok()
                            .and_then(|pw| pwstr_to_string_and_free(pw))
                            .or_else(|| {
                                item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)
                                    .ok()
                                    .and_then(|pw| pwstr_to_string_and_free(pw))
                            })
                        {
                            target_path = p.trim().to_string();
                        }
                    }
                    pidl_display_name = item
                        .GetDisplayName(SIGDN_NORMALDISPLAY)
                        .ok()
                        .and_then(|pw| pwstr_to_string_and_free(pw))
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                }
            }
        }

        if target_path.is_empty() {
            if let Some(fb) = fallback_label.map(str::trim).filter(|s| !s.is_empty()) {
                if !fb.to_ascii_lowercase().starts_with("knownfolder:") {
                    target_path = fb.to_string();
                }
            }
        }

        let mut args_buf = [0u16; 2048];
        let arguments = if link.GetArguments(&mut args_buf).is_ok() {
            let len = args_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(args_buf.len());
            String::from_utf16_lossy(&args_buf[..len])
                .trim()
                .to_string()
        } else {
            String::new()
        };

        let mut wd_buf = [0u16; 1024];
        let working_dir = if link.GetWorkingDirectory(&mut wd_buf).is_ok() {
            let len = wd_buf.iter().position(|&c| c == 0).unwrap_or(wd_buf.len());
            let raw = String::from_utf16_lossy(&wd_buf[..len]);
            normalize_win_path(&expand_env_vars(raw.trim()))
        } else {
            String::new()
        };

        let mut desc_buf = [0u16; 1024];
        let description = if link.GetDescription(&mut desc_buf).is_ok() {
            let len = desc_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(desc_buf.len());
            String::from_utf16_lossy(&desc_buf[..len])
                .trim()
                .to_string()
        } else {
            String::new()
        };

        let title = prop_title
            .map(|t| resolve_indirect_string(&t))
            .filter(|t| !t.is_empty())
            .or_else(|| {
                if description.is_empty() {
                    None
                } else {
                    let r = resolve_indirect_string(&description);
                    if r.is_empty() {
                        None
                    } else {
                        Some(r)
                    }
                }
            })
            .or(pidl_display_name)
            .or_else(|| {
                let p = Path::new(&target_path);
                p.file_name()
                    .and_then(|s| s.to_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            })
            .or_else(|| {
                fallback_label
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or_default();

        let mut icon_buf = [0u16; 1024];
        let mut icon_idx = 0i32;
        let icon_loc = if link.GetIconLocation(&mut icon_buf, &mut icon_idx).is_ok() {
            let len = icon_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(icon_buf.len());
            let raw = String::from_utf16_lossy(&icon_buf[..len]);
            normalize_win_path(&expand_env_vars(raw.trim()))
        } else {
            String::new()
        };

        let effective_aumid = prop_aumid.or_else(|| default_aumid.map(str::to_string));
        let icon_b64 = extract_jump_item_icon_24(
            &icon_loc,
            icon_idx,
            &target_path,
            effective_aumid.as_deref(),
            default_app_exe,
            icon_cache,
        );

        JumpListItem {
            id: String::new(),
            title,
            target_path,
            arguments,
            working_dir,
            aumid: effective_aumid,
            icon_b64,
            category_kind: category_kind.to_string(),
            is_separator: false,
        }
    }
}

fn extract_jump_item_icon_24(
    icon_loc: &str,
    icon_idx: i32,
    target_path: &str,
    aumid: Option<&str>,
    default_app_exe: &str,
    cache: &mut HashMap<(String, i32), Option<String>>,
) -> Option<String> {
    if !icon_loc.is_empty() {
        let resolved_loc =
            resolve_executable_path(icon_loc).unwrap_or_else(|| icon_loc.to_string());
        let cache_key = (resolved_loc.to_ascii_lowercase(), icon_idx);
        if let Some(cached) = cache.get(&cache_key) {
            return cached.clone();
        }
        let extracted = extract_icon_from_location_24(&resolved_loc, icon_idx).or_else(|| {
            if !is_windows_apps_sandbox_path(&resolved_loc) && Path::new(&resolved_loc).exists() {
                extract_shell_path_icon_base64(&resolved_loc, 24)
            } else {
                None
            }
        });
        cache.insert(cache_key, extracted.clone());
        if extracted.is_some() {
            return extracted;
        }
    }

    if !target_path.is_empty() && !is_windows_apps_sandbox_path(target_path) {
        let key = (target_path.to_ascii_lowercase(), -1);
        if let Some(cached) = cache.get(&key) {
            return cached.clone();
        }
        let extracted = if !looks_like_uri_scheme(target_path) || target_path.starts_with("::{") {
            extract_shell_path_icon_base64(target_path, 24)
        } else {
            None
        };
        cache.insert(key, extracted.clone());
        if extracted.is_some() {
            return extracted;
        }
    }

    if let Some(au) = aumid.map(str::trim).filter(|s| !s.is_empty()) {
        let shell_uri = format!(r"shell:AppsFolder\{au}");
        let key = (shell_uri.to_ascii_lowercase(), -2);
        if let Some(cached) = cache.get(&key) {
            return cached.clone();
        }
        let extracted = extract_shell_path_icon_base64(&shell_uri, 24);
        cache.insert(key, extracted.clone());
        if extracted.is_some() {
            return extracted;
        }
    }

    if !default_app_exe.is_empty() && !is_windows_apps_sandbox_path(default_app_exe) {
        let resolved =
            resolve_executable_path(default_app_exe).unwrap_or_else(|| default_app_exe.to_string());
        let key = (resolved.to_ascii_lowercase(), -3);
        if let Some(cached) = cache.get(&key) {
            return cached.clone();
        }
        let extracted = if Path::new(&resolved).exists() {
            extract_shell_path_icon_base64(&resolved, 24)
        } else {
            None
        };
        cache.insert(key, extracted.clone());
        return extracted;
    }

    None
}

fn extract_icon_from_location_24(path: &str, icon_idx: i32) -> Option<String> {
    if path.trim().is_empty() || is_windows_apps_sandbox_path(path) {
        return None;
    }
    // SAFETY: Extracts up to one small and large `HICON` via `ExtractIconExW`, converts the chosen
    // icon to PNG, and destroys both returned `HICON` handles before exiting.
    unsafe {
        let w_path = HSTRING::from(path);
        let mut h_small = HICON::default();
        let mut h_large = HICON::default();
        let count = ExtractIconExW(&w_path, icon_idx, Some(&mut h_large), Some(&mut h_small), 1);
        if count == 0 || count == u32::MAX {
            return None;
        }
        let chosen = if !h_small.0.is_null() {
            h_small
        } else {
            h_large
        };
        let b64 = if !chosen.0.is_null() {
            hicon_to_24px_png_base64(chosen)
        } else {
            None
        };
        if !h_small.0.is_null() {
            let _ = DestroyIcon(h_small);
        }
        if !h_large.0.is_null() {
            let _ = DestroyIcon(h_large);
        }
        b64
    }
}

unsafe fn hicon_to_24px_png_base64(hicon: HICON) -> Option<String> {
    // SAFETY: Caller passes a valid `HICON` for read-only BGRA extraction.
    let (w, h, premul_bgra) = unsafe { hicon_to_premultiplied_bgra(hicon) }?;
    if w <= 24 && h <= 24 {
        return encode_bgra_to_png_base64(w, h, &premul_bgra, true);
    }
    let mut rgba = Vec::with_capacity(premul_bgra.len());
    for px in premul_bgra.as_chunks::<4>().0 {
        let a = px[3];
        if a > 0 && a < 255 {
            let inv = 255.0 / f32::from(a);
            rgba.extend_from_slice(&[
                (f32::from(px[2]) * inv).min(255.0) as u8,
                (f32::from(px[1]) * inv).min(255.0) as u8,
                (f32::from(px[0]) * inv).min(255.0) as u8,
                a,
            ]);
        } else {
            rgba.extend_from_slice(&[px[2], px[1], px[0], a]);
        }
    }
    let img = image::RgbaImage::from_raw(w, h, rgba)?;
    let resized = image::DynamicImage::ImageRgba8(img).resize_exact(
        24,
        24,
        image::imageops::FilterType::Lanczos3,
    );
    let mut out = Cursor::new(Vec::with_capacity(1024));
    resized.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(base64::engine::general_purpose::STANDARD.encode(out.into_inner()))
}

#[derive(Debug, Clone)]
struct DestListEntry {
    entry_id: u64,
    access_count: f32,
    last_access_ft: u64,
    pin_status: i32,
    label: String,
}

fn parse_dest_list_bytes(bytes: &[u8]) -> Vec<DestListEntry> {
    if bytes.len() < 32 || bytes.len() as u64 > MAX_DEST_FILE_BYTES {
        return Vec::new();
    }
    let version = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let total = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let total = total.min(MAX_DESTLIST_ENTRIES);

    let (fixed_len, trailing_len) = if version >= 3 {
        (128usize, 4usize)
    } else {
        (112usize, 0usize)
    };

    let mut out = Vec::with_capacity(total.min(64));
    let mut off = 32usize;
    for _ in 0..total {
        if off + fixed_len + 2 > bytes.len() {
            break;
        }
        let entry_id = u64::from_le_bytes(bytes[off + 88..off + 96].try_into().unwrap_or([0; 8]));
        let access_count =
            f32::from_le_bytes(bytes[off + 96..off + 100].try_into().unwrap_or([0; 4]));
        let last_access_ft =
            u64::from_le_bytes(bytes[off + 100..off + 108].try_into().unwrap_or([0; 8]));
        let pin_status = i32::from_le_bytes(
            bytes[off + 108..off + 112]
                .try_into()
                .unwrap_or([-1i8 as u8; 4]),
        );

        let str_chars =
            u16::from_le_bytes([bytes[off + fixed_len], bytes[off + fixed_len + 1]]) as usize;
        if str_chars > 4096 {
            break;
        }
        let str_bytes = str_chars * 2;
        let str_start = off + fixed_len + 2;
        let next_off = match str_start
            .checked_add(str_bytes)
            .and_then(|v| v.checked_add(trailing_len))
        {
            Some(v) if v <= bytes.len() => v,
            _ => break,
        };
        let u16s: Vec<u16> = bytes[str_start..str_start + str_bytes]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        let label = String::from_utf16_lossy(&u16s)
            .trim_end_matches('\0')
            .trim()
            .to_string();

        out.push(DestListEntry {
            entry_id,
            access_count,
            last_access_ft,
            pin_status,
            label,
        });
        off = next_off;
    }
    out
}

#[derive(Default)]
struct AutoDestinationsData {
    pinned: Vec<JumpListItem>,
    recent: Vec<JumpListItem>,
    frequent: Vec<JumpListItem>,
}

fn read_all_from_istream(stream: &IStream, max_bytes: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    loop {
        let mut read = 0u32;
        // SAFETY: `chunk` is a writable 4096-byte stack buffer matching the byte count passed to `Read`.
        let hr = unsafe {
            stream.Read(
                chunk.as_mut_ptr() as *mut _,
                chunk.len() as u32,
                Some(&mut read),
            )
        };
        if read > 0 {
            let take = (read as usize).min(max_bytes.saturating_sub(out.len()));
            out.extend_from_slice(&chunk[..take]);
            if out.len() >= max_bytes {
                break;
            }
        }
        if hr.is_err() || read == 0 {
            break;
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn parse_automatic_destinations_file(
    path: &Path,
    need_recent: bool,
    need_frequent: bool,
    default_app_exe: &str,
    default_aumid: Option<&str>,
) -> AutoDestinationsData {
    let mut data = AutoDestinationsData::default();
    let Ok(meta) = std::fs::metadata(path) else {
        return data;
    };
    if meta.len() == 0 || meta.len() > MAX_DEST_FILE_BYTES {
        return data;
    }

    // SAFETY: Initializes COM STA via `ComGuard`, opens the OLE structured storage file read-only
    // via `StgOpenStorageEx`, and parses bounded streams safely.
    unsafe {
        let _com = ComGuard::init_sta();
        let w_path = HSTRING::from(path.to_string_lossy().as_ref());
        let mut stg_opt: Option<IStorage> = None;
        let open_res = StgOpenStorageEx(
            &w_path,
            STGM_READ | STGM_SHARE_DENY_WRITE,
            STGFMT_STORAGE,
            0,
            None,
            None,
            &IStorage::IID,
            &mut stg_opt as *mut Option<IStorage> as *mut *mut core::ffi::c_void,
        )
        .or_else(|_| {
            stg_opt = None;
            StgOpenStorageEx(
                &w_path,
                STGM_READ | STGM_SHARE_DENY_NONE | STGM_TRANSACTED,
                STGFMT_STORAGE,
                0,
                None,
                None,
                &IStorage::IID,
                &mut stg_opt as *mut Option<IStorage> as *mut *mut core::ffi::c_void,
            )
        });
        if open_res.is_err() {
            return data;
        }
        let Some(stg) = stg_opt else {
            return data;
        };

        let w_dest_list = HSTRING::from("DestList");
        let Ok(dest_stream) =
            stg.OpenStream(&w_dest_list, None, STGM_READ | STGM_SHARE_EXCLUSIVE, 0)
        else {
            return data;
        };
        let Some(dest_bytes) = read_all_from_istream(&dest_stream, MAX_DEST_FILE_BYTES as usize)
        else {
            return data;
        };
        let entries = parse_dest_list_bytes(&dest_bytes);
        if entries.is_empty() {
            return data;
        }

        let mut pinned_entries: Vec<&DestListEntry> =
            entries.iter().filter(|e| e.pin_status >= 0).collect();
        pinned_entries.sort_by_key(|e| e.pin_status);
        pinned_entries.truncate(MAX_AUTO_ITEMS_PER_BUCKET);

        let mut unpinned: Vec<&DestListEntry> =
            entries.iter().filter(|e| e.pin_status < 0).collect();

        let mut recent_entries: Vec<&DestListEntry> = Vec::new();
        if need_recent {
            unpinned.sort_by_key(|a| std::cmp::Reverse(a.last_access_ft));
            recent_entries = unpinned
                .iter()
                .copied()
                .take(MAX_AUTO_ITEMS_PER_BUCKET)
                .collect();
        }

        let mut frequent_entries: Vec<&DestListEntry> = Vec::new();
        if need_frequent {
            unpinned.sort_by(|a, b| {
                b.access_count
                    .total_cmp(&a.access_count)
                    .then(b.last_access_ft.cmp(&a.last_access_ft))
            });
            frequent_entries = unpinned
                .iter()
                .copied()
                .take(MAX_AUTO_ITEMS_PER_BUCKET)
                .collect();
        }

        let mut icon_cache = HashMap::new();
        let mut load_bucket = |bucket: &[&DestListEntry], kind: &str| -> Vec<JumpListItem> {
            let mut items = Vec::with_capacity(bucket.len());
            for entry in bucket {
                let stream_name = HSTRING::from(format!("{:x}", entry.entry_id));
                let Ok(item_stream) =
                    stg.OpenStream(&stream_name, None, STGM_READ | STGM_SHARE_EXCLUSIVE, 0)
                else {
                    continue;
                };
                // Reset stream cursor just in case, though OpenStream starts at 0.
                let _ = item_stream.Seek(0, STREAM_SEEK_CUR, None);
                if let Some(item) = load_shell_link_from_stream(
                    &item_stream,
                    kind,
                    Some(&entry.label),
                    default_app_exe,
                    default_aumid,
                    &mut icon_cache,
                ) {
                    if !item.is_separator
                        && (!item.title.is_empty() || !item.target_path.is_empty())
                    {
                        items.push(item);
                    }
                }
            }
            items
        };

        data.pinned = load_bucket(&pinned_entries, "pinned");
        data.recent = load_bucket(&recent_entries, "recent");
        data.frequent = load_bucket(&frequent_entries, "frequent");
    }

    data
}

fn clean_category_items(items: Vec<JumpListItem>) -> Vec<JumpListItem> {
    let mut cleaned = Vec::with_capacity(items.len());
    let mut seen = HashSet::new();
    for item in items {
        if item.is_separator {
            if !cleaned.is_empty()
                && !cleaned
                    .last()
                    .is_some_and(|prev: &JumpListItem| prev.is_separator)
            {
                cleaned.push(item);
            }
            continue;
        }
        if item.title.trim().is_empty()
            && item.target_path.trim().is_empty()
            && item.aumid.as_deref().is_none_or(|a| a.trim().is_empty())
        {
            continue;
        }
        let dedup_key = format!(
            "{}|{}|{}",
            item.title.to_ascii_lowercase(),
            item.target_path.to_ascii_lowercase(),
            item.arguments.to_ascii_lowercase()
        );
        if seen.insert(dedup_key) {
            cleaned.push(item);
        }
    }
    while cleaned.last().is_some_and(|item| item.is_separator) {
        cleaned.pop();
    }
    cleaned
}

fn read_custom_destinations_file(
    path: &Path,
    default_app_exe: &str,
    default_aumid: Option<&str>,
) -> Vec<ParsedCustomCategory> {
    let Ok(meta) = std::fs::metadata(path) else {
        return Vec::new();
    };
    if meta.len() < 12 || meta.len() > MAX_DEST_FILE_BYTES {
        return Vec::new();
    }
    let Ok(bytes) = std::fs::read(path) else {
        return Vec::new();
    };
    parse_custom_destinations_bytes(&bytes, default_app_exe, default_aumid)
}

fn assemble_snapshot_for_candidate(
    app_id: &str,
    custom_path: Option<&Path>,
    auto_path: Option<&Path>,
    default_app_exe: &str,
    default_aumid: Option<&str>,
) -> AppJumpListSnapshot {
    let custom_cats = custom_path
        .map(|p| read_custom_destinations_file(p, default_app_exe, default_aumid))
        .unwrap_or_default();

    let has_custom_known_recent = custom_cats
        .iter()
        .any(|c| matches!(c, ParsedCustomCategory::Known(2)));
    let has_custom_known_frequent = custom_cats
        .iter()
        .any(|c| matches!(c, ParsedCustomCategory::Known(1)));
    let has_any_custom_categories = !custom_cats.is_empty();

    let need_auto_recent = has_custom_known_recent || !has_any_custom_categories;
    let need_auto_frequent = has_custom_known_frequent;

    let mut auto_data = auto_path
        .map(|p| {
            parse_automatic_destinations_file(
                p,
                need_auto_recent,
                need_auto_frequent,
                default_app_exe,
                default_aumid,
            )
        })
        .unwrap_or_default();

    let mut categories: Vec<JumpListCategory> = Vec::new();

    let pinned_clean = clean_category_items(std::mem::take(&mut auto_data.pinned));
    if !pinned_clean.is_empty() {
        categories.push(JumpListCategory {
            title: "Sabitlenenler".into(),
            kind: "pinned".into(),
            items: pinned_clean,
        });
    }

    for cat in custom_cats {
        match cat {
            ParsedCustomCategory::Tasks(items) => {
                let items = clean_category_items(items);
                if !items.is_empty() {
                    categories.push(JumpListCategory {
                        title: "Görevler".into(),
                        kind: "tasks".into(),
                        items,
                    });
                }
            }
            ParsedCustomCategory::Custom { title, items } => {
                let items = clean_category_items(items);
                if !items.is_empty() {
                    categories.push(JumpListCategory {
                        title: if title.trim().is_empty() {
                            "Özel".into()
                        } else {
                            title
                        },
                        kind: "custom".into(),
                        items,
                    });
                }
            }
            ParsedCustomCategory::Known(1) => {
                let items = clean_category_items(std::mem::take(&mut auto_data.frequent));
                if !items.is_empty() {
                    categories.push(JumpListCategory {
                        title: "Sık Kullanılanlar".into(),
                        kind: "frequent".into(),
                        items,
                    });
                }
            }
            ParsedCustomCategory::Known(2) => {
                let items = clean_category_items(std::mem::take(&mut auto_data.recent));
                if !items.is_empty() {
                    categories.push(JumpListCategory {
                        title: "Son Kullanılanlar".into(),
                        kind: "recent".into(),
                        items,
                    });
                }
            }
            ParsedCustomCategory::Known(_) => {}
        }
    }

    if !has_any_custom_categories {
        let items = clean_category_items(std::mem::take(&mut auto_data.recent));
        if !items.is_empty() {
            categories.push(JumpListCategory {
                title: "Son Kullanılanlar".into(),
                kind: "recent".into(),
                items,
            });
        }
    }

    let mut next_idx = 0usize;
    for cat in &mut categories {
        for item in &mut cat.items {
            item.id = format!("jl-{next_idx}");
            next_idx += 1;
        }
    }

    AppJumpListSnapshot {
        app_id: app_id.to_string(),
        categories,
    }
}

/// Resolves the Windows AppUserModelID across all provided window handles and parses
/// `.customDestinations-ms` and `.automaticDestinations-ms` Jump List entries.
pub fn query_app_jump_list_multi(
    hwnds: &[isize],
    exe_path: &str,
    aumid: Option<&str>,
    process_name: &str,
    display_name: &str,
) -> AppJumpListSnapshot {
    // SAFETY: Initializes COM STA via `ComGuard` for the duration of Jump List querying on this thread.
    unsafe {
        let _com = ComGuard::init_sta();
        let candidates =
            resolve_app_id_candidates_multi(hwnds, exe_path, aumid, process_name, display_name);
        let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) else {
            return AppJumpListSnapshot {
                app_id: candidates.into_iter().next().unwrap_or_default(),
                categories: Vec::new(),
            };
        };

        let custom_dir = appdata.join(r"Microsoft\Windows\Recent\CustomDestinations");
        let auto_dir = appdata.join(r"Microsoft\Windows\Recent\AutomaticDestinations");

        let resolved_exe = repair_corrupted_windows_path(exe_path)
            .or_else(|| resolve_executable_path(exe_path))
            .unwrap_or_else(|| exe_path.trim().trim_matches('"').to_string());

        let mut fallback_empty: Option<AppJumpListSnapshot> = None;

        for cand in &candidates {
            let hash = compute_windows_appid_hash(cand);
            let custom_file = find_destination_file(&custom_dir, hash, "customDestinations-ms");
            let auto_file = find_destination_file(&auto_dir, hash, "automaticDestinations-ms");
            if custom_file.is_none() && auto_file.is_none() {
                continue;
            }
            let effective_default_aumid =
                aumid.or_else(|| cand.contains('!').then_some(cand.as_str()));
            let snap = assemble_snapshot_for_candidate(
                cand,
                custom_file.as_deref(),
                auto_file.as_deref(),
                &resolved_exe,
                effective_default_aumid,
            );
            if !snap.categories.is_empty() {
                return snap;
            }
            if fallback_empty.is_none() {
                fallback_empty = Some(snap);
            }
        }

        fallback_empty.unwrap_or_else(|| AppJumpListSnapshot {
            app_id: candidates.into_iter().next().unwrap_or_default(),
            categories: Vec::new(),
        })
    }
}

/// Resolves the Windows AppUserModelID and parses `.customDestinations-ms` and
/// `.automaticDestinations-ms` Jump List entries for an application.
pub fn query_app_jump_list(
    hwnd: Option<isize>,
    exe_path: &str,
    aumid: Option<&str>,
    process_name: &str,
) -> AppJumpListSnapshot {
    match hwnd {
        Some(h) => query_app_jump_list_multi(&[h], exe_path, aumid, process_name, ""),
        None => query_app_jump_list_multi(&[], exe_path, aumid, process_name, ""),
    }
}

fn is_allowed_jump_list_uri(raw: &str) -> bool {
    if is_safe_external_uri(raw) {
        return true;
    }
    let low = raw.trim().to_ascii_lowercase();
    // Edge / Chrome / Office / Terminal jump list items sometimes use browser or shell namespace targets.
    low.starts_with("microsoft-edge:") || low.starts_with("shell:::{")
}

/// Executes a single server-validated `JumpListItem` parsed from Windows Jump List storage.
pub fn execute_jump_list_item(item: &JumpListItem) -> Result<(), String> {
    if item.is_separator {
        return Err("Ayırıcı öğe çalıştırılamaz.".into());
    }
    let target = item.target_path.trim();
    let args = item.arguments.trim();
    let working_dir = item.working_dir.trim();

    if target.contains('\0') || args.contains('\0') || working_dir.contains('\0') {
        return Err("Geçersiz boş bayt içeren Jump List hedefi engellendi.".into());
    }
    if target.starts_with(r"\\")
        || target.starts_with("//")
        || working_dir.starts_with(r"\\")
        || working_dir.starts_with("//")
    {
        return Err("Güvenlik nedeniyle UNC ağ yolları engellendi.".into());
    }

    if target.is_empty() {
        if let Some(au) = item
            .aumid
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return activate_aumid(au, args);
        }
        return Err("Jump List öğesinin başlatılacak hedefi yok.".into());
    }

    if let Some(au) = target
        .strip_prefix("appsfolder:")
        .or_else(|| target.strip_prefix("APPSFOLDER:"))
    {
        return activate_aumid(au, args);
    }

    if is_windows_apps_sandbox_path(target) {
        if let Some(au) = item
            .aumid
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return activate_aumid(au, args);
        }
    }

    if looks_like_uri_scheme(target) && !is_allowed_jump_list_uri(target) {
        return Err(format!("Engellenmiş URI şeması: {target}"));
    }

    if working_dir.is_empty() || !Path::new(working_dir).is_dir() {
        return launch_target_with_args(target, args);
    }

    let resolved_target = repair_corrupted_windows_path(target)
        .or_else(|| resolve_executable_path(target))
        .unwrap_or_else(|| target.to_string());
    let w_target = HSTRING::from(&resolved_target);
    let w_args = HSTRING::from(args);
    let args_ptr = if args.is_empty() {
        PCWSTR::null()
    } else {
        PCWSTR(w_args.as_ptr())
    };
    let w_dir = HSTRING::from(working_dir);
    // SAFETY: `w_target`, `w_args`, and `w_dir` stay alive across the synchronous `ShellExecuteW` call.
    let h = unsafe {
        ShellExecuteW(
            None,
            PCWSTR::null(),
            &w_target,
            args_ptr,
            PCWSTR(w_dir.as_ptr()),
            SW_SHOWNORMAL,
        )
    };
    if h.0 as isize > 32 {
        Ok(())
    } else {
        launch_target_with_args(target, args)
    }
}

/// Launches a validated local executable or shortcut elevated via `ShellExecuteW` with `"runas"`.
/// Blocks dangerous URI schemes (`cmdrun:`, `ms-msdt:`, `javascript:`, etc.) and UNC paths.
pub fn launch_target_as_admin(raw_target: &str) -> Result<(), String> {
    let target = raw_target.trim();
    if target.is_empty() || target.contains('\0') {
        return Err("Boş yönetici başlatma hedefi.".into());
    }
    if target.starts_with(r"\\") || target.starts_with("//") {
        return Err("Güvenlik nedeniyle UNC ağ yolları engellendi.".into());
    }

    let (exe_raw, inline_args) = if let Some((exe, args)) = target.split_once('|') {
        (exe.trim().trim_matches('"'), args.trim())
    } else {
        (target.trim_matches('"'), "")
    };

    if exe_raw.is_empty() || exe_raw.starts_with(r"\\") || exe_raw.starts_with("//") {
        return Err("Geçersiz veya UNC ağ yolu engellendi.".into());
    }

    // Block all URI schemes (cmdrun:, ms-msdt:, search-ms:, shell:, javascript:, appsfolder:, etc.)
    if looks_like_uri_scheme(exe_raw) {
        return Err(format!(
            "Yönetici başlatmada URI şeması engellendi: {exe_raw}"
        ));
    }

    let resolved_exe = repair_corrupted_windows_path(exe_raw)
        .or_else(|| resolve_executable_path(exe_raw))
        .unwrap_or_else(|| exe_raw.to_string());

    if is_windows_apps_sandbox_path(&resolved_exe) {
        return Err("Microsoft Store / WindowsApps korumalı uygulamaları doğrudan yönetici olarak başlatılamaz.".into());
    }

    let w_verb = HSTRING::from("runas");
    let w_exe = HSTRING::from(&resolved_exe);
    let w_args = HSTRING::from(inline_args);
    let args_ptr = if inline_args.is_empty() {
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

    // SAFETY: `w_verb`, `w_exe`, `w_args`, and `w_dir` outlive the synchronous `ShellExecuteW` call.
    let h = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(w_verb.as_ptr()),
            &w_exe,
            args_ptr,
            dir_ptr,
            SW_SHOWNORMAL,
        )
    };
    let code = h.0 as isize;
    if code > 32 {
        Ok(())
    } else {
        Err(format!(
            "Yönetici olarak başlatılamadı (kod {code}): {resolved_exe}"
        ))
    }
}

#[cfg(test)]
// Test assertions may use unwrap/expect/panic per AGENTS.md §2.1.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::IStream;
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;

    #[test]
    fn windows_appid_crc64_hash_matches_known_vectors() {
        assert_eq!(
            compute_windows_appid_hash("Microsoft.Windows.Explorer"),
            0xf01b_4d95_cf55_d32a
        );
        assert_eq!(
            compute_windows_appid_hash(r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\notepad.exe"),
            0x9b9c_dc69_c1c2_4e2b
        );
        assert_eq!(compute_windows_appid_hash("MSEdge"), 0xccba_5a59_86c7_7e43);
        assert_eq!(compute_windows_appid_hash("Chrome"), 0x5d69_6d52_1de2_38c3);
        assert_eq!(
            compute_windows_appid_hash("Microsoft.VisualStudioCode"),
            0x1ced_32d7_4a95_c7bc
        );
        assert_eq!(
            compute_windows_appid_hash("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"),
            0x16f2_f004_2ddb_e0e8
        );
        // Case-insensitivity check: Windows uppercases before hashing
        assert_eq!(
            compute_windows_appid_hash("microsoft.windows.explorer"),
            compute_windows_appid_hash("MICROSOFT.WINDOWS.EXPLORER")
        );
    }

    #[test]
    fn known_folder_guid_substitution_handles_longest_prefix_and_boundaries() {
        let table = [
            (
                "{6D809377-6AF0-444B-8957-A3773F02200E}",
                r"C:\Program Files",
            ),
            (
                "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}",
                r"C:\Program Files (x86)",
            ),
            (
                "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}",
                r"C:\Windows\System32",
            ),
            ("{F38BF404-1D43-42F2-9305-67DE0B28FC23}", r"C:\Windows"),
        ];

        assert_eq!(
            substitute_known_folder_guid(
                r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
                &table
            ),
            Some(
                r"{6D809377-6AF0-444B-8957-A3773F02200E}\Microsoft\Edge\Application\msedge.exe"
                    .into()
            )
        );
        assert_eq!(
            substitute_known_folder_guid(
                r"c:/program files (x86)/Microsoft/Edge/Application/msedge.exe",
                &table
            ),
            Some(
                r"{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}\Microsoft\Edge\Application\msedge.exe"
                    .into()
            )
        );
        assert_eq!(
            substitute_known_folder_guid(r"C:\Windows\System32\notepad.exe", &table),
            Some(r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\notepad.exe".into())
        );
        // Must NOT match `C:\Program Files2` against `C:\Program Files`
        assert_eq!(
            substitute_known_folder_guid(r"C:\Program Files2\App\app.exe", &table),
            None
        );
    }

    #[test]
    fn resolve_indirect_string_resolves_system_resource_and_falls_back_gracefully() {
        let resolved = resolve_indirect_string(r"@%SystemRoot%\system32\shell32.dll,-21769");
        assert!(!resolved.is_empty());
        assert!(
            !resolved.starts_with('@'),
            "Expected localized Desktop folder name, got '{resolved}'"
        );
        assert_eq!(resolve_indirect_string("  Yeni pencere  "), "Yeni pencere");
        assert_eq!(
            resolve_indirect_string(r"@C:\NonExistent\FakeModule.dll,-9999"),
            r"@C:\NonExistent\FakeModule.dll,-9999"
        );
    }

    #[test]
    fn custom_destinations_binary_parser_decodes_tasks_custom_and_known_categories() {
        // SAFETY: Initializes COM STA via `ComGuard` to construct test `ShellLink` streams.
        unsafe {
            let _com = ComGuard::init_sta();

            // Helper to serialize a real COM ShellLink into bytes via IPersistStream::Save
            let make_link_bytes =
                |target: &str, args: &str, wd: &str, title: &str, is_sep: bool| -> Vec<u8> {
                    let link: IShellLinkW =
                        CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
                    if is_sep {
                        let st: IPropertyStore = link.cast().unwrap();
                        let pv = PROPVARIANT::from(true);
                        st.SetValue(&PKEY_APPUSERMODEL_IS_DEST_LIST_SEPARATOR, &pv)
                            .unwrap();
                        st.Commit().unwrap();
                    } else {
                        let _ = link.SetPath(&HSTRING::from(target));
                        let _ = link.SetArguments(&HSTRING::from(args));
                        let _ = link.SetWorkingDirectory(&HSTRING::from(wd));
                        let st: IPropertyStore = link.cast().unwrap();
                        let pv = PROPVARIANT::from(title);
                        st.SetValue(&PKEY_TITLE, &pv).unwrap();
                        st.Commit().unwrap();
                    }
                    let persist: IPersistStream = link.cast().unwrap();
                    let mem: IStream = SHCreateMemStream(None).unwrap();
                    persist.Save(&mem, false).unwrap();
                    let _ = mem.Seek(0, windows::Win32::System::Com::STREAM_SEEK_SET, None);
                    read_all_from_istream(&mem, 1024 * 1024).unwrap()
                };

            let task1 = make_link_bytes(
                r"C:\Windows\System32\notepad.exe",
                "--new-window",
                r"C:\Windows\System32",
                "Yeni Pencere",
                false,
            );
            let sep = make_link_bytes("", "", "", "", true);
            let custom1 = make_link_bytes(
                r"C:\Windows\System32\calc.exe",
                "",
                r"C:\Windows\System32",
                "Hesapla",
                false,
            );

            let mut buf = Vec::new();
            // File header: version=2, category_count=3, reserved=0
            buf.extend_from_slice(&2u32.to_le_bytes());
            buf.extend_from_slice(&3u32.to_le_bytes());
            buf.extend_from_slice(&0u32.to_le_bytes());

            // Category 1: Tasks (type=2), item_count=2
            buf.extend_from_slice(&2u32.to_le_bytes());
            buf.extend_from_slice(&2u32.to_le_bytes());
            buf.extend_from_slice(&CLSID_SHELL_LINK_BYTES);
            buf.extend_from_slice(&task1);
            buf.extend_from_slice(&CLSID_SHELL_LINK_BYTES);
            buf.extend_from_slice(&sep);
            buf.extend_from_slice(&CUSTOM_CATEGORY_FOOTER.to_le_bytes());

            // Category 2: Custom (type=0), title="Projeler\0", item_count=1
            let custom_title: Vec<u16> = "Projeler\0".encode_utf16().collect();
            buf.extend_from_slice(&0u32.to_le_bytes());
            buf.extend_from_slice(&(custom_title.len() as u16).to_le_bytes());
            for u in custom_title {
                buf.extend_from_slice(&u.to_le_bytes());
            }
            buf.extend_from_slice(&1u32.to_le_bytes());
            buf.extend_from_slice(&CLSID_SHELL_LINK_BYTES);
            buf.extend_from_slice(&custom1);
            buf.extend_from_slice(&CUSTOM_CATEGORY_FOOTER.to_le_bytes());

            // Category 3: Known Recent (type=1, known_id=2)
            buf.extend_from_slice(&1u32.to_le_bytes());
            buf.extend_from_slice(&2u32.to_le_bytes());
            buf.extend_from_slice(&CUSTOM_CATEGORY_FOOTER.to_le_bytes());

            let parsed = parse_custom_destinations_bytes(&buf, "", None);
            assert_eq!(parsed.len(), 3);

            match &parsed[0] {
                ParsedCustomCategory::Tasks(items) => {
                    assert_eq!(items.len(), 2);
                    assert_eq!(items[0].title, "Yeni Pencere");
                    assert_eq!(items[0].arguments, "--new-window");
                    assert_eq!(items[0].working_dir, r"C:\Windows\System32");
                    assert!(!items[0].is_separator);
                    assert!(items[1].is_separator);
                }
                other => panic!("Expected Tasks category, got {other:?}"),
            }

            match &parsed[1] {
                ParsedCustomCategory::Custom { title, items } => {
                    assert_eq!(title, "Projeler");
                    assert_eq!(items.len(), 1);
                    assert_eq!(items[0].title, "Hesapla");
                }
                other => panic!("Expected Custom category, got {other:?}"),
            }

            assert!(matches!(parsed[2], ParsedCustomCategory::Known(2)));
        }
    }

    #[test]
    fn security_guards_block_dangerous_schemes_and_unc_in_jump_list_and_runas() {
        for bad in [
            "",
            "cmdrun:calc.exe",
            "ms-msdt:id PCWDiagnostic",
            "search-ms:query=secret",
            "javascript:alert(1)",
            "shell:AppsFolder\\Something",
            r"\\attacker-smb\share\evil.exe",
            "//attacker-smb/share/evil.exe",
            "https://example.com",
        ] {
            assert!(
                launch_target_as_admin(bad).is_err(),
                "launch_target_as_admin must block '{bad}'"
            );
        }

        let bad_item = JumpListItem {
            id: "jl-0".into(),
            title: "Evil".into(),
            target_path: "cmdrun:powershell.exe".into(),
            ..Default::default()
        };
        assert!(execute_jump_list_item(&bad_item).is_err());

        let sep_item = JumpListItem {
            id: "jl-1".into(),
            is_separator: true,
            ..Default::default()
        };
        assert!(execute_jump_list_item(&sep_item).is_err());
    }

    #[test]
    fn live_jump_list_query_smoke_test_never_panics() {
        for (exe, proc_name) in [
            (r"C:\Windows\explorer.exe", "explorer"),
            (
                r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
                "msedge",
            ),
            (
                r"C:\Program Files\Google\Chrome\Application\chrome.exe",
                "chrome",
            ),
            ("wt.exe", "WindowsTerminal"),
        ] {
            let snap = query_app_jump_list(None, exe, None, proc_name);
            eprintln!(
                "LIVE_JUMPLIST ({proc_name}): app_id='{}' categories={}",
                snap.app_id,
                snap.categories.len()
            );
            for cat in &snap.categories {
                let with_icons = cat.items.iter().filter(|i| i.icon_b64.is_some()).count();
                let sample = cat
                    .items
                    .first()
                    .map(|i| format!("'{}' -> '{}'", i.title, i.target_path))
                    .unwrap_or_default();
                eprintln!(
                    "  cat='{}' kind='{}' items={} icons={with_icons} sample={sample}",
                    cat.title,
                    cat.kind,
                    cat.items.len()
                );
            }
        }

        let missing = query_app_jump_list(
            None,
            r"C:\NonExistent\DefinitelyMissingApp_12345.exe",
            None,
            "DefinitelyMissingApp_12345",
        );
        assert!(missing.categories.is_empty());
    }

    #[test]
    fn squirrel_shortcut_matcher_and_well_known_fallbacks_cover_common_apps() {
        // Squirrel Update.exe --processStart Discord.exe matches Discord
        assert_eq!(
            classify_shortcut_match(
                "discord",
                r"c:\users\u\appdata\local\discord\update.exe",
                "--processstart discord.exe",
                r"c:\users\u\appdata\local\discord\app-1.0\discord.exe",
                "discord.exe",
                "discord",
                "discord",
            ),
            ShortcutMatch::NameOrSquirrel
        );
        assert_eq!(
            classify_shortcut_match(
                "discord",
                r"c:\users\u\appdata\local\discord\app-1.0\discord.exe",
                "",
                r"c:\users\u\appdata\local\discord\app-1.0\discord.exe",
                "discord.exe",
                "discord",
                "discord",
            ),
            ShortcutMatch::Exact
        );
        assert_eq!(
            classify_shortcut_match(
                "slack",
                r"c:\users\u\appdata\local\slack\slack.exe",
                "",
                r"c:\users\u\appdata\local\discord\app-1.0\discord.exe",
                "discord.exe",
                "discord",
                "discord",
            ),
            ShortcutMatch::None
        );

        assert_eq!(well_known_fallback_app_ids("chrome", "chrome"), &["Chrome"]);
        assert_eq!(well_known_fallback_app_ids("msedge", "msedge"), &["MSEdge"]);
        assert_eq!(
            well_known_fallback_app_ids("code", "code"),
            &["Microsoft.VisualStudioCode"]
        );
        assert_eq!(
            well_known_fallback_app_ids("discord", "discord"),
            &["com.squirrel.Discord.Discord"]
        );
        assert_eq!(
            well_known_fallback_app_ids("spotify", "spotify"),
            &["SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"]
        );
        assert_eq!(
            well_known_fallback_app_ids("notepad", "notepad"),
            &["Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"]
        );
        assert_eq!(
            well_known_fallback_app_ids("mspaint", "mspaint"),
            &["Microsoft.Paint_8wekyb3d8bbwe!App"]
        );
        assert!(well_known_fallback_app_ids("unknownapp", "unknownapp").is_empty());
    }
}
