//! **Overview** and **System, Recovery & Verified Auto-Updater** Studio pages.

use aurora_core::ColorMode;
use aurora_design::{DockStyleSpec, IslandStyleSpec, TypeRole};
use aurora_render::{RectF, TextAlign};
use aurora_storage::GlassGuardStatus;

use crate::action_ids::{PrefToggleId, StudioHitTarget};
use crate::hsv::WcagBadgeSummary;
use crate::model::StudioSection;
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
        "17 küratörlü tema, 5 donanım materyali, bulanıklık ve canlı WCAG AAA rozeti.",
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

    let banner = RectF::new(ctx.content_x(), y, ctx.content_w(), 58.0);
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    ctx.painter.fill_rounded_rect(
        banner,
        10.0,
        if is_light {
            ctx.theme.surface_elevated
        } else {
            ctx.theme.surface2.with_alpha(0.76)
        },
    );
    let guard_ok = ctx.state.glass_guard_status != GlassGuardStatus::OpaqueFallback;
    let led_col = if guard_ok {
        ctx.theme.state_success
    } else {
        ctx.theme.state_warning
    };
    ctx.painter
        .stroke_rounded_rect(banner, 10.0, ctx.theme.border_subtle, 1.0, false);
    ctx.painter
        .fill_circle(banner.x + 18.0, banner.y + 20.0, 4.5, led_col);
    let guard_title = format!(
        "GlassCrashGuard: {:?} · Aurora {}",
        ctx.state.glass_guard_status, ctx.state.preview.aurora_version
    );
    ctx.painter.draw_text_role(
        &guard_title,
        RectF::new(banner.x + 32.0, banner.y + 10.0, banner.w - 48.0, 18.0),
        TypeRole::RowTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        &ctx.state.preview.update_status_label,
        RectF::new(banner.x + 32.0, banner.y + 30.0, banner.w - 48.0, 16.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    y = banner.bottom() + 14.0;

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
    y = ctx.draw_action_row(
        y,
        "sys-updater",
        "Güncellemeleri Şimdi Denetle",
        "Sıfır telemetri ile en son release-manifest.json sürümünü doğrular.",
        "Güncelleme Denetle",
        false,
        StudioHitTarget::CheckUpdates,
        false,
    );

    y + 18.0
}
