//! **Overview** and **System, Recovery & Verified Auto-Updater** Studio pages.

use aurora_core::ColorMode;
use aurora_design::{DockStyleSpec, IslandStyleSpec, TypeRole};
use aurora_render::{A11yRole, RectF, TextAlign};
use aurora_storage::GlassGuardStatus;

use crate::action_ids::{PrefToggleId, StudioHitTarget};
use crate::hsv::WcagBadgeSummary;
use crate::model::{StudioSection, StudioUpdatePhase};
pub use crate::pages::onboarding_page::render_onboarding_page;
use crate::pages::preview_stage::render_live_preview_stage;
use crate::pages::rows::PageCtx;

/// Renders the **Overview** landing page with Live Preview Stage, 4 crisp telemetry KPIs,
/// and direct quick-jump hairline rows.
pub fn render_overview_page(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    let mut y = ctx.draw_page_header(
        start_y,
        "Aurora Stüdyo Genel Bakış",
        "Saf GPU masaüstü kabuğu durumu, aktif tasarım profili ve hızlı erişim",
        false,
    );

    y = render_live_preview_stage(ctx, y, 152.0);

    let wcag = WcagBadgeSummary::from_theme(ctx.theme);
    let dock_spec = DockStyleSpec::by_id(&ctx.state.prefs.shell_architecture);
    let isl_spec = IslandStyleSpec::by_id(&ctx.state.prefs.island_style);
    let glass_txt = match ctx.state.glass_guard_status {
        GlassGuardStatus::Verified => "Doğrulandı (20 sn)",
        GlassGuardStatus::TrialActive => "Deneme Aktif",
        GlassGuardStatus::OpaqueFallback => "Opak Güvenli Mod",
        GlassGuardStatus::Untested => "Test Bekliyor",
    };

    let kpis = [
        (
            "Aktif Tema",
            ctx.theme.display_name.as_str(),
            wcag.compact_badge_text(),
        ),
        (
            "Kabuk & Ada",
            dock_spec.display_name,
            isl_spec.display_name.to_string(),
        ),
        (
            "Widget Motoru",
            "66 Dock + 23 Masaüstü",
            format!("{} aktif çip", ctx.state.enabled_dock_widgets.len()),
        ),
        ("GlassCrashGuard", glass_txt, "Kapalıyken 0 MB".into()),
    ];
    let cols = if ctx.content_w() >= 640.0 { 4 } else { 2 };
    let gap = 10.0_f32;
    let kw = (ctx.content_w() - gap * (cols as f32 - 1.0)) / cols as f32;
    let kh = 68.0_f32;
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    for (i, (kicker, val, sub)) in kpis.iter().enumerate() {
        let col = i % cols;
        let row = i / cols;
        let r = RectF::new(
            ctx.content_x() + col as f32 * (kw + gap),
            y + row as f32 * (kh + gap),
            kw,
            kh,
        );
        ctx.painter.fill_rounded_rect(
            r,
            10.0,
            if is_light {
                ctx.theme.surface_elevated
            } else {
                ctx.theme.surface2.with_alpha(0.70)
            },
        );
        ctx.painter
            .stroke_rounded_rect(r, 10.0, ctx.theme.border_subtle, 1.0, false);
        ctx.painter.draw_text_role(
            kicker,
            RectF::new(r.x + 12.0, r.y + 8.0, r.w - 24.0, 14.0),
            TypeRole::SectionKicker,
            ctx.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.painter.draw_text_role(
            val,
            RectF::new(r.x + 12.0, r.y + 24.0, r.w - 24.0, 18.0),
            TypeRole::RowTitle,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.painter.draw_text_role(
            sub,
            RectF::new(r.x + 12.0, r.y + 44.0, r.w - 24.0, 15.0),
            TypeRole::ControlNumeric,
            ctx.theme.accent_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    }

    y += kpis.len().div_ceil(cols) as f32 * (kh + gap) + 10.0;
    y = ctx.draw_kicker(y, "Hızlı Geçiş");

    y = ctx.draw_action_row(
        y,
        "overview-themes",
        "Temalar, 2B HSV ve Optik Materyal Stüdyosu",
        "25 küratörlü tema, 5 donanım materyali, bulanıklık ve canlı WCAG AAA rozeti.",
        "Stüdyoyu Aç",
        true,
        StudioHitTarget::SelectSection(StudioSection::ThemesAndOptics),
        true,
    );
    y = ctx.draw_action_row(
        y,
        "overview-dock",
        "Dock ve 21 Kabuk Mimarisi",
        "Yatay/dikey kenar, yoğunluk, AppBar çalışma alanı ve DWM pencere önizlemeleri.",
        "Yapılandır",
        false,
        StudioHitTarget::SelectSection(StudioSection::DockAndShell),
        true,
    );
    y = ctx.draw_action_row(
        y,
        "overview-widgets",
        "66 Dock ve 23 Masaüstü Widget Galerisi",
        "9 AI kotası, 5 pro medya stili, sistem kokpiti, dünya saatleri ve 6 çakışmasız ön ayar.",
        "Galeriyi Aç",
        false,
        StudioHitTarget::SelectSection(StudioSection::WidgetsGallery),
        true,
    );
    y = ctx.draw_action_row(
        y,
        "overview-recovery",
        "Sistem, Kurtarma ve Doğrulanmış Güncellemeler",
        "Self-Heal tanılama, yedekleme, GlassCrashGuard ve acil görev çubuğu kurtarma.",
        "Kontrol Et",
        false,
        StudioHitTarget::SelectSection(StudioSection::SystemAndRecovery),
        false,
    );
    y + 18.0
}

/// Renders the **System, Recovery & Verified Auto-Updater** page.
pub fn render_system_and_recovery_page(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    let mut y = ctx.draw_page_header(
        start_y,
        "Sistem, Kurtarma ve Güncellemeler",
        "3 katmanlı Watchdog kurtarma, GlassCrashGuard koruması ve SHA-256 + WinVerifyTrust güncelleyici",
        false,
    );

    let glass_txt = match ctx.state.glass_guard_status {
        GlassGuardStatus::Verified => "Doğrulandı (20 sn)",
        GlassGuardStatus::TrialActive => "Deneme Aktif",
        GlassGuardStatus::OpaqueFallback => "Opak Güvenli Mod",
        GlassGuardStatus::Untested => "Test Bekliyor",
    };

    y = render_update_banner(ctx, y, glass_txt);

    y = ctx.draw_kicker(y, "Sağlık, Yedekleme ve Kurtarma Protokolü (ADR-011)");

    y = ctx.draw_action_row(
        y,
        "sys-self-heal",
        "Otomatik Onarım ve Tanılama (Self-Heal)",
        "AppBar rezervasyonu, tray proxy Z-sırası ve GPU bağlamını anında doğrular.",
        "Onarımı Başlat",
        true,
        StudioHitTarget::RunSelfHeal,
        true,
    );
    y = ctx.draw_action_row(
        y,
        "sys-backup",
        "Ayarları Yedekle (Arındırılmış JSON)",
        "API anahtarları ve DPAPI gizleri hariç tüm tema, kabuk ve widget ayarlarını dışa aktarır.",
        "Yedek Dışa Aktar",
        false,
        StudioHitTarget::ExportBackup,
        true,
    );
    y = ctx.draw_action_row(
        y,
        "sys-backup-import",
        "Yedekten Geri Yükle (Güvenlik Filtreli)",
        "Komut enjeksiyonu, UNC yolları ve manifest URL değişikliklerini otomatik engeller.",
        "Yedek İçe Aktar",
        false,
        StudioHitTarget::ImportBackup,
        true,
    );
    y = ctx.draw_action_row(
        y,
        "sys-restore-taskbar",
        "Windows Görev Çubuğunu Hemen Geri Yükle",
        "Shell_TrayWnd görünürlüğünü ve ABM_SETSTATE bayraklarını anında eski haline döndürür.",
        "Görev Çubuğunu Aç",
        false,
        StudioHitTarget::RestoreTaskbar,
        true,
    );
    y = ctx.draw_action_row(
        y,
        "sys-safe-mode",
        "Güvenli Modda Yeniden Başlat (--safe-mode)",
        "StartupCrashSentinel 3 başarısız açılışta otomatik etkinleşir; buradan manuel tetiklenir.",
        "Güvenli Mod",
        false,
        StudioHitTarget::LaunchSafeMode,
        true,
    );
    y = ctx.draw_action_row(
        y,
        "sys-glass-guard",
        "GlassCrashGuard Denemesini Sıfırla",
        "Sürücü güncellemesi sonrası canlı WinRT HostBackdropBrush 20 sn testini yeniden başlatır.",
        "Korumayı Sıfırla",
        false,
        StudioHitTarget::ResetGlassGuard,
        true,
    );
    y = ctx.draw_toggle_row(
        y,
        "sys-eco",
        "Düşük Pilde Otomatik Eco Modu (60 Hz Sınırı)",
        "Pil tasarrufunda yay hızını 60 Hz'e sınırlar ve yavaş arka plan yoklayıcılarını duraklatır.",
        ctx.state.pref_value(PrefToggleId::EcoLowBattery),
        StudioHitTarget::TogglePref(PrefToggleId::EcoLowBattery),
        true,
    );
    y = ctx.draw_toggle_row(
        y,
        "sys-auto-update",
        "Doğrulanmış Otomatik Güncelleme Denetimi",
        "Yalnızca HTTPS GitHub izin listesi, SemVer, SHA-256 ve WinVerifyTrust onaylı sürümler.",
        ctx.state.pref_value(PrefToggleId::AutoCheckUpdates),
        StudioHitTarget::TogglePref(PrefToggleId::AutoCheckUpdates),
        true,
    );
    let phase = ctx.state.update_phase.clone();
    let updater_desc = match &phase {
        StudioUpdatePhase::Idle => {
            "Sıfır telemetri ile en son release-manifest.json sürümünü doğrular."
        }
        _ => ctx.state.preview.update_status_label.as_str(),
    };
    let updater_btn = match &phase {
        StudioUpdatePhase::Checking => "Denetleniyor…".to_string(),
        StudioUpdatePhase::Downloading { progress_pct, .. } => {
            format!("İndiriliyor %{progress_pct}")
        }
        StudioUpdatePhase::UpToDate { .. } | StudioUpdatePhase::Error { .. } => {
            "Tekrar Denetle".to_string()
        }
        StudioUpdatePhase::Idle
        | StudioUpdatePhase::UpdateAvailable { .. }
        | StudioUpdatePhase::ReadyToInstall { .. } => "Güncelleme Denetle".to_string(),
    };
    let has_inline_install = matches!(&phase, StudioUpdatePhase::UpdateAvailable { .. });
    y = ctx.draw_action_row(
        y,
        "sys-updater",
        "Güncellemeleri Şimdi Denetle",
        updater_desc,
        &updater_btn,
        false,
        StudioHitTarget::CheckUpdates,
        has_inline_install,
    );
    if let StudioUpdatePhase::UpdateAvailable { manifest, .. } = phase {
        let title = format!("Yeni Sürüm Hazır: v{}", manifest.version);
        y = ctx.draw_action_row(
            y,
            "sys-updater-install",
            &title,
            "SHA-256 ve WinVerifyTrust doğrulamalı paketi indirip kurulumu başlatır.",
            "İndir ve Kur",
            true,
            StudioHitTarget::InstallUpdate,
            false,
        );
    }

    y + 18.0
}

fn draw_banner_button(
    ctx: &mut PageCtx<'_, '_>,
    rect: RectF,
    label: &str,
    is_primary: bool,
    target: StudioHitTarget,
) {
    let st = ctx.interaction(target, false);
    let style = ctx
        .painter
        .draw_interaction_frame(rect, 7.0, st, is_primary, ctx.theme);
    ctx.painter.draw_text_role(
        label,
        rect,
        TypeRole::Control,
        style.ink,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.push_node(target, rect, A11yRole::Button, label, None, false);
}

fn render_update_banner(ctx: &mut PageCtx<'_, '_>, y: f32, glass_txt: &str) -> f32 {
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let base_fill = if is_light {
        ctx.theme.surface_elevated
    } else {
        ctx.theme.surface2.with_alpha(0.76)
    };
    let guard_ok = ctx.state.glass_guard_status != GlassGuardStatus::OpaqueFallback;
    let phase = ctx.state.update_phase.clone();
    let ver = ctx.state.preview.aurora_version.clone();
    let status_copy = ctx.state.preview.update_status_label.clone();

    let (banner_h, fill, border, led_col, title) = match &phase {
        StudioUpdatePhase::Idle => (
            60.0,
            base_fill,
            ctx.theme.border_subtle,
            if guard_ok {
                ctx.theme.state_success
            } else {
                ctx.theme.state_warning
            },
            format!("Aurora {ver} · Cam Koruması: {glass_txt}"),
        ),
        StudioUpdatePhase::Checking => (
            60.0,
            base_fill,
            ctx.theme.accent_primary.with_alpha(0.50),
            ctx.theme.accent_primary,
            format!("Aurora {ver} · Cam Koruması: {glass_txt}"),
        ),
        StudioUpdatePhase::UpToDate { .. } | StudioUpdatePhase::ReadyToInstall { .. } => (
            60.0,
            base_fill,
            ctx.theme.state_success.with_alpha(0.55),
            ctx.theme.state_success,
            format!("Aurora {ver} · Cam Koruması: {glass_txt}"),
        ),
        StudioUpdatePhase::Downloading { manifest, .. } => (
            76.0,
            base_fill,
            ctx.theme.accent_primary.with_alpha(0.60),
            ctx.theme.accent_primary,
            format!(
                "Aurora v{} indiriliyor… · Cam Koruması: {glass_txt}",
                manifest.version
            ),
        ),
        StudioUpdatePhase::UpdateAvailable { manifest, .. } => (
            98.0,
            ctx.theme.accent_soft,
            ctx.theme.accent_primary,
            ctx.theme.accent_primary,
            format!("Yeni sürüm mevcut: v{} (Kurulu: {ver})", manifest.version),
        ),
        StudioUpdatePhase::Error { .. } => (
            88.0,
            base_fill,
            ctx.theme.state_warning,
            ctx.theme.state_warning,
            format!("Aurora {ver} · Güncelleme Denetimi Başarısız"),
        ),
    };

    let banner = RectF::new(ctx.content_x(), y, ctx.content_w(), banner_h);
    ctx.painter.fill_rounded_rect(banner, 10.0, fill);
    ctx.painter
        .stroke_rounded_rect(banner, 10.0, border, 1.0, false);
    ctx.painter
        .fill_circle(banner.x + 18.0, banner.y + 20.0, 4.5, led_col);
    ctx.painter.draw_text_role(
        &title,
        RectF::new(banner.x + 32.0, banner.y + 10.0, banner.w - 48.0, 18.0),
        TypeRole::RowTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    match &phase {
        StudioUpdatePhase::UpdateAvailable {
            checked_at_hhmm, ..
        } => {
            let sub = format!(
                "SHA-256 & WinVerifyTrust doğrulamalı kurulum hazır · Denetim {checked_at_hhmm}"
            );
            ctx.painter.draw_text_role(
                &sub,
                RectF::new(banner.x + 32.0, banner.y + 30.0, banner.w - 48.0, 18.0),
                TypeRole::Caption,
                ctx.theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                ctx.text_cache,
            );
            let install_btn = RectF::new(banner.x + 32.0, banner.y + 56.0, 136.0, 28.0);
            let notes_btn = RectF::new(install_btn.right() + 10.0, banner.y + 56.0, 128.0, 28.0);
            draw_banner_button(
                ctx,
                install_btn,
                "İndir ve Kur",
                true,
                StudioHitTarget::InstallUpdate,
            );
            draw_banner_button(
                ctx,
                notes_btn,
                "Sürüm Notları",
                false,
                StudioHitTarget::OpenReleasePage,
            );
        }
        StudioUpdatePhase::Downloading { progress_pct, .. } => {
            ctx.painter.draw_text_role(
                &status_copy,
                RectF::new(banner.x + 32.0, banner.y + 30.0, banner.w - 48.0, 18.0),
                TypeRole::Caption,
                ctx.theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                ctx.text_cache,
            );
            let track = RectF::new(
                banner.x + 32.0,
                banner.y + 54.0,
                (banner.w - 52.0).max(80.0),
                6.0,
            );
            ctx.painter
                .fill_rounded_rect(track, 3.0, ctx.theme.control_rest);
            let frac = f32::from((*progress_pct).min(100)) / 100.0;
            let fill_w = (track.w * frac).max(if *progress_pct > 0 { 6.0 } else { 0.0 });
            if fill_w > 0.0 {
                ctx.painter.fill_rounded_rect(
                    RectF::new(track.x, track.y, fill_w, track.h),
                    3.0,
                    ctx.theme.accent_primary,
                );
            }
        }
        StudioUpdatePhase::Error { message, .. } => {
            let btn_w = 122.0;
            let open_btn = RectF::new(banner.right() - btn_w - 14.0, banner.y + 30.0, btn_w, 28.0);
            let msg_w = (open_btn.x - (banner.x + 32.0) - 12.0).max(160.0);
            ctx.painter.draw_text_role(
                message,
                RectF::new(banner.x + 32.0, banner.y + 32.0, msg_w, 42.0),
                TypeRole::Caption,
                ctx.theme.text_secondary,
                TextAlign::Left,
                false,
                true,
                ctx.dpi_scale,
                ctx.text_cache,
            );
            draw_banner_button(
                ctx,
                open_btn,
                "GitHub'da Aç",
                false,
                StudioHitTarget::OpenReleasePage,
            );
        }
        _ => {
            ctx.painter.draw_text_role(
                &status_copy,
                RectF::new(banner.x + 32.0, banner.y + 31.0, banner.w - 48.0, 18.0),
                TypeRole::Caption,
                ctx.theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                ctx.text_cache,
            );
        }
    }

    banner.bottom() + 14.0
}
