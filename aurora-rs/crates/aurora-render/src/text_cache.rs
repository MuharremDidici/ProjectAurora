use std::collections::HashMap;

use anyhow::Result;
use aurora_design::{FontFamilyRole, TypeRole};
use windows::core::{Interface, HSTRING};
use windows::Win32::Foundation::BOOL;
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout, IDWriteTextLayout1, IDWriteTypography,
    DWRITE_FONT_FEATURE, DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_HIT_TEST_METRICS,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP,
};

use crate::device::query_system_locale_name;
use crate::paint_cache::BoundedLru;
use crate::TextAlign;

/// Hard LRU capacity for shaped `IDWriteTextLayout` entries (`ARCHITECTURE.md` §5.2).
pub const MAX_TEXT_LAYOUT_CACHE_ENTRIES: usize = 512;
const MAX_FORMAT_CACHE_ENTRIES: usize = 128;

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct FormatKey {
    role: TypeRole,
    dpi_scale_q: u16,
    user_scale_q: u16,
    align: TextAlign,
    v_center: bool,
    wrap: bool,
    locale_id: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct TextLayoutKey {
    text_hash: u64,
    text_len: usize,
    role: TypeRole,
    max_w_q: u32,
    max_h_q: u32,
    dpi_scale_q: u16,
    user_scale_q: u16,
    align: TextAlign,
    v_center: bool,
    wrap: bool,
    locale_id: u64,
}

/// Shaped DirectWrite text layout paired with cached measurement metrics.
#[derive(Clone)]
pub struct CachedTextLayout {
    text: String,
    pub layout: IDWriteTextLayout,
    pub metrics: DWRITE_TEXT_METRICS,
    pub tabular_numerals: bool,
}

/// Result of `hit_test_point` for native pointer-to-caret placement and IME composition.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextHitPoint {
    pub is_trailing: bool,
    pub is_inside: bool,
    pub text_position: u32,
    pub length: u32,
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

/// Caret rectangle computed by `hit_test_text_position` for native IME/caret positioning.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextCaretMetrics {
    pub x: f32,
    pub y: f32,
    pub height: f32,
    pub text_position: u32,
}

/// Bounded DirectWrite `IDWriteTextLayout` LRU cache (cap 512) keyed by
/// `(text_hash, TypeRole, max_w, max_h, dpi_scale, align, locale_id)`.
///
/// Automatically attaches OpenType tabular figures (`tnum`) to numeric roles (`ControlNumeric`,
/// `ChipNumeric`, `WidgetHero`, `WidgetMetric`, `MicroBadge`), queries dynamic system locale via
/// `GetUserDefaultLocaleName`, and exposes `hit_test_point` / `hit_test_text_position` for IME.
pub struct TextLayoutCache {
    locale: String,
    locale_id: u64,
    user_font_scale: f32,
    formats: HashMap<FormatKey, IDWriteTextFormat>,
    layouts: BoundedLru<TextLayoutKey, CachedTextLayout>,
    tnum_typography: Option<IDWriteTypography>,
    hits: u64,
    misses: u64,
}

impl Default for TextLayoutCache {
    fn default() -> Self {
        Self::new()
    }
}

impl TextLayoutCache {
    pub fn new() -> Self {
        let locale = query_system_locale_name();
        let locale_id = fnv1a_64(locale.as_bytes());
        Self {
            locale,
            locale_id,
            user_font_scale: 1.0,
            formats: HashMap::with_capacity(32),
            layouts: BoundedLru::new(MAX_TEXT_LAYOUT_CACHE_ENTRIES),
            tnum_typography: None,
            hits: 0,
            misses: 0,
        }
    }

    pub fn locale(&self) -> &str {
        &self.locale
    }

    pub fn locale_id(&self) -> u64 {
        self.locale_id
    }

    pub fn set_locale(&mut self, locale: impl Into<String>) {
        let next = locale.into();
        if !next.trim().is_empty() && next != self.locale {
            self.locale_id = fnv1a_64(next.as_bytes());
            self.locale = next;
            self.formats.clear();
            self.layouts.clear();
        }
    }

    pub fn set_user_font_scale(&mut self, scale: f32) {
        let clamped = if scale.is_finite() {
            scale.clamp(0.85, 1.50)
        } else {
            1.0
        };
        if (clamped - self.user_font_scale).abs() > 0.005 {
            self.user_font_scale = clamped;
            self.formats.clear();
            self.layouts.clear();
        }
    }

    pub fn len(&self) -> usize {
        self.layouts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.layouts.len() == 0
    }

    pub fn capacity(&self) -> usize {
        self.layouts.capacity()
    }

    pub fn cache_hits(&self) -> u64 {
        self.hits
    }

    pub fn cache_misses(&self) -> u64 {
        self.misses
    }

    /// Releases all DirectWrite COM objects (mandatory on device loss or font reload).
    pub fn clear(&mut self) {
        self.formats.clear();
        self.layouts.clear();
        self.tnum_typography = None;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn get_or_shape(
        &mut self,
        factory: &IDWriteFactory,
        text: &str,
        role: TypeRole,
        max_w: f32,
        max_h: f32,
        dpi_scale: f32,
        align: TextAlign,
        v_center: bool,
        wrap: bool,
    ) -> Result<CachedTextLayout> {
        let safe_w = if max_w.is_finite() {
            max_w.clamp(1.0, 16_384.0)
        } else {
            2048.0
        };
        let safe_h = if max_h.is_finite() {
            max_h.clamp(1.0, 16_384.0)
        } else {
            2048.0
        };
        let safe_dpi = if dpi_scale.is_finite() {
            dpi_scale.clamp(0.5, 4.0)
        } else {
            1.0
        };

        let key = TextLayoutKey {
            text_hash: fnv1a_64(text.as_bytes()),
            text_len: text.len(),
            role,
            max_w_q: (safe_w * 2.0).round() as u32,
            max_h_q: (safe_h * 2.0).round() as u32,
            dpi_scale_q: (safe_dpi * 100.0).round() as u16,
            user_scale_q: (self.user_font_scale * 100.0).round() as u16,
            align,
            v_center,
            wrap,
            locale_id: self.locale_id,
        };

        if let Some(cached) = self.layouts.get(&key) {
            if cached.text == text {
                self.hits = self.hits.saturating_add(1);
                return Ok(cached.clone());
            }
        }
        self.misses = self.misses.saturating_add(1);

        let fmt = self.get_or_create_format(factory, role, safe_dpi, align, v_center, wrap)?;
        let wide: Vec<u16> = text.encode_utf16().collect();
        let utf16_len = wide.len().min(u32::MAX as usize) as u32;
        let tabular = role.uses_tabular_numerals();
        let spec = role.spec();
        let tnum_typo = if tabular {
            Some(self.get_or_create_tnum_typography(factory)?)
        } else {
            None
        };

        // SAFETY: `factory`, `wide`, and `fmt` are valid for the synchronous `CreateTextLayout`,
        // optional `SetTypography` / `SetCharacterSpacing`, and `GetMetrics` COM calls.
        let (layout, metrics) = unsafe {
            let layout = factory.CreateTextLayout(&wide, &fmt, safe_w, safe_h)?;
            if let Some(ref typo) = tnum_typo {
                if utf16_len > 0 {
                    let range = DWRITE_TEXT_RANGE {
                        startPosition: 0,
                        length: utf16_len,
                    };
                    let _ = layout.SetTypography(typo, range);
                }
            }
            if spec.tracking_em > 0.0 && utf16_len > 0 {
                if let Ok(layout1) = layout.cast::<IDWriteTextLayout1>() {
                    let scaled = role.scaled(safe_dpi, self.user_font_scale);
                    let range = DWRITE_TEXT_RANGE {
                        startPosition: 0,
                        length: utf16_len,
                    };
                    let _ = layout1.SetCharacterSpacing(0.0, scaled.tracking_dip, 0.0, range);
                }
            }
            let mut metrics = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut metrics)?;
            (layout, metrics)
        };

        let entry = CachedTextLayout {
            text: text.to_string(),
            layout,
            metrics,
            tabular_numerals: tabular,
        };
        let _ = self.layouts.insert(key, entry.clone());
        Ok(entry)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn measure(
        &mut self,
        factory: &IDWriteFactory,
        text: &str,
        role: TypeRole,
        max_w: f32,
        max_h: f32,
        dpi_scale: f32,
        align: TextAlign,
        wrap: bool,
    ) -> Result<(f32, f32)> {
        let shaped = self.get_or_shape(
            factory, text, role, max_w, max_h, dpi_scale, align, false, wrap,
        )?;
        Ok((
            shaped.metrics.widthIncludingTrailingWhitespace.ceil(),
            shaped.metrics.height.ceil(),
        ))
    }

    pub fn hit_test_point(
        layout: &IDWriteTextLayout,
        x_dip: f32,
        y_dip: f32,
    ) -> Result<TextHitPoint> {
        let mut is_trailing = BOOL(0);
        let mut is_inside = BOOL(0);
        let mut m = DWRITE_HIT_TEST_METRICS::default();
        // SAFETY: `layout` is a live DirectWrite COM interface; output pointers are stack-allocated.
        unsafe {
            layout.HitTestPoint(x_dip, y_dip, &mut is_trailing, &mut is_inside, &mut m)?;
        }
        Ok(TextHitPoint {
            is_trailing: is_trailing.as_bool(),
            is_inside: is_inside.as_bool(),
            text_position: m.textPosition,
            length: m.length,
            left: m.left,
            top: m.top,
            width: m.width,
            height: m.height,
        })
    }

    pub fn hit_test_text_position(
        layout: &IDWriteTextLayout,
        text_position: u32,
        is_trailing: bool,
    ) -> Result<TextCaretMetrics> {
        let mut x = 0.0f32;
        let mut y = 0.0f32;
        let mut m = DWRITE_HIT_TEST_METRICS::default();
        // SAFETY: `layout` is a live DirectWrite COM interface; output pointers are stack-allocated.
        unsafe {
            layout.HitTestTextPosition(text_position, is_trailing, &mut x, &mut y, &mut m)?;
        }
        Ok(TextCaretMetrics {
            x,
            y,
            height: m.height,
            text_position: m.textPosition,
        })
    }

    fn get_or_create_tnum_typography(
        &mut self,
        factory: &IDWriteFactory,
    ) -> Result<IDWriteTypography> {
        if let Some(ref typo) = self.tnum_typography {
            return Ok(typo.clone());
        }
        // SAFETY: `factory` is a valid `IDWriteFactory`; `AddFontFeature` enables OpenType `tnum`.
        let typo = unsafe {
            let t = factory.CreateTypography()?;
            t.AddFontFeature(DWRITE_FONT_FEATURE {
                nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
                parameter: 1,
            })?;
            t
        };
        self.tnum_typography = Some(typo.clone());
        Ok(typo)
    }

    fn get_or_create_format(
        &mut self,
        factory: &IDWriteFactory,
        role: TypeRole,
        dpi_scale: f32,
        align: TextAlign,
        v_center: bool,
        wrap: bool,
    ) -> Result<IDWriteTextFormat> {
        let key = FormatKey {
            role,
            dpi_scale_q: (dpi_scale * 100.0).round() as u16,
            user_scale_q: (self.user_font_scale * 100.0).round() as u16,
            align,
            v_center,
            wrap,
            locale_id: self.locale_id,
        };
        if let Some(fmt) = self.formats.get(&key) {
            return Ok(fmt.clone());
        }

        let metrics = role.scaled(dpi_scale, self.user_font_scale);
        let family_name = HSTRING::from(match metrics.family {
            FontFamilyRole::Display => "Segoe UI Variable Display",
            FontFamilyRole::Text => "Segoe UI Variable Text",
            FontFamilyRole::Mono => "Cascadia Mono",
        });
        let locale = HSTRING::from(self.locale.as_str());

        // SAFETY: `factory`, `family_name`, and `locale` are valid for `CreateTextFormat` and
        // alignment/wrapping/trimming configuration calls.
        let fmt = unsafe {
            let fmt = factory.CreateTextFormat(
                &family_name,
                None,
                DWRITE_FONT_WEIGHT(i32::from(metrics.weight)),
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                metrics.size_dip.clamp(6.0, 96.0),
                &locale,
            )?;
            let ta = match align {
                TextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                TextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            };
            let _ = fmt.SetTextAlignment(ta);
            let _ = fmt.SetParagraphAlignment(if v_center {
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER
            } else {
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR
            });
            let _ = fmt.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            });
            if !wrap {
                if let Ok(ellipsis) = factory.CreateEllipsisTrimmingSign(&fmt) {
                    let trim = DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        delimiter: 0,
                        delimiterCount: 0,
                    };
                    let _ = fmt.SetTrimming(&trim, &ellipsis);
                }
            }
            fmt
        };

        if self.formats.len() >= MAX_FORMAT_CACHE_ENTRIES {
            self.formats.clear();
        }
        self.formats.insert(key, fmt.clone());
        Ok(fmt)
    }
}
