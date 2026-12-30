//! Categorized Pure Native Dock Widget Picker (`FlyoutKind::DockWidgetPicker` — Item #2).
//!
//! Lists all 66 canonical Aurora Dock widgets across 6 Turkish categories (`Popüler`, `Sistem`,
//! `Ağ`, `AI & Dev`, `Medya`, `Üretkenlik`) with recessed pill category strip, frosted icon
//! medallions, modern white-thumb pill switches, and calm pagination / `+ Klasör Ekle` controls.

use aurora_design::{InteractionState, SurfaceRadii, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutFrameBuilder, LayoutNode, NodeId,
    Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::actions::UiAction;
use crate::focus::FocusManager;
use crate::snapshot::ShellViewModel;
use crate::surface_material::{
    draw_active_segment_pill, draw_icon_medallion, draw_menu_row_bg, draw_popover_divider,
    draw_recessed_trough, paint_popover_shell, popover_card_fill, popover_hairline,
    popover_hover_fill, popover_trough_fill,
};

pub const DOCK_WIDGET_PICKER_SIZE_DIP: (f32, f32) = (380.0, 428.0);
pub const NODE_DWP_CAT_BASE: u64 = 6_960;
pub const NODE_DWP_ROW_BASE: u64 = 6_970;
pub const NODE_DWP_PREV_PAGE: NodeId = NodeId(6_992);
pub const NODE_DWP_NEXT_PAGE: NodeId = NodeId(6_993);
pub const NODE_DWP_ADD_FOLDER: NodeId = NodeId(6_994);
const PAGE_SIZE: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DockWidgetPickerCategory {
    #[default]
    Popular,
    System,
    Network,
    AiDev,
    Media,
    Productivity,
}

impl DockWidgetPickerCategory {
    pub const ALL: [Self; 6] = [
        Self::Popular,
        Self::System,
        Self::Network,
        Self::AiDev,
        Self::Media,
        Self::Productivity,
    ];
    pub const fn label(self) -> &'static str {
        match self {
            Self::Popular => "Popüler",
            Self::System => "Sistem",
            Self::Network => "Ağ",
            Self::AiDev => "AI & Dev",
            Self::Media => "Medya",
            Self::Productivity => "Üretkenlik",
        }
    }
    pub const fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(Self::Popular),
            1 => Some(Self::System),
            2 => Some(Self::Network),
            3 => Some(Self::AiDev),
            4 => Some(Self::Media),
            5 => Some(Self::Productivity),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct DockWidgetPickerState {
    pub category: DockWidgetPickerCategory,
    pub page: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct PickerWidgetEntry {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub icon: IconKind,
    pub category: DockWidgetPickerCategory,
    pub popular: bool,
}

use DockWidgetPickerCategory as C;
use IconKind as I;

macro_rules! e {
    ($id:expr, $t:expr, $s:expr, $i:expr, $c:expr, $p:expr) => {
        PickerWidgetEntry {
            id: $id,
            title: $t,
            subtitle: $s,
            icon: $i,
            category: $c,
            popular: $p,
        }
    };
}

/// Complete catalog of all 66 canonical Aurora Dock widgets.
#[rustfmt::skip]
pub const DOCK_WIDGET_PICKER_CATALOG: &[PickerWidgetEntry] = &[
    // Core / Popular (16)
    e!("clock", "Saat & Tarih", "Takvim ve ajanda kısayolu", I::Clock, C::Productivity, true),
    e!("media", "Medya Oynatıcı", "Canlı parça ve kontroller", I::Headphones, C::Media, true),
    e!("weather", "Hava Durumu", "Anlık sıcaklık ve durum", I::Cloud, C::Media, true),
    e!("volume-slider", "Ses Sürgüsü", "Tıkla/kaydır ana ses ayarı", I::Volume, C::System, true),
    e!("brightness-slider", "Parlaklık Sürgüsü", "WMI & DDC/CI parlaklık", I::Sun, C::System, true),
    e!("system", "Sistem Monitörü", "Canlı CPU & RAM yüzdesi", I::Activity, C::System, true),
    e!("battery", "Pil & Bluetooth", "Pil yüzdesi ve aksesuarlar", I::Battery, C::System, true),
    e!("network", "Ağ Hızı", "Canlı indirme / yükleme", I::Globe, C::Network, true),
    e!("clipboard", "Pano Kasası", "Son kopyalar & LAN QR", I::Clip, C::Productivity, true),
    e!("quick-tools", "Hızlı Araçlar", "OCR · Pipet · GIF · QR", I::Scissors, C::Productivity, true),
    e!("mic-privacy", "Mikrofon Gizliliği", "Tek tık susturma ve LED", I::Mic, C::System, true),
    e!("desktops", "Sanal Masaüstleri", "Masaüstü geçiş hapları", I::Desktop, C::Productivity, true),
    e!("pomodoro", "Pomodoro Sayacı", "Odak ve mola zamanlayıcı", I::Clock, C::Productivity, true),
    e!("ai-quota", "AI Kota Özeti", "DPAPI & CLI kota izleme", I::Sparkles, C::AiDev, true),
    e!("market", "Piyasa & Döviz", "USD · EUR · Altın · BTC", I::Bolt, C::Productivity, true),
    e!("keyboard-layout", "Klavye Düzeni", "TR / EN aktif dil göstergesi", I::Keyboard, C::Productivity, true),
    // System & Hardware (12)
    e!("gpu-stats", "GPU İstatistikleri", "Ekran kartı yük ve VRAM", I::Activity, C::System, false),
    e!("disk-io", "NVMe Disk I/O", "Okuma / yazma bant genişliği", I::Layers, C::System, false),
    e!("storage-space", "Depolama Alanı", "C: sürücü doluluk oranı", I::Folder, C::System, false),
    e!("thermal-sensor", "Termal Sensör", "CPU / GPU sıcaklık takibi", I::Sun, C::System, false),
    e!("power-mode", "Güç Planı", "Dengeli / Performans / Tasarruf", I::Bolt, C::System, false),
    e!("keep-awake", "Uyanık Tut (Caffeine)", "Uyku modunu geçici engelle", I::Coffee, C::System, false),
    e!("lock-leds", "Klavye Kilit LED", "Caps · Num · Scroll durumu", I::Lock, C::System, false),
    e!("audio-output", "Ses Çıkış Aygıtı", "Hızlı hoparlör / kulaklık seç", I::Volume, C::System, false),
    e!("active-window", "Aktif Pencere", "Ön plandaki uygulama başlığı", I::Monitor, C::System, false),
    e!("uptime", "Oturum Süresi", "Bilgisayar çalışma süresi", I::Clock, C::System, false),
    e!("screen-time", "Günlük Ekran Süresi", "Bugünkü aktif kullanım", I::Activity, C::System, false),
    e!("screenshot-tool", "Ekran Yakalama & OCR", "Tek tık ekran görüntüsü", I::Camera, C::System, false),
    // Network & Connectivity (8)
    e!("wifi-signal", "Wi-Fi Sinyali", "SSID ve çekim gücü", I::Wifi, C::Network, false),
    e!("vpn-status", "VPN Durumu", "Aktif tünel göstergesi", I::Lock, C::Network, false),
    e!("local-ip", "Yerel IP Adresi", "LAN IPv4 kopyalama çipi", I::Globe, C::Network, false),
    e!("ping-watch", "Gecikme (Ping)", "Anlık ms bağlantı izleyici", I::Activity, C::Network, false),
    e!("bt-battery-chip", "BT Pil Çipi", "Kulaklık / fare pil yüzdesi", I::Bluetooth, C::Network, false),
    e!("bt-quick", "Hızlı Bluetooth", "Tek tık BT aygıt erişimi", I::Bluetooth, C::Network, false),
    e!("hotspot-status", "Mobil Erişim Noktası", "Paylaşım bağlantı durumu", I::Wifi, C::Network, false),
    e!("dns-link", "DNS Bağlantısı", "Aktif DNS çözümleyici", I::Globe, C::Network, false),
    // AI Providers & Developer (15)
    e!("ai-claude", "Claude Kotası", "Anthropic Claude kullanım", I::Sparkles, C::AiDev, false),
    e!("ai-codex", "Codex Kotası", "OpenAI Codex kullanım", I::Sparkles, C::AiDev, false),
    e!("ai-gemini", "Gemini Kotası", "Google Gemini kullanım", I::Sparkles, C::AiDev, false),
    e!("ai-copilot", "Copilot Kotası", "GitHub Copilot kullanım", I::Sparkles, C::AiDev, false),
    e!("ai-opencode", "OpenCode Kotası", "OpenCode oturum kotası", I::Sparkles, C::AiDev, false),
    e!("ai-cursor", "Cursor Kotası", "Cursor IDE kullanım", I::Sparkles, C::AiDev, false),
    e!("ai-deepseek", "DeepSeek Kotası", "DeepSeek API kullanım", I::Sparkles, C::AiDev, false),
    e!("ai-openai", "OpenAI Kotası", "OpenAI API kredi durumu", I::Sparkles, C::AiDev, false),
    e!("ai-anthropic", "Anthropic API", "Anthropic kredi durumu", I::Sparkles, C::AiDev, false),
    e!("git-branch", "Git Dalı", "Aktif depo ve dal adı", I::Layers, C::AiDev, false),
    e!("wsl-docker", "WSL & Docker", "Çalışan konteyner sayısı", I::Grid, C::AiDev, false),
    e!("port-watch", "Port İzleyici", "Açık yerel dev portları", I::Bolt, C::AiDev, false),
    e!("ci-status", "CI / Derleme Durumu", "Son boru hattı sonucu", I::Check, C::AiDev, false),
    e!("dev-hash-epoch", "Epoch & Hash", "Anlık Unix zaman / kopya", I::Copy, C::AiDev, false),
    e!("local-ai-pulse", "Ollama & LM Studio", "Yerel LLM sunucu nabzı", I::Sparkles, C::AiDev, false),
    // Media & Ambience (5)
    e!("mini-spectrum", "Canlı Ses Spektrumu", "Gerçek zamanlı ekolayzer", I::Headphones, C::Media, false),
    e!("album-companion", "Albüm Eşlikçisi", "Albüm kapağı ve parça", I::Play, C::Media, false),
    e!("ambient-mixer", "Ortam Sesleri", "Yağmur · Kafe · Odak sesi", I::Cloud, C::Media, false),
    e!("wallpaper-quick", "Hızlı Duvar Kağıdı", "Tek tık arka plan değiştir", I::Palette, C::Media, false),
    e!("sun-arc", "Güneş Yayı", "Gün doğumu ve batımı", I::Sun, C::Media, false),
    // Productivity & Time (10)
    e!("world-clock", "Dünya Saatleri", "İstanbul · Londra · Tokyo", I::Globe, C::Productivity, false),
    e!("day-progress", "Gün İlerlemesi", "Günün tamamlanan yüzdesi", I::Clock, C::Productivity, false),
    e!("year-progress", "Yıl İlerlemesi", "Yılın geçen gün oranı", I::Calendar, C::Productivity, false),
    e!("stopwatch", "Kronometre", "Başlat / durdur süre ölçer", I::Clock, C::Productivity, false),
    e!("countdown-chip", "Geri Sayım Çipi", "Hedef güne kalan süre", I::Calendar, C::Productivity, false),
    e!("scratchpad-chip", "Hızlı Not Çipi", "Not defterine anında erişim", I::Note, C::Productivity, false),
    e!("color-swatch", "Renk Paleti", "Son seçilen HEX renk", I::Pipette, C::Productivity, false),
    e!("meeting-next", "Sonraki Toplantı", "Yaklaşan ajanda etkinliği", I::Bell, C::Productivity, false),
    e!("folder-pin", "Klasör Kısayolu", "Hızlı klasör yığını açıcı", I::Folder, C::Productivity, false),
    e!("hydration-habit", "Su & Alışkanlık", "Günlük su takibi çipi", I::Coffee, C::Productivity, false),
];

pub fn picker_entries_for_category(
    cat: DockWidgetPickerCategory,
) -> Vec<&'static PickerWidgetEntry> {
    DOCK_WIDGET_PICKER_CATALOG
        .iter()
        .filter(|e| match cat {
            DockWidgetPickerCategory::Popular => e.popular,
            other => e.category == other,
        })
        .collect()
}

fn is_widget_enabled(vm: &ShellViewModel, wid: &str) -> bool {
    let pref = format!("dw-{wid}");
    vm.enabled_dock_widget_ids
        .iter()
        .any(|id| id.eq_ignore_ascii_case(wid) || id.eq_ignore_ascii_case(&pref))
        || vm.dock_widget_slots.iter().any(|s| {
            s.id.eq_ignore_ascii_case(wid)
                || s.id.eq_ignore_ascii_case(&pref)
                || s.kind.eq_ignore_ascii_case(wid)
        })
        || vm.dock_widgets.iter().any(|dw| {
            dw.enabled
                && (dw.id.eq_ignore_ascii_case(wid)
                    || dw.id.eq_ignore_ascii_case(&pref)
                    || dw.kind.eq_ignore_ascii_case(wid))
        })
}

// Public Direct2D entrypoint wires painter, picker state, view model, focus, theme, DPI, cache, and builder.
#[allow(clippy::too_many_arguments)]
pub fn render_dock_widget_picker(
    painter: &Painter<'_>,
    rect: RectF,
    state: &DockWidgetPickerState,
    vm: &ShellViewModel,
    hovered: Option<NodeId>,
    pressed: Option<NodeId>,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    let radii = SurfaceRadii::for_flyout();
    paint_popover_shell(painter, rect, radii.outer, theme, &vm.preferences, builder);

    draw_icon_medallion(
        painter,
        rect.x + 24.0,
        rect.y + 21.0,
        24.0,
        7.0,
        IconKind::Grid,
        13.5,
        true,
        false,
        theme.accent_primary,
        theme,
    );
    painter.draw_text_role(
        "Dock Widget'ları Ekle",
        RectF::new(rect.x + 42.0, rect.y + 11.0, rect.w - 134.0, 20.0),
        TypeRole::RowTitle,
        theme.text_primary,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );
    let active_n = DOCK_WIDGET_PICKER_CATALOG
        .iter()
        .filter(|e| is_widget_enabled(vm, e.id))
        .count();
    let count_pill = RectF::new(rect.right() - 88.0, rect.y + 10.0, 76.0, 22.0);
    painter.fill_rounded_rect(count_pill, 11.0, popover_trough_fill(theme));
    painter.stroke_rounded_rect(count_pill, 11.0, popover_hairline(theme), 0.75, false);
    painter.draw_text_role(
        &format!("{active_n}/{} aktif", DOCK_WIDGET_PICKER_CATALOG.len()),
        count_pill,
        TypeRole::ControlNumeric,
        theme.text_secondary,
        TextAlign::Center,
        true,
        false,
        dpi_scale,
        text_cache,
    );

    let trough_r = RectF::new(rect.x + 12.0, rect.y + 38.0, rect.w - 24.0, 56.0);
    draw_recessed_trough(painter, trough_r, 11.0, theme);
    let inner = trough_r.inset(3.0, 3.0);
    let cat_w = (inner.w - 6.0) / 3.0;
    let cat_h = (inner.h - 4.0) * 0.5;
    for (idx, cat) in DockWidgetPickerCategory::ALL.iter().enumerate() {
        let cr = RectF::new(
            inner.x + (idx % 3) as f32 * (cat_w + 3.0),
            inner.y + (idx / 3) as f32 * (cat_h + 4.0),
            cat_w,
            cat_h,
        );
        let nid = NodeId(NODE_DWP_CAT_BASE + idx as u64);
        let sel = *cat == state.category;
        let st = focus.resolve_state(nid, hovered, pressed, sel, false, false);
        let ink = if sel {
            let active_ink = draw_active_segment_pill(painter, cr, 8.0, theme);
            if st == InteractionState::FocusVisible {
                painter.draw_focus_ring(cr, 8.0, theme);
            }
            active_ink
        } else {
            if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
                painter.fill_rounded_rect(
                    cr,
                    8.0,
                    popover_hover_fill(theme, st == InteractionState::Pressed),
                );
            }
            if st == InteractionState::FocusVisible {
                painter.draw_focus_ring(cr, 8.0, theme);
            }
            if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
                theme.text_primary
            } else {
                theme.text_secondary
            }
        };
        painter.draw_text_role(
            cat.label(),
            cr,
            if sel {
                TypeRole::RowTitle
            } else {
                TypeRole::Control
            },
            ink,
            TextAlign::Center,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        builder.push_node(LayoutNode {
            id: nid,
            bounds: cr,
            clip: Some(rect),
            z_index: 7,
            interactive: true,
            focusable: true,
            focus_order: Some(1 + idx as u32),
            action: HitAction::Toggle(nid.0),
            a11y: A11yNode::new(A11yRole::TabItem, cat.label(), 0).with_state(A11yState {
                selected: sel,
                focused: focus.focused() == Some(nid),
                ..Default::default()
            }),
            tooltip: None,
        });
    }

    let list_top = rect.y + 102.0;
    draw_popover_divider(
        painter,
        rect.x + 14.0,
        list_top - 4.0,
        rect.right() - 14.0,
        theme,
        dpi_scale,
    );

    let items = picker_entries_for_category(state.category);
    let page_count = items.len().div_ceil(PAGE_SIZE).max(1);
    let page = state.page.min(page_count - 1);
    let slice = &items[(page * PAGE_SIZE)..((page + 1) * PAGE_SIZE).min(items.len())];
    for (i, entry) in slice.iter().enumerate() {
        let row_r = RectF::new(
            rect.x + 10.0,
            list_top + i as f32 * 35.0,
            rect.w - 20.0,
            33.0,
        );
        let nid = NodeId(NODE_DWP_ROW_BASE + i as u64);
        let enabled = is_widget_enabled(vm, entry.id);
        let st = focus.resolve_state(nid, hovered, pressed, false, false, false);
        let is_hot = matches!(st, InteractionState::Hover | InteractionState::Pressed);
        if is_hot {
            draw_menu_row_bg(painter, row_r, 9.0, st, false, theme);
        } else {
            if enabled {
                painter.fill_rounded_rect(row_r, 9.0, theme.accent_primary.with_alpha(0.055));
            }
            if st == InteractionState::FocusVisible {
                painter.draw_focus_ring(row_r, 9.0, theme);
            }
        }
        let ico_col = if enabled {
            theme.accent_primary
        } else if is_hot {
            theme.text_primary
        } else {
            theme.text_secondary
        };
        draw_icon_medallion(
            painter,
            row_r.x + 17.0,
            row_r.center_y(),
            24.0,
            7.5,
            entry.icon,
            13.0,
            enabled,
            false,
            ico_col,
            theme,
        );
        let (tx, tw) = (row_r.x + 36.0, (row_r.w - 86.0).max(80.0));
        painter.draw_text_role(
            entry.title,
            RectF::new(tx, row_r.y + 2.0, tw, 16.0),
            TypeRole::Control,
            theme.text_primary,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        painter.draw_text_role(
            entry.subtitle,
            RectF::new(tx, row_r.y + 17.0, tw, 14.0),
            TypeRole::Caption,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        builder.push_node(LayoutNode {
            id: nid,
            bounds: row_r,
            clip: Some(rect),
            z_index: 7,
            interactive: true,
            focusable: true,
            focus_order: Some(10 + i as u32),
            action: HitAction::Toggle(nid.0),
            a11y: A11yNode::new(A11yRole::ToggleButton, entry.title, 0).with_state(A11yState {
                checked: enabled,
                focused: focus.focused() == Some(nid),
                ..Default::default()
            }),
            tooltip: Some(entry.subtitle.into()),
        });
        let sw_r = RectF::new(row_r.right() - 42.0, row_r.center_y() - 10.0, 36.0, 20.0);
        painter.draw_toggle_switch_toned(sw_r, enabled, st, theme, true);
    }

    let foot_y = rect.bottom() - 37.0;
    draw_popover_divider(
        painter,
        rect.x + 14.0,
        foot_y - 5.0,
        rect.right() - 14.0,
        theme,
        dpi_scale,
    );
    if page_count > 1 {
        for (nid, pr, ico, disabled, tip) in [
            (
                NODE_DWP_PREV_PAGE,
                RectF::new(rect.x + 12.0, foot_y, 26.0, 26.0),
                IconKind::ChevronLeft,
                page == 0,
                "Önceki Sayfa",
            ),
            (
                NODE_DWP_NEXT_PAGE,
                RectF::new(rect.x + 88.0, foot_y, 26.0, 26.0),
                IconKind::ChevronRight,
                page + 1 >= page_count,
                "Sonraki Sayfa",
            ),
        ] {
            let st = focus.resolve_state(nid, hovered, pressed, false, disabled, false);
            let is_hot =
                !disabled && matches!(st, InteractionState::Hover | InteractionState::Pressed);
            painter.fill_rounded_rect(
                pr,
                13.0,
                if is_hot {
                    popover_hover_fill(theme, st == InteractionState::Pressed)
                } else {
                    popover_card_fill(theme, false)
                },
            );
            painter.stroke_rounded_rect(pr, 13.0, popover_hairline(theme), 0.75, false);
            if st == InteractionState::FocusVisible {
                painter.draw_focus_ring(pr, 13.0, theme);
            }
            let ico_col = if disabled {
                theme.text_disabled
            } else if is_hot {
                theme.text_primary
            } else {
                theme.text_secondary
            };
            painter.draw_icon(ico, pr.center_x(), pr.center_y(), 12.0, ico_col);
            builder.push_node(LayoutNode {
                id: nid,
                bounds: pr,
                clip: Some(rect),
                z_index: 7,
                interactive: !disabled,
                focusable: !disabled,
                focus_order: None,
                action: HitAction::Invoke(nid.0),
                a11y: A11yNode::new(A11yRole::Button, tip, 0).with_state(A11yState {
                    disabled,
                    focused: focus.focused() == Some(nid),
                    ..Default::default()
                }),
                tooltip: Some(tip.into()),
            });
        }
        let page_pill = RectF::new(rect.x + 42.0, foot_y + 2.0, 42.0, 22.0);
        painter.fill_rounded_rect(page_pill, 11.0, popover_trough_fill(theme));
        painter.draw_text_role(
            &format!("{}/{}", page + 1, page_count),
            page_pill,
            TypeRole::ControlNumeric,
            theme.text_secondary,
            TextAlign::Center,
            true,
            false,
            dpi_scale,
            text_cache,
        );
    }

    let fld_r = RectF::new(rect.right() - 130.0, foot_y, 118.0, 26.0);
    let fld_st = focus.resolve_state(NODE_DWP_ADD_FOLDER, hovered, pressed, false, false, false);
    let fld_hot = matches!(fld_st, InteractionState::Hover | InteractionState::Pressed);
    painter.fill_rounded_rect(
        fld_r,
        13.0,
        if fld_hot {
            popover_hover_fill(theme, fld_st == InteractionState::Pressed)
        } else {
            popover_card_fill(theme, false)
        },
    );
    painter.stroke_rounded_rect(fld_r, 13.0, popover_hairline(theme), 0.75, false);
    if fld_st == InteractionState::FocusVisible {
        painter.draw_focus_ring(fld_r, 13.0, theme);
    }
    painter.draw_icon(
        IconKind::Folder,
        fld_r.x + 14.0,
        fld_r.center_y(),
        12.5,
        theme.accent_primary,
    );
    painter.draw_text_role(
        "+ Klasör Ekle",
        RectF::new(fld_r.x + 25.0, fld_r.y, (fld_r.w - 31.0).max(20.0), fld_r.h),
        TypeRole::Control,
        theme.text_primary,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );
    builder.push_node(LayoutNode {
        id: NODE_DWP_ADD_FOLDER,
        bounds: fld_r,
        clip: Some(rect),
        z_index: 7,
        interactive: true,
        focusable: true,
        focus_order: None,
        action: HitAction::Invoke(NODE_DWP_ADD_FOLDER.0),
        a11y: A11yNode::new(A11yRole::Button, "Klasör Ekle", 0).with_state(A11yState {
            focused: focus.focused() == Some(NODE_DWP_ADD_FOLDER),
            ..Default::default()
        }),
        tooltip: Some("Dock'a klasör kısayolu ekle".into()),
    });
}

pub fn dock_widget_picker_handle_local(node_id: NodeId, state: &mut DockWidgetPickerState) -> bool {
    match node_id.0 {
        id if (NODE_DWP_CAT_BASE..NODE_DWP_CAT_BASE + 6).contains(&id) => {
            if let Some(cat) =
                DockWidgetPickerCategory::from_index((id - NODE_DWP_CAT_BASE) as usize)
            {
                if state.category != cat {
                    state.category = cat;
                    state.page = 0;
                    return true;
                }
            }
            false
        }
        id if id == NODE_DWP_PREV_PAGE.0 && state.page > 0 => {
            state.page -= 1;
            true
        }
        id if id == NODE_DWP_NEXT_PAGE.0 => {
            let max_p = picker_entries_for_category(state.category)
                .len()
                .div_ceil(PAGE_SIZE)
                .saturating_sub(1);
            if state.page < max_p {
                state.page += 1;
                true
            } else {
                false
            }
        }
        _ => false,
    }
}

pub fn dock_widget_picker_action(
    node_id: NodeId,
    state: &DockWidgetPickerState,
) -> Option<UiAction> {
    if node_id == NODE_DWP_ADD_FOLDER {
        return Some(UiAction::AddDockFolder);
    }
    if (NODE_DWP_ROW_BASE..NODE_DWP_ROW_BASE + PAGE_SIZE as u64).contains(&node_id.0) {
        let items = picker_entries_for_category(state.category);
        let page = state
            .page
            .min(items.len().div_ceil(PAGE_SIZE).saturating_sub(1));
        let entry = items.get(page * PAGE_SIZE + (node_id.0 - NODE_DWP_ROW_BASE) as usize)?;
        return Some(UiAction::ToggleDockWidgetLive {
            widget_id: entry.id.to_string(),
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn picker_catalog_covers_all_66_unique_widgets_and_toggles_cleanly() {
        assert_eq!(DOCK_WIDGET_PICKER_CATALOG.len(), 66);
        let unique: HashSet<&str> = DOCK_WIDGET_PICKER_CATALOG.iter().map(|e| e.id).collect();
        assert_eq!(unique.len(), 66);

        let mut st = DockWidgetPickerState::default();
        assert_eq!(
            dock_widget_picker_action(NodeId(NODE_DWP_ROW_BASE), &st),
            Some(UiAction::ToggleDockWidgetLive {
                widget_id: "clock".into()
            })
        );
        assert!(dock_widget_picker_handle_local(
            NodeId(NODE_DWP_CAT_BASE + 3),
            &mut st
        ));
        assert_eq!(st.category, DockWidgetPickerCategory::AiDev);
        assert!(dock_widget_picker_handle_local(NODE_DWP_NEXT_PAGE, &mut st));
        assert_eq!(st.page, 1);
        assert!(matches!(
            dock_widget_picker_action(NodeId(NODE_DWP_ROW_BASE), &st),
            Some(UiAction::ToggleDockWidgetLive { .. })
        ));
        assert_eq!(
            dock_widget_picker_action(NODE_DWP_ADD_FOLDER, &st),
            Some(UiAction::AddDockFolder)
        );
    }
}
