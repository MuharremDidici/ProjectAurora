//! **Overview** and **System, Recovery & Verified Auto-Updater** Studio pages.

use aurora_core::Color;
use aurora_design::{DockStyleSpec, InteractionState, IslandStyleSpec, TypeRole};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};
use aurora_storage::GlassGuardStatus;

use crate::action_ids::{PrefToggleId, StudioHitTarget};
use crate::hsv::WcagBadgeSummary;
use crate::model::{StudioSection, StudioUpdatePhase};
pub use crate::pages::onboarding_page::render_onboarding_page;
use crate::pages::preview_stage::render_live_preview_stage;
use crate::pages::rows::PageCtx;
use crate::studio_palette::{
    draw_atelier_selected_card, draw_elevated_card, draw_icon_medallion, draw_status_pill,
    MedallionHue, StudioRadii,
};

fn glass_guard_label(status: GlassGuardStatus) -> &'static str {
    match status {
        GlassGuardStatus::Verified => "Doğrulandı (20 sn)",
        GlassGuardStatus::TrialActive => "Deneme Aktif",
        GlassGuardStatus::OpaqueFallback => "Opak Güvenli Mod",
        GlassGuardStatus::Untested => "Test Bekliyor",
    }
}

fn txt(ctx: &mut PageCtx<'_, '_>, r: RectF, text: &str, role: TypeRole, color: Color) {
    ctx.painter.draw_text_role(
        text,
        r,
        role,
        color,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
}

/// Renders the **Overview** landing page as a calm flagship Atelier Home with Hero Preview Stage,
/// 4 semantic-tinted KPI tiles, and a 2x2 quick-access card grid.
pub fn render_overview_page(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    let pal = ctx.palette();
    let mut y = ctx.draw_page_header(
        start_y,
        "Aurora Stüdyo Genel Bakış",
        "Saf GPU masaüstü kabuğu durumu, aktif tasarım profili ve hızlı erişim",
        false,
    );
    y = render_live_preview_stage(ctx, y, 156.0);

    let wcag = WcagBadgeSummary::from_theme(ctx.theme);
    let dock_spec = DockStyleSpec::by_id(&ctx.state.prefs.shell_architecture);
    let isl_spec = IslandStyleSpec::by_id(&ctx.state.prefs.island_style);
    let kpis = [
        (
            "Aktif Tema",
            ctx.theme.display_name.as_str(),
            wcag.compact_badge_text(),
            IconKind::Palette,
            MedallionHue::Violet,
        ),
        (
            "Kabuk & Ada",
            dock_spec.display_name,
            isl_spec.display_name.to_string(),
            IconKind::Grid,
            MedallionHue::Sky,
        ),
        (
            "Widget Motoru",
            "66 Dock + 23 Masaüstü",
            format!("{} aktif çip", ctx.state.enabled_dock_widgets.len()),
            IconKind::Activity,
            MedallionHue::Emerald,
        ),
        (
            "GlassCrashGuard",
            glass_guard_label(ctx.state.glass_guard_status),
            "Kapalıyken 0 MB".into(),
            IconKind::Lock,
            MedallionHue::Amber,
        ),
    ];
    let cols = if ctx.content_w() >= 640.0 { 4 } else { 2 };
    let (gap, kh) = (10.0_f32, 84.0_f32);
    let kw = (ctx.content_w() - gap * (cols as f32 - 1.0)) / cols as f32;
    for (i, (kicker, val, sub, icon, hue)) in kpis.iter().enumerate() {
        let rx = ctx.content_x() + (i % cols) as f32 * (kw + gap);
        let ry = y + (i / cols) as f32 * (kh + gap);
        let r = RectF::new(rx, ry, kw, kh);
        draw_elevated_card(ctx.painter, r, StudioRadii::NESTED_CARD, &pal, false);
        if !pal.is_high_contrast {
            let clipped = ctx.painter.push_rounded_clip(r, StudioRadii::NESTED_CARD);
            let tint = hue.resolve(&pal);
            ctx.painter.fill_radial_glow(
                r.x + 24.0,
                r.y + 18.0,
                (r.w * 0.52).max(70.0),
                60.0,
                tint.with_alpha(if pal.is_light { 0.055 } else { 0.075 }),
            );
            if clipped {
                ctx.painter.pop_rounded_clip();
            }
        }
        draw_icon_medallion(
            ctx.painter,
            r.x + 27.0,
            r.y + 26.0,
            26.0,
            *icon,
            *hue,
            true,
            &pal,
        );
        txt(
            ctx,
            RectF::new(r.x + 48.0, r.y + 18.0, (r.w - 58.0).max(60.0), 16.0),
            kicker,
            TypeRole::SectionKicker,
            pal.text_secondary,
        );
        let (tx, tw) = (r.x + 14.0, r.w - 28.0);
        txt(
            ctx,
            RectF::new(tx, r.y + 44.0, tw, 18.0),
            val,
            TypeRole::RowTitle,
            pal.text_primary,
        );
        txt(
            ctx,
            RectF::new(tx, r.y + 62.0, tw, 15.0),
            sub,
            TypeRole::ControlNumeric,
            pal.text_secondary,
        );
    }

    y += kpis.len().div_ceil(cols) as f32 * (kh + gap) + 14.0;
    y = ctx.draw_kicker(y, "Hızlı Geçiş");

    let jumps = [
        (
            "Tasarım Stüdyosu",
            "25 küratörlü tema, 5 donanım materyali, HSV ve canlı WCAG rozeti.",
            IconKind::Palette,
            MedallionHue::Violet,
            StudioSection::ThemesAndOptics,
            true,
        ),
        (
            "Dock ve Kabuk",
            "21 mimari, bölme düzeni, AppBar çalışma alanı ve DWM önizlemeleri.",
            IconKind::Grid,
            MedallionHue::Sky,
            StudioSection::DockAndShell,
            false,
        ),
        (
            "Widget Galerisi",
            "66 Dock + 23 masaüstü kartı, stil seçiciler ve 6 çakışmasız ön ayar.",
            IconKind::Sparkles,
            MedallionHue::Emerald,
            StudioSection::WidgetsGallery,
            false,
        ),
        (
            "Sistem ve Kurtarma",
            "Self-Heal tanılama, yedekleme, Watchdog ve doğrulanmış güncellemeler.",
            IconKind::Refresh,
            MedallionHue::Amber,
            StudioSection::SystemAndRecovery,
            false,
        ),
    ];
    let jcols = if ctx.content_w() >= 600.0 { 2 } else { 1 };
    let (jgap, jh) = (10.0_f32, 74.0_f32);
    let jw = (ctx.content_w() - jgap * (jcols as f32 - 1.0)) / jcols as f32;
    for (i, &(title, desc, icon, hue, sec, featured)) in jumps.iter().enumerate() {
        let rx = ctx.content_x() + (i % jcols) as f32 * (jw + jgap);
        let ry = y + (i / jcols) as f32 * (jh + jgap);
        let r = RectF::new(rx, ry, jw, jh);
        let target = StudioHitTarget::SelectSection(sec);
        let st = ctx.interaction(target, false);
        if featured {
            draw_atelier_selected_card(ctx.painter, r, StudioRadii::NESTED_CARD, &pal, true);
        } else {
            draw_elevated_card(ctx.painter, r, StudioRadii::NESTED_CARD, &pal, false);
        }
        if st == InteractionState::Hover {
            ctx.painter.stroke_rounded_rect(
                r,
                StudioRadii::NESTED_CARD,
                pal.outline_strong,
                1.1,
                false,
            );
        }
        if st == InteractionState::FocusVisible {
            ctx.painter
                .draw_focus_ring(r, StudioRadii::NESTED_CARD, ctx.theme);
        }
        draw_icon_medallion(
            ctx.painter,
            r.x + 29.0,
            r.center_y(),
            34.0,
            icon,
            hue,
            true,
            &pal,
        );
        let text_x = r.x + 56.0;
        let text_w = (r.w - 86.0).max(80.0);
        txt(
            ctx,
            RectF::new(text_x, r.y + 15.0, text_w, 18.0),
            title,
            TypeRole::RowTitle,
            pal.text_primary,
        );
        ctx.painter.draw_text_role(
            desc,
            RectF::new(text_x, r.y + 34.0, text_w, 30.0),
            TypeRole::Caption,
            pal.text_secondary,
            TextAlign::Left,
            false,
            true,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.painter.draw_icon(
            IconKind::ChevronRight,
            r.right() - 18.0,
            r.center_y(),
            13.0,
            if st == InteractionState::Hover {
                pal.text_primary
            } else {
                pal.text_secondary
            },
        );
        ctx.push_node(target, r, A11yRole::Button, title, Some(desc.into()), false);
    }
    y + jumps.len().div_ceil(jcols) as f32 * (jh + jgap) + 18.0
}

/// Renders the **System, Recovery & Verified Auto-Updater** page.
pub fn render_system_and_recovery_page(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    let mut y = ctx.draw_page_header(
        start_y,
        "Sistem, Kurtarma ve Güncellemeler",
        "3 katmanlı Watchdog kurtarma, GlassCrashGuard koruması ve SHA-256 + WinVerifyTrust güncelleyici",
        false,
    );
    y = render_update_banner(ctx, y, glass_guard_label(ctx.state.glass_guard_status));
    y = ctx.draw_kicker(y, "Sağlık, Yedekleme ve Kurtarma Protokolü (ADR-011)");

    let action_rows = [
        ("sys-self-heal", "Otomatik Onarım ve Tanılama (Self-Heal)", "AppBar rezervasyonu, tray proxy Z-sırası ve GPU bağlamını anında doğrular.", "Onarımı Başlat", true, StudioHitTarget::RunSelfHeal),
        ("sys-backup", "Ayarları Yedekle (Arındırılmış JSON)", "API anahtarları ve DPAPI gizleri hariç tüm tema, kabuk ve widget ayarlarını dışa aktarır.", "Yedek Dışa Aktar", false, StudioHitTarget::ExportBackup),
        ("sys-backup-import", "Yedekten Geri Yükle (Güvenlik Filtreli)", "Komut enjeksiyonu, UNC yolları ve manifest URL değişikliklerini otomatik engeller.", "Yedek İçe Aktar", false, StudioHitTarget::ImportBackup),
        ("sys-restore-taskbar", "Windows Görev Çubuğunu Hemen Geri Yükle", "Shell_TrayWnd görünürlüğünü ve ABM_SETSTATE bayraklarını anında eski haline döndürür.", "Görev Çubuğunu Aç", false, StudioHitTarget::RestoreTaskbar),
        ("sys-safe-mode", "Güvenli Modda Yeniden Başlat (--safe-mode)", "StartupCrashSentinel 3 başarısız açılışta otomatik etkinleşir; buradan manuel tetiklenir.", "Güvenli Mod", false, StudioHitTarget::LaunchSafeMode),
        ("sys-glass-guard", "GlassCrashGuard Denemesini Sıfırla", "Sürücü güncellemesi sonrası canlı WinRT HostBackdropBrush 20 sn testini yeniden başlatır.", "Korumayı Sıfırla", false, StudioHitTarget::ResetGlassGuard),
    ];
    let eco_desc =
        "Pil tasarrufunda yay hızını 60 Hz'e sınırlar ve yavaş arka plan yoklayıcılarını duraklatır.";
    let auto_desc =
        "Yalnızca HTTPS GitHub izin listesi, SemVer, SHA-256 ve WinVerifyTrust onaylı sürümler.";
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
        _ => "Güncelleme Denetle".to_string(),
    };
    let install_desc = "SHA-256 ve WinVerifyTrust doğrulamalı paketi indirip kurulumu başlatır.";
    let has_install = matches!(&phase, StudioUpdatePhase::UpdateAvailable { .. });

    let (inset, pad_v) = (16.0_f32, 8.0_f32);
    let mut body_h: f32 = action_rows
        .iter()
        .map(|r| ctx.setting_row_height(r.2, 50.0, inset))
        .sum();
    body_h += ctx.setting_row_height(eco_desc, 54.0, inset)
        + ctx.setting_row_height(auto_desc, 54.0, inset)
        + ctx.setting_row_height(updater_desc, 50.0, inset)
        + if has_install {
            ctx.setting_row_height(install_desc, 50.0, inset)
        } else {
            0.0
        };
    let card = RectF::new(ctx.content_x(), y, ctx.content_w(), pad_v * 2.0 + body_h);
    ctx.draw_grouped_card_bg(card);

    let end_y = ctx.with_inset(inset, |c| {
        let mut ry = y + pad_v;
        for &(id, title, desc, btn, primary, target) in &action_rows {
            ry = c.draw_action_row(ry, id, title, desc, btn, primary, target, true);
        }
        let eco = c.state.pref_value(PrefToggleId::EcoLowBattery);
        ry = c.draw_toggle_row(
            ry,
            "sys-eco",
            "Düşük Pilde Otomatik Eco Modu (60 Hz Sınırı)",
            eco_desc,
            eco,
            StudioHitTarget::TogglePref(PrefToggleId::EcoLowBattery),
            true,
        );
        let auto_u = c.state.pref_value(PrefToggleId::AutoCheckUpdates);
        ry = c.draw_toggle_row(
            ry,
            "sys-auto-update",
            "Doğrulanmış Otomatik Güncelleme Denetimi",
            auto_desc,
            auto_u,
            StudioHitTarget::TogglePref(PrefToggleId::AutoCheckUpdates),
            true,
        );
        ry = c.draw_action_row(
            ry,
            "sys-updater",
            "Güncellemeleri Şimdi Denetle",
            updater_desc,
            &updater_btn,
            false,
            StudioHitTarget::CheckUpdates,
            has_install,
        );
        if let StudioUpdatePhase::UpdateAvailable { manifest, .. } = &phase {
            let title = format!("Yeni Sürüm Hazır: v{}", manifest.version);
            ry = c.draw_action_row(
                ry,
                "sys-updater-install",
                &title,
                install_desc,
                "İndir ve Kur",
                true,
                StudioHitTarget::InstallUpdate,
                false,
            );
        }
        ry + pad_v
    });
    end_y + 18.0
}

fn draw_banner_button(
    ctx: &mut PageCtx<'_, '_>,
    rect: RectF,
    label: &str,
    is_primary: bool,
    target: StudioHitTarget,
) {
    let pal = ctx.palette();
    let rad = rect.h * 0.5;
    let st = ctx.interaction(target, false);
    let (fill, border, bw, ink) = if is_primary {
        let base = match st {
            InteractionState::Hover => pal.primary.lerp(pal.text_primary, 0.08),
            InteractionState::Pressed => pal.primary.lerp(pal.text_primary, 0.14),
            _ => pal.primary,
        };
        let hc_bw = if pal.is_high_contrast { 1.5 } else { 0.0 };
        (base, pal.outline_strong, hc_bw, pal.on_primary)
    } else {
        let base = match st {
            InteractionState::Hover => pal.surface_card_inset.lerp(pal.text_primary, 0.05),
            InteractionState::Pressed => pal.surface_track,
            _ => pal
                .surface_card_inset
                .with_alpha(if pal.is_high_contrast { 1.0 } else { 0.58 }),
        };
        let bc = if st == InteractionState::Hover {
            pal.outline_strong
        } else {
            pal.outline_variant
        };
        let bw = if pal.is_high_contrast { 1.5 } else { 0.9 };
        (base, bc, bw, pal.text_primary)
    };
    ctx.painter.fill_rounded_rect(rect, rad, fill);
    if bw > 0.0 {
        ctx.painter
            .stroke_rounded_rect(rect, rad, border, bw, false);
    }
    if st == InteractionState::FocusVisible {
        ctx.painter.draw_focus_ring(rect, rad, ctx.theme);
    }
    ctx.painter.draw_text_role(
        label,
        rect,
        TypeRole::Control,
        ink,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.push_node(target, rect, A11yRole::Button, label, None, false);
}

fn render_update_banner(ctx: &mut PageCtx<'_, '_>, y: f32, glass_txt: &str) -> f32 {
    let pal = ctx.palette();
    let guard_ok = ctx.state.glass_guard_status != GlassGuardStatus::OpaqueFallback;
    let phase = ctx.state.update_phase.clone();
    let ver = ctx.state.preview.aurora_version.clone();
    let status_copy = ctx.state.preview.update_status_label.clone();

    let (banner_h, accent_border, pill_label, pill_icon, pill_ok, title) = match &phase {
        StudioUpdatePhase::Idle => (
            68.0,
            None,
            if guard_ok { "Korumalı" } else { "Opak Mod" }.to_string(),
            guard_ok.then_some(IconKind::Check),
            guard_ok,
            format!("Aurora {ver} · Cam Koruması: {glass_txt}"),
        ),
        StudioUpdatePhase::Checking => (
            68.0,
            Some(pal.primary.with_alpha(0.50)),
            "Denetleniyor".to_string(),
            Some(IconKind::Refresh),
            true,
            format!("Aurora {ver} · Cam Koruması: {glass_txt}"),
        ),
        StudioUpdatePhase::UpToDate { .. } | StudioUpdatePhase::ReadyToInstall { .. } => (
            68.0,
            Some(pal.success.with_alpha(0.52)),
            "Güncel".to_string(),
            Some(IconKind::Check),
            true,
            format!("Aurora {ver} · Cam Koruması: {glass_txt}"),
        ),
        StudioUpdatePhase::Downloading {
            manifest,
            progress_pct,
        } => (
            84.0,
            Some(pal.primary.with_alpha(0.58)),
            format!("%{progress_pct}"),
            None,
            true,
            format!(
                "Aurora v{} indiriliyor… · Cam Koruması: {glass_txt}",
                manifest.version
            ),
        ),
        StudioUpdatePhase::UpdateAvailable { manifest, .. } => (
            106.0,
            Some(pal.primary),
            "Yeni Sürüm".to_string(),
            Some(IconKind::Sparkles),
            true,
            format!("Yeni sürüm mevcut: v{} (Kurulu: {ver})", manifest.version),
        ),
        StudioUpdatePhase::Error { .. } => (
            96.0,
            Some(pal.warning),
            "Hata".to_string(),
            None,
            false,
            format!("Aurora {ver} · Güncelleme Denetimi Başarısız"),
        ),
    };

    let banner = RectF::new(ctx.content_x(), y, ctx.content_w(), banner_h);
    if accent_border.is_some() {
        draw_atelier_selected_card(ctx.painter, banner, StudioRadii::CARD_OUTER, &pal, true);
    } else {
        draw_elevated_card(ctx.painter, banner, StudioRadii::CARD_OUTER, &pal, false);
    }
    let (med_icon, med_hue) = match &phase {
        StudioUpdatePhase::Error { .. } => (IconKind::Bell, MedallionHue::Amber),
        StudioUpdatePhase::Checking | StudioUpdatePhase::Downloading { .. } => {
            (IconKind::Refresh, MedallionHue::Sky)
        }
        StudioUpdatePhase::UpdateAvailable { .. } => (IconKind::Sparkles, MedallionHue::Primary),
        _ if guard_ok => (IconKind::Check, MedallionHue::Emerald),
        _ => (IconKind::Bell, MedallionHue::Amber),
    };
    draw_icon_medallion(
        ctx.painter,
        banner.x + 32.0,
        banner.y + 33.0,
        30.0,
        med_icon,
        med_hue,
        true,
        &pal,
    );
    let icon_pad = if pill_icon.is_some() { 34.0 } else { 24.0 };
    let pill_w = (pill_label.chars().count() as f32 * 6.4 + icon_pad).clamp(74.0, 140.0);
    let pill_r = RectF::new(
        banner.right() - pill_w - 16.0,
        banner.y + 13.0,
        pill_w,
        22.0,
    );
    draw_status_pill(
        ctx.painter,
        pill_r,
        &pill_label,
        pill_icon,
        pill_ok,
        &pal,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    let title_x = banner.x + 56.0;
    let title_w = (pill_r.x - title_x - 12.0).max(160.0);
    txt(
        ctx,
        RectF::new(title_x, banner.y + 14.0, title_w, 20.0),
        &title,
        TypeRole::RowTitle,
        pal.text_primary,
    );

    match &phase {
        StudioUpdatePhase::UpdateAvailable {
            checked_at_hhmm, ..
        } => {
            let sub = format!(
                "SHA-256 & WinVerifyTrust doğrulamalı kurulum hazır · Denetim {checked_at_hhmm}"
            );
            txt(
                ctx,
                RectF::new(title_x, banner.y + 36.0, banner.w - 72.0, 18.0),
                &sub,
                TypeRole::Caption,
                pal.text_secondary,
            );
            let install_btn = RectF::new(title_x, banner.y + 62.0, 136.0, 30.0);
            let notes_btn = RectF::new(install_btn.right() + 10.0, banner.y + 62.0, 128.0, 30.0);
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
            txt(
                ctx,
                RectF::new(title_x, banner.y + 36.0, banner.w - 72.0, 18.0),
                &status_copy,
                TypeRole::Caption,
                pal.text_secondary,
            );
            let track = RectF::new(title_x, banner.y + 62.0, (banner.w - 74.0).max(80.0), 6.0);
            ctx.painter.fill_rounded_rect(track, 3.0, pal.surface_track);
            let frac = f32::from((*progress_pct).min(100)) / 100.0;
            let fill_w = (track.w * frac).max(if *progress_pct > 0 { 6.0 } else { 0.0 });
            if fill_w > 0.0 {
                ctx.painter.fill_rounded_rect(
                    RectF::new(track.x, track.y, fill_w, track.h),
                    3.0,
                    pal.primary,
                );
            }
        }
        StudioUpdatePhase::Error { message, .. } => {
            let open_btn = RectF::new(banner.right() - 140.0, banner.y + 46.0, 124.0, 30.0);
            let msg_w = (open_btn.x - title_x - 12.0).max(160.0);
            let msg_r = RectF::new(title_x, banner.y + 39.0, msg_w, 42.0);
            ctx.painter.draw_text_role(
                message,
                msg_r,
                TypeRole::Caption,
                pal.text_secondary,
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
            txt(
                ctx,
                RectF::new(title_x, banner.y + 38.0, banner.w - 72.0, 18.0),
                &status_copy,
                TypeRole::Caption,
                pal.text_secondary,
            );
        }
    }
    banner.bottom() + 14.0
}
