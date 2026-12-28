//! Safe RAII Win32 IMM32 FFI wrapper and UTF-8 / UTF-16 caret indexing helpers for
//! [`crate::ImeTextInput`].

use windows::Win32::Foundation::{HWND, POINT};

const GCS_COMPSTR: u32 = 0x0008;
const GCS_RESULTSTR: u32 = 0x0800;
const CFS_POINT: u32 = 0x0002;

#[repr(C)]
struct CompositionFormRaw {
    dw_style: u32,
    pt_current_pos: POINT,
    rc_area: [i32; 4],
}

#[link(name = "imm32")]
extern "system" {
    fn ImmGetContext(hwnd: HWND) -> isize;
    fn ImmReleaseContext(hwnd: HWND, himc: isize) -> i32;
    fn ImmGetCompositionStringW(
        himc: isize,
        dw_index: u32,
        lp_buf: *mut u16,
        dw_buf_len: u32,
    ) -> i32;
    fn ImmSetCompositionWindow(himc: isize, lp_comp_form: *const CompositionFormRaw) -> i32;
}

/// RAII guard for Win32 `HIMC` input context handles preventing context leaks on early return.
struct ImcGuard {
    hwnd: HWND,
    himc: isize,
}

impl ImcGuard {
    fn acquire(hwnd: HWND) -> Option<Self> {
        if hwnd.0.is_null() {
            return None;
        }
        // SAFETY: `hwnd` is a non-null Win32 window handle; `ImmGetContext` returns 0 on failure
        // or an `HIMC` paired deterministically with `ImmReleaseContext` in `Drop`.
        let himc = unsafe { ImmGetContext(hwnd) };
        if himc == 0 {
            None
        } else {
            Some(Self { hwnd, himc })
        }
    }

    fn read_wide_string(&self, index: u32) -> Option<String> {
        // SAFETY: Querying byte length with null buffer and zero length is documented by IMM32.
        let bytes = unsafe { ImmGetCompositionStringW(self.himc, index, std::ptr::null_mut(), 0) };
        if bytes <= 0 {
            return None;
        }
        let u16_len = (bytes as usize) / 2;
        if u16_len == 0 || u16_len > 4096 {
            return None;
        }
        let mut buf = vec![0u16; u16_len];
        // SAFETY: `buf` holds `u16_len * 2` writable bytes matching `dw_buf_len`.
        let written =
            unsafe { ImmGetCompositionStringW(self.himc, index, buf.as_mut_ptr(), bytes as u32) };
        if written <= 0 {
            return None;
        }
        let actual = ((written as usize) / 2).min(buf.len());
        Some(String::from_utf16_lossy(&buf[..actual]))
    }

    fn set_composition_pos(&self, x_px: i32, y_px: i32) {
        let form = CompositionFormRaw {
            dw_style: CFS_POINT,
            pt_current_pos: POINT { x: x_px, y: y_px },
            rc_area: [0; 4],
        };
        // SAFETY: `self.himc` is a live `HIMC` and `form` matches the Win32 `COMPOSITIONFORM` ABI.
        unsafe {
            let _ = ImmSetCompositionWindow(self.himc, &form);
        }
    }
}

impl Drop for ImcGuard {
    fn drop(&mut self) {
        if self.himc != 0 && !self.hwnd.0.is_null() {
            // SAFETY: Balances `ImmGetContext(self.hwnd)` exactly once.
            unsafe {
                let _ = ImmReleaseContext(self.hwnd, self.himc);
            }
        }
    }
}

/// Queries live IMM32 composition and committed result strings during `WM_IME_COMPOSITION`.
pub fn query_ime_composition(hwnd: HWND, lparam_flags: u32) -> (Option<String>, Option<String>) {
    let Some(imc) = ImcGuard::acquire(hwnd) else {
        return (None, None);
    };
    let comp = if (lparam_flags & GCS_COMPSTR) != 0 {
        imc.read_wide_string(GCS_COMPSTR)
    } else {
        None
    };
    let result = if (lparam_flags & GCS_RESULTSTR) != 0 {
        imc.read_wide_string(GCS_RESULTSTR)
    } else {
        None
    };
    (comp, result)
}

/// Updates the OS IME candidate popup position to track the caret in physical pixels.
pub fn position_ime_window(hwnd: HWND, caret_x_px: i32, caret_y_px: i32) {
    if let Some(imc) = ImcGuard::acquire(hwnd) {
        imc.set_composition_pos(caret_x_px, caret_y_px);
    }
}

pub(crate) fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

pub(crate) fn char_idx_to_utf16_offset(s: &str, char_idx: usize) -> usize {
    s.chars().take(char_idx).map(char::len_utf16).sum()
}

pub(crate) fn utf16_offset_to_char_idx(s: &str, target_u16: usize) -> usize {
    let mut u16_acc = 0usize;
    for (ci, ch) in s.chars().enumerate() {
        if u16_acc >= target_u16 {
            return ci;
        }
        u16_acc += ch.len_utf16();
    }
    s.chars().count()
}

pub(crate) fn prev_word_boundary(s: &str, caret: usize) -> usize {
    let chars: Vec<char> = s.chars().collect();
    let mut i = caret.min(chars.len());
    while i > 0 && chars[i - 1].is_whitespace() {
        i -= 1;
    }
    while i > 0 && !chars[i - 1].is_whitespace() {
        i -= 1;
    }
    i
}

pub(crate) fn next_word_boundary(s: &str, caret: usize) -> usize {
    let chars: Vec<char> = s.chars().collect();
    let mut i = caret.min(chars.len());
    while i < chars.len() && !chars[i].is_whitespace() {
        i += 1;
    }
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    i
}
