//! Sub-tab 2 (**Yerleşim ve Davranış**) and Sub-tab 3 (**Fare ve Hareketler**)
//! of **Dock ve Kabuk**, grouped inside elevated Material 3 Atelier cards.

use aurora_design::{crisp_hairline_dip, TypeRole};
use aurora_render::{IconKind, RectF, TextAlign};

use crate::action_ids::{PrefToggleId, StudioHitTarget};
use crate::pages::rows::PageCtx;
use crate::pages::shell_folders_section::{
    draw_card_shell, draw_dock_pinned_folders_section, draw_single_text, CARD_GAP, CARD_INSET,
};
use crate::studio_palette::{draw_status_pill, StudioRadii};

const CARD_BOT: f32 = 8.0;

enum RowItem<'a> {
    Toggle(&'a str, &'a str, &'a str, PrefToggleId),
    Seg(
        &'a str,
        &'a str,
        &'a str,
        &'a [&'a str],
        fn(u8) -> StudioHitTarget,
        usize,
    ),
    Pills(
        &'a str,
        &'a str,
        &'a str,
        &'a [&'a str],
        fn(u8) -> StudioHitTarget,
        usize,
    ),
    Slider(&'a str, &'a str, &'a str, f32, String, StudioHitTarget),
    AppBarNote(bool, IconKind, &'static str, &'static str),
}

fn idx_of(val: &str, opts: &[&str], fallback: usize) -> usize {
    opts.iter().position(|&o| o == val).unwrap_or(fallback)
}

fn appbar_note_spec(
    reserve_on: bool,
    always_visible: bool,
) -> (bool, IconKind, &'static str, &'static str) {
    if reserve_on && always_visible {
        (
            true,
            IconKind::Check,
            "Aktif",
            "Açıkken WhatsApp, tarayıcı vb. tam ekran pencereler Dock'un tam üstünde durur.",
        )
    } else if reserve_on {
        (
            false,
            IconKind::Bolt,
            "Kısmi",
            "Çalışma alanı açık ama Otomatik Gizle/Kaçın modunda pencereler tüm ekranı kullanır.",
        )
    } else {
        (
            false,
            IconKind::Bell,
            "Kapalı",
            "Uyarı: WhatsApp ve tarayıcı gibi tam ekran pencereler Dock arkasına girip örtüşebilir!",
        )
    }
}

fn appbar_banner_height(row_w: f32, msg: &str) -> f32 {
    let text_w = (row_w - 98.0).max(120.0);
    if msg.chars().count() as f32 * 6.3 > text_w * 0.94 {
        44.0
    } else {
        32.0
    }
}

fn item_height(ctx: &PageCtx<'_, '_>, inner_w: f32, item: &RowItem<'_>) -> f32 {
    match item {
        RowItem::Toggle(_, _, desc, _)
        | RowItem::Seg(_, _, desc, _, _, _)
        | RowItem::Slider(_, _, desc, _, _, _) => ctx.setting_row_height(desc, 54.0, CARD_INSET),
        RowItem::Pills(_, _, desc, labels, _, _) => {
            PageCtx::choice_pills_row_height(inner_w, desc, labels)
        }
        RowItem::AppBarNote(_, _, _, msg) => 2.0 + appbar_banner_height(inner_w, msg) + 10.0,
    }
}

fn render_card(ctx: &mut PageCtx<'_, '_>, y: f32, title: &str, items: &[RowItem<'_>]) -> f32 {
    let inner_w = (ctx.content_w() - CARD_INSET * 2.0).max(160.0);
    let body_h: f32 = items.iter().map(|it| item_height(ctx, inner_w, it)).sum();
    let (card, body_y) = draw_card_shell(ctx, y, title, body_h, CARD_BOT);
    ctx.with_inset(CARD_INSET, |c| {
        let mut ry = body_y;
        for (idx, item) in items.iter().enumerate() {
            let div = idx + 1 < items.len()
                && !matches!(items.get(idx + 1), Some(RowItem::AppBarNote(..)));
            ry = match item {
                RowItem::Toggle(id, label, desc, pref) => c.draw_toggle_row(
                    ry,
                    id,
                    label,
                    desc,
                    c.state.pref_value(*pref),
                    StudioHitTarget::TogglePref(*pref),
                    div,
                ),
                RowItem::Seg(id, label, desc, labels, make, active) => {
                    let opts: Vec<(&str, StudioHitTarget)> = labels
                        .iter()
                        .enumerate()
                        .map(|(i, &l)| (l, make(i as u8)))
                        .collect();
                    c.draw_segmented_row(ry, id, label, desc, &opts, *active, div)
                }
                RowItem::Pills(id, label, desc, labels, make, active) => {
                    let opts: Vec<(&str, StudioHitTarget)> = labels
                        .iter()
                        .enumerate()
                        .map(|(i, &l)| (l, make(i as u8)))
                        .collect();
                    c.draw_choice_pills_row(ry, id, label, desc, &opts, *active, div)
                }
                RowItem::Slider(id, label, desc, val, readout, target) => {
                    c.draw_slider_row(ry, id, label, desc, *val, readout, *target, div)
                }
                RowItem::AppBarNote(is_ok, icon, badge, msg) => {
                    let bh = appbar_banner_height(inner_w, msg);
                    draw_appbar_workarea_status_note(c, ry, *is_ok, *icon, badge, msg, bh)
                }
            };
        }
        ry
    });
    card.bottom()
}

/// Sub-tab 2: **Yerleşim ve Davranış**
pub(crate) fn render_dock_layout_tab(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    use StudioHitTarget as T;
    let p = &ctx.state.prefs;
    let scale_pct = p.dock_scale_percent.clamp(75, 135);
    let mag_pct = p.dock_magnification_percent.clamp(0, 80);
    let (eff_thick, eff_ico) = aurora_core::dock_resolved_dimensions_dip(
        p.effective_shell_architecture(),
        p.effective_dock_density(),
        scale_pct,
        p.dock_icon_size_percent,
    );
    let icon_preset_idx = match p.dock_icon_size_percent {
        0 => 0,
        50 => 1,
        66 => 2,
        78 => 3,
        90 => 4,
        _ => usize::MAX,
    };
    let eff_pct = if p.dock_icon_size_percent <= 0 {
        (eff_ico / eff_thick.max(1.0) * 100.0).clamp(44.0, 92.0)
    } else {
        p.dock_icon_size_percent.clamp(44, 92) as f32
    };
    let icon_frac = ((eff_pct - 44.0) / 48.0).clamp(0.0, 1.0);
    let icon_readout = if p.dock_icon_size_percent <= 0 {
        format!("Oto ({:.0} px)", eff_ico)
    } else {
        format!(
            "{:.0} px (%{})",
            eff_ico,
            p.dock_icon_size_percent.clamp(44, 92)
        )
    };
    let edge_idx = idx_of(p.effective_dock_edge(), &["Bottom", "Left", "Right"], 0);
    let dens_idx = idx_of(
        p.effective_dock_density(),
        &["Compact", "Standard", "Cozy"],
        1,
    );
    let vis_idx = idx_of(
        p.effective_dock_mode(),
        &["AlwaysVisible", "SmartDodge", "AutoHide"],
        0,
    );
    let hub_idx = idx_of(
        &ctx.state.dock_hub_style,
        &["cards", "fan3d", "dendritic", "radial"],
        2,
    );
    let cc_idx = idx_of(
        &ctx.state.control_center_style,
        &[
            "aurora-glass",
            "windows-fluent",
            "macos-bento",
            "atelier-matte",
            "compact-command",
        ],
        0,
    );
    let dock_status_idx = idx_of(
        &ctx.state.dock_status_style,
        &[
            "glass-capsule",
            "minimal-glyph",
            "segmented-bento",
            "braun-telemetry",
            "aurora-pill",
        ],
        0,
    );
    let ind_idx = idx_of(
        &ctx.state.dock_indicator_style,
        &["glow", "dot", "pill", "line"],
        2,
    );
    let hov_idx = idx_of(
        &ctx.state.dock_hover_style,
        &["lift", "wave", "glow", "scale"],
        0,
    );
    let reserve_on = ctx.state.pref_value(PrefToggleId::ReserveWorkArea);
    let (is_ok, note_icon, note_badge, note_msg) =
        appbar_note_spec(reserve_on, p.effective_dock_mode() == "AlwaysVisible");

    let c1 = [
        RowItem::Seg(
            "dock-edge",
            "Dock Konumu",
            "Görev çubuğunun ekranın hangi kenarında duracağını seçin (yatay veya dikey).",
            &["Alt", "Sol", "Sağ"],
            T::SetDockEdge,
            edge_idx,
        ),
        RowItem::Seg(
            "dock-density",
            "Yükseklik",
            "İnce, Normal veya Geniş şerit yüksekliğiyle simge ferahlığını ayarlayın.",
            &["İnce", "Normal", "Geniş"],
            T::SetDockDensity,
            dens_idx,
        ),
        RowItem::Pills(
            "dock-icon-size-preset",
            "Simge Boyutu",
            "Dock yüksekliğini değiştirmeden mevcut şerit içinde simge boyutunu seçin.",
            &["Otomatik", "Küçük", "Normal", "Büyük", "Tam"],
            T::SetDockIconSizePreset,
            icon_preset_idx,
        ),
        RowItem::Slider(
            "dock-icon-size",
            "İnce Simge Boyutu",
            "Mevcut Dock yüksekliği sabit kalırken simgeleri %44–%92 aralığında hassas ayarlayın.",
            icon_frac,
            icon_readout,
            T::DockIconSizeSlider,
        ),
        RowItem::Slider(
            "dock-scale",
            "Ölçek",
            "Ekran boyutunuza göre Dock'un ve simgelerin genel büyüklüğü (%75–%135).",
            (scale_pct - 75) as f32 / 60.0,
            format!("%{scale_pct}"),
            T::DockScaleSlider,
        ),
        RowItem::Slider(
            "dock-magnification",
            "Üzerine Gelince Simge Büyütme",
            "Fareyle simgelerin üzerinde gezinirken ne kadar büyüyerek öne çıkacağı.",
            mag_pct as f32 / 80.0,
            format!("%{mag_pct}"),
            T::DockMagSlider,
        ),
    ];
    let c2 = [
        RowItem::Toggle(
            "reserve-workarea",
            "Pencereler Dock Arkasına Girmesin (Çalışma Alanı / AppBar)",
            "Windows çalışma alanını ayırır; tam ekran pencereler Dock üstünde durur.",
            PrefToggleId::ReserveWorkArea,
        ),
        RowItem::AppBarNote(is_ok, note_icon, note_badge, note_msg),
        RowItem::Toggle(
            "per-monitor-filter",
            "Çoklu Monitör Filtresi",
            "Her monitördeki Dock yalnızca kendi ekranındaki açık uygulamaları listeler.",
            PrefToggleId::PerMonitorFilter,
        ),
        RowItem::Seg(
            "dock-visibility",
            "Otomatik Gizleme",
            "Dock sabit kalsın mı, yaklaşan pencerede mi çekilsin yoksa gizlensin mi?",
            &["Sabit", "Kaçın", "Gizle"],
            T::SetDockVisibility,
            vis_idx,
        ),
    ];
    let c3 = [
        RowItem::Pills(
            "dock-hub-style",
            "Pencere Önizleme Stili",
            "Açık bir uygulama simgesinin üzerine geldiğinizde canlı DWM pencere önizleme düzeni.",
            &[
                "Win11 Kartlar",
                "3D Yelpaze",
                "Dendritik Küre",
                "Prizma Yay",
            ],
            T::SetHubStyle,
            hub_idx,
        ),
        RowItem::Pills(
            "control-center-style",
            "Kontrol Merkezi Stili",
            "Dock sağ durum alanından açılan Wi-Fi, Bluetooth, ses, parlaklık ve bildirim paneli düzeni.",
            &[
                "Tahoe Sıvı Cam",
                "Mica Vitrini",
                "Bento Vitrin",
                "Braun Atölye",
                "Kokpit HUD",
            ],
            T::SetControlCenterStyle,
            cc_idx,
        ),
        RowItem::Pills(
            "dock-status-style",
            "Dock Durum Alanı Stili",
            "Dock sağ köşesindeki Wi-Fi, ses, pil ve bildirim alanının görsel stilini seçin.",
            &[
                "Kristal Kapsül",
                "Yalın İkonlar",
                "Bento Bölümler",
                "Braun Kadran",
                "Aurora Işıltı",
            ],
            T::SetDockStatusStyle,
            dock_status_idx,
        ),
        RowItem::Pills(
            "dock-indicator-style",
            "Açık Uygulama Göstergesi",
            "Çalışan uygulamaların altında veya yanında görünen aktif durum işareti.",
            &["Parıltı", "Nokta", "Hap", "Çizgi"],
            T::SetDockIndicatorStyle,
            ind_idx,
        ),
        RowItem::Pills(
            "dock-hover-style",
            "Üzerine Gelme Efekti",
            "Fare imleci uygulama simgelerinin üzerinden geçerken oynatılan tepki stili.",
            &["Yükselme", "Dalga", "Parlama", "Büyüme"],
            T::SetDockHoverStyle,
            hov_idx,
        ),
        RowItem::Toggle(
            "teams-presence",
            "Microsoft Teams Durum İşaretleri",
            "Teams simgesi üzerinde çevrimiçi/toplantıda rengi ve okunmamış bildirim sayacı gösterir.",
            PrefToggleId::TeamsPresence,
        ),
        RowItem::Toggle(
            "hide-native-taskbar",
            "Windows Görev Çubuğunu Gizle",
            "Aurora çalışırken yerel Windows görev çubuğunu güvenle gizler; kapanınca geri açar.",
            PrefToggleId::HideNativeTaskbar,
        ),
    ];

    let y = render_card(ctx, start_y, "Konum ve Boyut", &c1);
    let y = render_card(ctx, y + CARD_GAP, "Pencere ve Ekran Davranışı", &c2);
    let y = render_card(
        ctx,
        y + CARD_GAP,
        "Önizleme, Gösterge ve Hover Efektleri",
        &c3,
    );
    draw_dock_pinned_folders_section(ctx, y + CARD_GAP)
}

fn draw_appbar_workarea_status_note(
    ctx: &mut PageCtx<'_, '_>,
    y: f32,
    is_success: bool,
    icon: IconKind,
    badge: &str,
    message: &str,
    banner_h: f32,
) -> f32 {
    let pal = ctx.palette();
    let (x, w) = (ctx.row_x(), ctx.row_w());
    let banner = RectF::new(x, y + 2.0, w, banner_h);
    let (bg, fg, border) = if is_success {
        (
            pal.success_container,
            pal.on_success_container,
            if pal.is_high_contrast {
                pal.outline_strong
            } else {
                pal.success.with_alpha(0.18)
            },
        )
    } else {
        (
            pal.warning_container,
            pal.on_warning_container,
            if pal.is_high_contrast {
                pal.outline_strong
            } else {
                pal.warning.with_alpha(0.22)
            },
        )
    };
    ctx.painter
        .fill_rounded_rect(banner, StudioRadii::NESTED_CARD, bg);
    ctx.painter.stroke_rounded_rect(
        banner,
        StudioRadii::NESTED_CARD,
        border,
        if pal.is_high_contrast { 1.5 } else { 0.85 },
        false,
    );

    let pill = RectF::new(banner.x + 8.0, banner.center_y() - 10.5, 68.0, 21.0);
    draw_status_pill(
        ctx.painter,
        pill,
        badge,
        Some(icon),
        is_success,
        &pal,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    let text_r = RectF::new(
        pill.right() + 10.0,
        banner.y + 4.0,
        (banner.right() - pill.right() - 20.0).max(80.0),
        banner.h - 8.0,
    );
    if banner_h > 36.0 {
        ctx.painter.draw_text_role(
            message,
            text_r,
            TypeRole::Caption,
            fg,
            TextAlign::Left,
            false,
            true,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    } else {
        draw_single_text(ctx, message, text_r, TypeRole::Caption, fg, TextAlign::Left);
    }

    let bottom = banner.bottom() + 10.0;
    ctx.painter.draw_line(
        x,
        bottom,
        x + w,
        bottom,
        pal.outline_variant,
        crisp_hairline_dip(ctx.dpi_scale),
        false,
    );
    bottom
}

/// Sub-tab 3: **Fare ve Hareketler**
pub(crate) fn render_dock_mouse_tab(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    use StudioHitTarget as T;
    let p = &ctx.state.prefs;
    let dbl_idx = idx_of(
        p.effective_empty_dblclick_action(),
        &[
            "show-desktop",
            "lock",
            "omni",
            "task-manager",
            "settings",
            "none",
        ],
        0,
    );
    let mid_idx = idx_of(
        p.effective_empty_midclick_action(),
        &[
            "media-play",
            "show-desktop",
            "task-view",
            "mute",
            "omni",
            "none",
            "quick-wheel",
        ],
        0,
    );
    let wheel_idx = idx_of(
        p.effective_empty_wheel_action(),
        &["volume", "brightness", "desktop", "media", "none"],
        0,
    );
    let app_mid_idx = idx_of(
        p.effective_app_midclick_action(),
        &["new-window", "close-window", "toggle-minimize", "none"],
        0,
    );

    let c1 = [
        RowItem::Pills(
            "dock-empty-dblclick",
            "Boş Dock Çift Tık",
            "Dock üzerindeki boş bir alana çift tıkladığınızda hangi işlem çalışsın?",
            &[
                "Masaüstünü Göster",
                "Ekranı Kilitle",
                "OmniSearch",
                "Görev Yöneticisi",
                "Ayarlar",
                "Kapalı",
            ],
            T::SetEmptyDockDoubleClick,
            dbl_idx,
        ),
        RowItem::Pills(
            "dock-empty-midclick",
            "Boş Dock Orta Tık",
            "Dock üzerindeki boş alana fare orta tuşuyla tıkladığınızda ne yapılsın?",
            &[
                "Medya Oynat/Duraklat",
                "Masaüstünü Göster",
                "Görev Görünümü",
                "Sesi Sustur",
                "OmniSearch",
                "Kapalı",
                "Hızlı Çark",
            ],
            T::SetEmptyDockMiddleClick,
            mid_idx,
        ),
        RowItem::Pills(
            "dock-empty-wheel",
            "Boş Dock Fare Tekerleği",
            "Dock üzerinde fare tekerleğini yukarı/aşağı çevirdiğinizde ne ayarlanacak?",
            &[
                "Ses Seviyesi",
                "Ekran Parlaklığı",
                "Sanal Masaüstü",
                "Medya Parça",
                "Kapalı",
            ],
            T::SetEmptyDockWheel,
            wheel_idx,
        ),
        RowItem::Pills(
            "app-midclick",
            "Uygulama Simgesi Orta Tık",
            "Dock'taki bir uygulama simgesine orta tuşla tıkladığınızda hangi eylem yapılsın?",
            &[
                "Yeni Pencere Aç",
                "Pencereyi Kapat",
                "Göster/Küçült",
                "Kapalı",
            ],
            T::SetAppMiddleClick,
            app_mid_idx,
        ),
    ];
    let c2 = [
        RowItem::Toggle(
            "dock-scrub-enabled",
            "Widget Tekerlek Hareketleri",
            "Ses, parlaklık ve medya widget'larının üzerinde fare tekerleğiyle anında ayar yapın.",
            PrefToggleId::DockScrubGestures,
        ),
        RowItem::Toggle(
            "per-app-audio",
            "Uygulama Bazlı Ses Kontrolü",
            "Ses çıkaran uygulama simgelerinde canlı ses göstergesi ve tek tıkla susturma sunar.",
            PrefToggleId::PerAppAudio,
        ),
    ];

    let y = render_card(
        ctx,
        start_y,
        "Boş Dock Alanı ve Uygulama Simgesi Fare Kısayolları",
        &c1,
    );
    render_card(ctx, y + CARD_GAP, "Hızlı Tekerlek ve Ses Hareketleri", &c2)
}
