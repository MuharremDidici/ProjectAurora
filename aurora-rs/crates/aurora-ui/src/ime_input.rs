//! Pure Native IMM32 Turkish/Unicode IME text editor with DirectWrite caret & selection
//! geometry (`TextLayoutCache::hit_test_point` / `hit_test_text_position`).

use aurora_design::{InteractionState, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, LayoutFrameBuilder, LayoutNode, NodeId, Painter,
    RectF, TextAlign, TextLayoutCache,
};

use crate::imm32::{
    char_idx_to_utf16_offset, char_to_byte_idx, next_word_boundary, prev_word_boundary,
    utf16_offset_to_char_idx,
};
pub use crate::imm32::{position_ime_window, query_ime_composition};

/// Native single-line text input with UTF-8 Turkish diacritic fidelity (`Ç, Ğ, İ, I, Ö, Ş, Ü`),
/// IMM32 pre-edit composition display, selection anchor, and DirectWrite caret hit-testing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImeTextInput {
    pub text: String,
    pub placeholder: String,
    pub composition: String,
    /// Caret index measured in UTF-8 character count (`0..=text.chars().count()`).
    pub caret: usize,
    /// Selection anchor in character units; equal to `caret` when nothing is selected.
    pub selection_anchor: usize,
    pub max_chars: usize,
}

impl Default for ImeTextInput {
    fn default() -> Self {
        Self::new("")
    }
}

impl ImeTextInput {
    pub fn new(placeholder: impl Into<String>) -> Self {
        Self {
            text: String::new(),
            placeholder: placeholder.into(),
            composition: String::new(),
            caret: 0,
            selection_anchor: 0,
            max_chars: 256,
        }
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        let s = text.into();
        let len = s.chars().count();
        self.text = s;
        self.caret = len;
        self.selection_anchor = len;
        self
    }

    pub fn display_text(&self) -> String {
        if self.composition.is_empty() {
            return self.text.clone();
        }
        let byte_idx = char_to_byte_idx(&self.text, self.caret);
        let mut out = String::with_capacity(self.text.len() + self.composition.len());
        out.push_str(&self.text[..byte_idx]);
        out.push_str(&self.composition);
        out.push_str(&self.text[byte_idx..]);
        out
    }

    pub fn selection_range(&self) -> (usize, usize) {
        if self.selection_anchor <= self.caret {
            (self.selection_anchor, self.caret)
        } else {
            (self.caret, self.selection_anchor)
        }
    }

    pub fn has_selection(&self) -> bool {
        self.selection_anchor != self.caret
    }

    pub fn selected_text(&self) -> String {
        let (a, b) = self.selection_range();
        if a == b {
            return String::new();
        }
        let ba = char_to_byte_idx(&self.text, a);
        let bb = char_to_byte_idx(&self.text, b);
        self.text[ba..bb].to_string()
    }

    pub fn set_text(&mut self, value: impl Into<String>) {
        let truncated: String = value.into().chars().take(self.max_chars).collect();
        let len = truncated.chars().count();
        self.text = truncated;
        self.composition.clear();
        self.caret = len;
        self.selection_anchor = len;
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.composition.clear();
        self.caret = 0;
        self.selection_anchor = 0;
    }

    pub fn select_all(&mut self) {
        self.selection_anchor = 0;
        self.caret = self.text.chars().count();
    }

    pub fn delete_selection(&mut self) -> bool {
        let (a, b) = self.selection_range();
        if a == b {
            return false;
        }
        let ba = char_to_byte_idx(&self.text, a);
        let bb = char_to_byte_idx(&self.text, b);
        self.text.replace_range(ba..bb, "");
        self.caret = a;
        self.selection_anchor = a;
        true
    }

    pub fn insert_str(&mut self, s: &str) -> bool {
        let filtered: String = s.chars().filter(|c| !c.is_control()).collect();
        if filtered.is_empty() {
            return false;
        }
        self.delete_selection();
        let cur_chars = self.text.chars().count();
        let room = self.max_chars.saturating_sub(cur_chars);
        if room == 0 {
            return false;
        }
        let to_insert: String = filtered.chars().take(room).collect();
        let added = to_insert.chars().count();
        let byte_idx = char_to_byte_idx(&self.text, self.caret);
        self.text.insert_str(byte_idx, &to_insert);
        self.caret += added;
        self.selection_anchor = self.caret;
        true
    }

    pub fn on_char(&mut self, ch: char) -> bool {
        if ch.is_control() {
            return false;
        }
        let mut buf = [0u8; 4];
        self.insert_str(ch.encode_utf8(&mut buf))
    }

    pub fn on_ime_composition(&mut self, comp: Option<String>, committed: Option<String>) -> bool {
        let mut changed = false;
        if let Some(c) = comp {
            if self.composition != c {
                self.composition = c;
                changed = true;
            }
        }
        if let Some(res) = committed {
            self.composition.clear();
            if self.insert_str(&res) {
                changed = true;
            }
        }
        changed
    }

    pub fn on_ime_end(&mut self) {
        self.composition.clear();
    }

    /// Handles editing virtual keys (`Backspace`, `Delete`, `Left`, `Right`, `Home`, `End`, `Ctrl+A`).
    pub fn on_key_down(&mut self, vk: u16, ctrl: bool, shift: bool) -> bool {
        const VK_BACK: u16 = 0x08;
        const VK_END: u16 = 0x23;
        const VK_HOME: u16 = 0x24;
        const VK_LEFT: u16 = 0x25;
        const VK_RIGHT: u16 = 0x27;
        const VK_DELETE: u16 = 0x2E;
        const VK_A: u16 = 0x41;

        let len = self.text.chars().count();
        match vk {
            VK_A if ctrl => {
                self.select_all();
                true
            }
            VK_BACK => {
                if self.delete_selection() {
                    return true;
                }
                if self.caret == 0 {
                    return false;
                }
                let prev = self.caret - 1;
                let ba = char_to_byte_idx(&self.text, prev);
                let bb = char_to_byte_idx(&self.text, self.caret);
                self.text.replace_range(ba..bb, "");
                self.caret = prev;
                self.selection_anchor = prev;
                true
            }
            VK_DELETE => {
                if self.delete_selection() {
                    return true;
                }
                if self.caret >= len {
                    return false;
                }
                let ba = char_to_byte_idx(&self.text, self.caret);
                let bb = char_to_byte_idx(&self.text, self.caret + 1);
                self.text.replace_range(ba..bb, "");
                true
            }
            VK_LEFT => {
                let next = if ctrl {
                    prev_word_boundary(&self.text, self.caret)
                } else {
                    self.caret.saturating_sub(1)
                };
                self.move_caret(next, shift);
                true
            }
            VK_RIGHT => {
                let next = if ctrl {
                    next_word_boundary(&self.text, self.caret)
                } else {
                    (self.caret + 1).min(len)
                };
                self.move_caret(next, shift);
                true
            }
            VK_HOME => {
                self.move_caret(0, shift);
                true
            }
            VK_END => {
                self.move_caret(len, shift);
                true
            }
            _ => false,
        }
    }

    fn move_caret(&mut self, next: usize, extend_selection: bool) {
        self.caret = next.min(self.text.chars().count());
        if !extend_selection {
            self.selection_anchor = self.caret;
        }
    }

    /// Maps a local pointer click `(x_dip, y_dip)` to the nearest caret via DirectWrite.
    #[allow(clippy::too_many_arguments)]
    pub fn hit_test_click(
        &mut self,
        painter: &Painter<'_>,
        text_rect: RectF,
        role: TypeRole,
        dpi_scale: f32,
        text_cache: &mut TextLayoutCache,
        x_dip: f32,
        y_dip: f32,
        extend_selection: bool,
    ) {
        let shown = self.display_text();
        if shown.is_empty() {
            self.move_caret(0, extend_selection);
            return;
        }
        if let Ok(shaped) = text_cache.get_or_shape(
            &painter.gpu.dwrite_factory,
            &shown,
            role,
            text_rect.w.max(8.0),
            text_rect.h.max(12.0),
            dpi_scale,
            TextAlign::Left,
            true,
            false,
        ) {
            if let Ok(hit) = TextLayoutCache::hit_test_point(
                &shaped.layout,
                (x_dip - text_rect.x).max(0.0),
                (y_dip - text_rect.y).max(0.0),
            ) {
                let utf16_pos = hit.text_position + u32::from(hit.is_trailing);
                let char_pos = utf16_offset_to_char_idx(&self.text, utf16_pos as usize);
                self.move_caret(char_pos, extend_selection);
            }
        }
    }

    /// Paints the native text field, selection highlight, IMM32 composition underline, and caret,
    /// and pushes an accessible `A11yRole::TextEdit` node into `frame_builder`.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &self,
        painter: &Painter<'_>,
        rect: RectF,
        radius: f32,
        node_id: NodeId,
        a11y_label: &str,
        role: TypeRole,
        state: InteractionState,
        theme: &ThemeSnapshot,
        dpi_scale: f32,
        text_cache: &mut TextLayoutCache,
        frame_builder: &mut LayoutFrameBuilder,
    ) -> (f32, f32) {
        let focused = matches!(state, InteractionState::FocusVisible);
        let fill = if focused {
            theme.surface_elevated
        } else {
            theme.control_rest
        };
        let border = if focused {
            theme.border_strong
        } else {
            theme.border_subtle
        };
        painter.fill_rounded_rect(rect, radius, fill);
        painter.stroke_rounded_rect(rect, radius, border, 1.0, false);
        if focused {
            painter.draw_focus_ring(rect, radius, theme);
        }

        let text_r = RectF::new(rect.x + 12.0, rect.y, (rect.w - 24.0).max(8.0), rect.h);
        let shown = self.display_text();
        let mut caret_pos = (text_r.x, text_r.center_y());

        if shown.is_empty() {
            painter.draw_text_role(
                &self.placeholder,
                text_r,
                role,
                theme.text_muted,
                TextAlign::Left,
                true,
                false,
                dpi_scale,
                text_cache,
            );
        } else {
            if let Ok(shaped) = text_cache.get_or_shape(
                &painter.gpu.dwrite_factory,
                &shown,
                role,
                text_r.w,
                text_r.h,
                dpi_scale,
                TextAlign::Left,
                true,
                false,
            ) {
                let caret_u16 = char_idx_to_utf16_offset(&self.text, self.caret)
                    + self.composition.encode_utf16().count();
                if self.has_selection() && focused {
                    let (sa, sb) = self.selection_range();
                    let u16_a = char_idx_to_utf16_offset(&self.text, sa) as u32;
                    let u16_b = char_idx_to_utf16_offset(&self.text, sb) as u32;
                    if let (Ok(ma), Ok(mb)) = (
                        TextLayoutCache::hit_test_text_position(&shaped.layout, u16_a, false),
                        TextLayoutCache::hit_test_text_position(&shaped.layout, u16_b, false),
                    ) {
                        let sel_r = RectF::new(
                            text_r.x + ma.x.min(mb.x),
                            text_r.y + ma.y,
                            (mb.x - ma.x).abs().max(2.0),
                            ma.height.max(16.0),
                        );
                        painter.fill_rounded_rect(sel_r, 3.0, theme.selection_fill);
                    }
                }
                if let Ok(cm) =
                    TextLayoutCache::hit_test_text_position(&shaped.layout, caret_u16 as u32, false)
                {
                    caret_pos = (text_r.x + cm.x, text_r.y + cm.y);
                    if !self.composition.is_empty() {
                        let comp_start_u16 =
                            char_idx_to_utf16_offset(&self.text, self.caret) as u32;
                        if let Ok(cs) = TextLayoutCache::hit_test_text_position(
                            &shaped.layout,
                            comp_start_u16,
                            false,
                        ) {
                            let uy = (text_r.y + cs.y + cs.height).min(rect.bottom() - 4.0);
                            painter.draw_line(
                                text_r.x + cs.x,
                                uy,
                                text_r.x + cm.x,
                                uy,
                                theme.accent_primary,
                                1.5,
                                true,
                            );
                        }
                    }
                }
            }
            painter.draw_text_role(
                &shown,
                text_r,
                role,
                theme.text_primary,
                TextAlign::Left,
                true,
                false,
                dpi_scale,
                text_cache,
            );
        }

        if focused {
            let cx = caret_pos.0.clamp(text_r.x, text_r.right());
            let ch = (rect.h * 0.52).clamp(14.0, 22.0);
            let cy = rect.center_y() - ch * 0.5;
            painter.fill_rounded_rect(RectF::new(cx, cy, 1.8, ch), 0.9, theme.accent_primary);
        }

        frame_builder.push_node(LayoutNode {
            id: node_id,
            bounds: rect,
            clip: None,
            z_index: 5,
            interactive: state.accepts_input(),
            focusable: state.accepts_input(),
            focus_order: Some(1),
            action: HitAction::TextInput(node_id.0),
            a11y: A11yNode::new(A11yRole::TextEdit, a11y_label, 0)
                .with_value(self.text.clone())
                .with_state(A11yState {
                    focused,
                    disabled: !state.accepts_input(),
                    ..Default::default()
                }),
            tooltip: None,
        });
        caret_pos
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turkish_ime_composition_selection_and_word_navigation_preserve_utf8() {
        let mut inp = ImeTextInput::new("Ara...");
        assert!(inp.insert_str("İstanbul Güç"));
        assert_eq!(inp.text, "İstanbul Güç");
        assert!(inp.on_ime_composition(Some("ğ".into()), None));
        assert_eq!(inp.display_text(), "İstanbul Güçğ");
        assert!(inp.on_ime_composition(None, Some(" Şölen".into())));
        assert_eq!(inp.text, "İstanbul Güç Şölen");
        assert!(inp.on_key_down(0x25, true, false));
        assert_eq!(inp.caret, 13);
        assert!(inp.on_key_down(0x27, false, true));
        assert_eq!(inp.selected_text(), "Ş");
        assert!(inp.on_key_down(0x08, false, false));
        assert_eq!(inp.text, "İstanbul Güç ölen");
    }
}
