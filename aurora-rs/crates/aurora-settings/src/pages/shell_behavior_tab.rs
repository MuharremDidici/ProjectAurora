//! Sub-tab 2 (**Yerleşim ve Davranış**) and Sub-tab 3 (**Fare ve Hareketler**)
//! of **Dock ve Kabuk**.

use aurora_core::ColorMode;
use aurora_design::TypeRole;
use aurora_render::{IconKind, RectF, TextAlign};

use crate::action_ids::{PrefToggleId, StudioHitTarget};
use crate::pages::rows::PageCtx;
use crate::pages::shell_folders_section::{draw_dock_pinned_folders_section, draw_single_text};

fn idx_of(val: &str, opts: &[&str], fallback: usize) -> usize {
    opts.iter().position(|&o| o == val).unwrap_or(fallback)
}

#[allow(clippy::too_many_arguments)]
fn draw_seg_for(
    ctx: &mut PageCtx<'_, '_>,
    y: f32,
    id: &str,
    title: &str,
    desc: &str,
    labels: &[&str],
    make: fn(u8) -> StudioHitTarget,
    active_idx: usize,
) -> f32 {
    let opts: Vec<(&str, StudioHitTarget)> = labels
        .iter()
        .enumerate()
        .map(|(i, &l)| (l, make(i as u8)))
        .collect();
    ctx.draw_segmented_row(y, id, title, desc, &opts, active_idx, true)
}

#[allow(clippy::too_many_arguments)]
fn draw_pills_for(
    ctx: &mut PageCtx<'_, '_>,
    y: f32,
    id: &str,
    title: &str,
    desc: &str,
    labels: &[&str],
    make: fn(u8) -> StudioHitTarget,
    active_idx: usize,
) -> f32 {
    let opts: Vec<(&str, StudioHitTarget)> = labels
        .iter()
        .enumerate()
        .map(|(i, &l)| (l, make(i as u8)))
        .collect();
    ctx.draw_choice_pills_row(y, id, title, desc, &opts, active_idx, true)
}

/// Sub-tab 2: **Yerleşim ve Davranış**
pub(crate) fn render_dock_layout_tab(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    use StudioHitTarget as T;
    let mut y = ctx.draw_kicker(start_y, "Konum ve Boyut");

    let edge_idx = idx_of(
        ctx.state.prefs.effective_dock_edge(),
        &["Bottom", "Left", "Right"],
        0,
    );
    y = draw_seg_for(
        ctx,
        y,
        "dock-edge",
        "Dock Konumu",
        "Görev çubuğunun ekranın hangi kenarında duracağını seçin (yatay veya dikey).",
        &["Alt", "Sol", "Sağ"],
        T::SetDockEdge,
        edge_idx,
    );

    let dens_idx = idx_of(
        ctx.state.prefs.effective_dock_density(),
        &["Compact", "Standard", "Cozy"],
        1,
    );
    y = draw_seg_for(
        ctx,
        y,
        "dock-density",
        "Yükseklik",
        "İnce, Normal veya Geniş şerit yüksekliğiyle simge ferahlığını ayarlayın.",
        &["İnce", "Normal", "Geniş"],
        T::SetDockDensity,
        dens_idx,
    );

    let scale_pct = ctx.state.prefs.dock_scale_percent.clamp(75, 135);
    y = ctx.draw_slider_row(
        y,
        "dock-scale",
        "Ölçek",
        "Ekran boyutunuza göre Dock'un ve simgelerin genel büyüklüğü (%75–%135).",
        (scale_pct - 75) as f32 / 60.0,
        &format!("%{scale_pct}"),
        T::DockScaleSlider,
        true,
    );

    let mag_pct = ctx.state.prefs.dock_magnification_percent.clamp(0, 80);
    y = ctx.draw_slider_row(
        y,
        "dock-magnification",
        "Üzerine Gelince Simge Büyütme",
        "Fareyle simgelerin üzerinde gezinirken ne kadar büyüyerek öne çıkacağı.",
        mag_pct as f32 / 80.0,
        &format!("%{mag_pct}"),
        T::DockMagSlider,
        true,
    );

    y = ctx.draw_kicker(y + 12.0, "Pencere ve Ekran Davranışı");

    let reserve_on = ctx.state.pref_value(PrefToggleId::ReserveWorkArea);
    y = ctx.draw_toggle_row(
        y,
        "reserve-workarea",
        "Pencereler Dock Arkasına Girmesin (Çalışma Alanı / AppBar)",
        "Windows çalışma alanını ayırır; tam ekran pencereler Dock üstünde durur.",
        reserve_on,
        T::TogglePref(PrefToggleId::ReserveWorkArea),
        false,
    );
    y = draw_appbar_workarea_status_note(ctx, y, reserve_on);

    y = ctx.draw_toggle_row(
        y,
        "per-monitor-filter",
        "Çoklu Monitör Filtresi",
        "Her monitördeki Dock yalnızca kendi ekranındaki açık uygulamaları listeler.",
        ctx.state.pref_value(PrefToggleId::PerMonitorFilter),
        T::TogglePref(PrefToggleId::PerMonitorFilter),
        true,
    );

    let vis_idx = idx_of(
        ctx.state.prefs.effective_dock_mode(),
        &["AlwaysVisible", "SmartDodge", "AutoHide"],
        0,
    );
    y = draw_seg_for(
        ctx,
        y,
        "dock-visibility",
        "Otomatik Gizleme",
        "Dock sabit kalsın mı, yaklaşan pencerede mi çekilsin yoksa gizlensin mi?",
        &["Sabit", "Kaçın", "Gizle"],
        T::SetDockVisibility,
        vis_idx,
    );

    y = ctx.draw_kicker(y + 12.0, "Önizleme, Gösterge ve Hover Efektleri");

    let hub_idx = idx_of(
        &ctx.state.dock_hub_style,
        &["cards", "fan3d", "dendritic", "radial"],
        2,
    );
    y = draw_pills_for(
        ctx,
        y,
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
    );

    let ind_idx = idx_of(
        &ctx.state.dock_indicator_style,
        &["glow", "dot", "pill", "line"],
        2,
    );
    y = draw_pills_for(
        ctx,
        y,
        "dock-indicator-style",
        "Açık Uygulama Göstergesi",
        "Çalışan uygulamaların altında veya yanında görünen aktif durum işareti.",
        &["Parıltı", "Nokta", "Hap", "Çizgi"],
        T::SetDockIndicatorStyle,
        ind_idx,
    );

    let hov_idx = idx_of(
        &ctx.state.dock_hover_style,
        &["lift", "wave", "glow", "scale"],
        0,
    );
    y = draw_pills_for(
        ctx,
        y,
        "dock-hover-style",
        "Üzerine Gelme Efekti",
        "Fare imleci uygulama simgelerinin üzerinden geçerken oynatılan tepki stili.",
        &["Yükselme", "Dalga", "Parlama", "Büyüme"],
        T::SetDockHoverStyle,
        hov_idx,
    );

    y = ctx.draw_toggle_row(
        y,
        "teams-presence",
        "Microsoft Teams Durum İşaretleri",
        "Teams simgesi üzerinde çevrimiçi/toplantıda rengi ve okunmamış bildirim sayacı gösterir.",
        ctx.state.pref_value(PrefToggleId::TeamsPresence),
        T::TogglePref(PrefToggleId::TeamsPresence),
        true,
    );

    y = ctx.draw_toggle_row(
        y,
        "hide-native-taskbar",
        "Windows Görev Çubuğunu Gizle",
        "Aurora çalışırken yerel Windows görev çubuğunu güvenle gizler; kapanınca geri açar.",
        ctx.state.pref_value(PrefToggleId::HideNativeTaskbar),
        T::TogglePref(PrefToggleId::HideNativeTaskbar),
        true,
    );

    draw_dock_pinned_folders_section(ctx, y)
}

fn draw_appbar_workarea_status_note(ctx: &mut PageCtx<'_, '_>, y: f32, reserve_on: bool) -> f32 {
    let x = ctx.content_x();
    let w = ctx.content_w();
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let always_visible = ctx.state.prefs.effective_dock_mode() == "AlwaysVisible";

    let (accent, icon, message) = if reserve_on && always_visible {
        (
            ctx.theme.state_success,
            IconKind::Check,
            "Aktif · Açıkken WhatsApp, tarayıcı vb. tam ekran pencereler Dock'un tam üstünde durur.",
        )
    } else if reserve_on {
        (
            ctx.theme.state_warning,
            IconKind::Bolt,
            "Kısmi · Çalışma alanı açık ama Otomatik Gizle/Kaçın modunda pencereler tüm ekranı kullanır.",
        )
    } else {
        (
            ctx.theme.state_warning,
            IconKind::Bell,
            "Kapalı (Uyarı) · WhatsApp ve tarayıcı gibi tam ekran pencereler Dock arkasına girip örtüşebilir!",
        )
    };

    let banner = RectF::new(x, y + 2.0, w, 30.0);
    ctx.painter.fill_rounded_rect(
        banner,
        8.0,
        accent.with_alpha(if is_light { 0.14 } else { 0.16 }),
    );
    ctx.painter
        .stroke_rounded_rect(banner, 8.0, accent.with_alpha(0.65), 1.0, false);
    ctx.painter
        .draw_icon(icon, banner.x + 15.0, banner.center_y(), 12.0, accent);
    let text_primary = ctx.theme.text_primary;
    draw_single_text(
        ctx,
        message,
        RectF::new(banner.x + 28.0, banner.y, banner.w - 38.0, banner.h),
        TypeRole::Caption,
        text_primary,
        TextAlign::Left,
    );

    let bottom = banner.bottom() + 8.0;
    ctx.painter
        .draw_hairline_divider(x, bottom, x + w, bottom, ctx.theme, ctx.dpi_scale);
    bottom
}

/// Sub-tab 3: **Fare ve Hareketler**
pub(crate) fn render_dock_mouse_tab(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    use StudioHitTarget as T;
    let mut y = ctx.draw_kicker(
        start_y,
        "Boş Dock Alanı ve Uygulama Simgesi Fare Kısayolları",
    );

    let dbl_idx = idx_of(
        ctx.state.prefs.effective_empty_dblclick_action(),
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
    y = draw_pills_for(
        ctx,
        y,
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
    );

    let mid_idx = idx_of(
        ctx.state.prefs.effective_empty_midclick_action(),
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
    y = draw_pills_for(
        ctx,
        y,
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
    );

    let wheel_idx = idx_of(
        ctx.state.prefs.effective_empty_wheel_action(),
        &["volume", "brightness", "desktop", "media", "none"],
        0,
    );
    y = draw_pills_for(
        ctx,
        y,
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
    );

    let app_mid_idx = idx_of(
        ctx.state.prefs.effective_app_midclick_action(),
        &["new-window", "close-window", "toggle-minimize", "none"],
        0,
    );
    y = draw_pills_for(
        ctx,
        y,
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
    );

    y = ctx.draw_kicker(y + 10.0, "Hızlı Tekerlek ve Ses Hareketleri");

    y = ctx.draw_toggle_row(
        y,
        "dock-scrub-enabled",
        "Widget Tekerlek Hareketleri",
        "Ses, parlaklık ve medya widget'larının üzerinde fare tekerleğiyle anında ayar yapın.",
        ctx.state.pref_value(PrefToggleId::DockScrubGestures),
        T::TogglePref(PrefToggleId::DockScrubGestures),
        true,
    );

    ctx.draw_toggle_row(
        y,
        "per-app-audio",
        "Uygulama Bazlı Ses Kontrolü",
        "Ses çıkaran uygulama simgelerinde canlı ses göstergesi ve tek tıkla susturma sunar.",
        ctx.state.pref_value(PrefToggleId::PerAppAudio),
        T::TogglePref(PrefToggleId::PerAppAudio),
        false,
    )
}
