//! **6-Step First-Run Onboarding Wizard** page for Project Aurora v9.0 Settings Studio.

use aurora_core::ColorMode;
use aurora_design::{InteractionState, TypeRole};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::pages::preview_stage::render_live_preview_stage;
use crate::pages::rows::PageCtx;

const ONBOARDING_STEPS: [(&str, &str, &str); 6] = [
    (
        "1 · Aurora Crystal v9'a Hoş Geldiniz",
        "Sıfır WebView2 · Saf Direct2D 1.3 + WinRT Composition",
        "Project Aurora v9.0 tüm masaüstü yüzeylerini (Dock, Dynamic Island, 23 Masaüstü Widget'ı ve Stüdyo) tek bir GPU motorunda çalıştırır. Stüdyo kapatıldığında bellekte 0 MB yer kaplar.",
    ),
    (
        "2 · Tema Polaritesi ve Optik Materyal",
        "Tahoe Liquid Glass (Koyu) veya Porcelain Silk (Açık)",
        "Her yerleşik tema otomatik WCAG 2.1 AAA birincil (≥ 7.0:1) ve AA ikincil (≥ 4.5:1) kontrast garantisiyle doğrulanır. Başlık çubuğundan anında koyu/porselen geçişi yapabilirsiniz.",
    ),
    (
        "3 · 21 Kabuk Mimarisi ve 8 Ada Silueti",
        "Çalışma Alanı Fiziği ve Tam Ekran Video Uyumu",
        "Dock ve Dynamic Island mimarinizi seçin. AppBar çalışma alanı rezervasyonu tam ekran oyun ve videolarda pencere zıplaması olmadan akıllıca gizlenir.",
    ),
    (
        "4 · 66 Dock ve 23 Masaüstü Widget'ı",
        "Talep Bazlı Veri Düzlemi · Sıfır Boşta CPU",
        "Kapalı widget'lar hiçbir iş parçacığı veya zamanlayıcı oluşturmaz. 9 AI kotası, DDC/CI parlaklık, pil halkaları ve kokpit telemetri çipleri yalnızca etkinleştirildiğinde çalışır.",
    ),
    (
        "5 · OmniSearch, Pano Kasası ve Kısayollar",
        "Alt+Space / Win · Türkçe AltGr Korumalı Pencere Araçları",
        "OmniSearch AST hesap makinesi, döviz çevirici ve 300+ uygulamayı milisaniyeler içinde arar. Pano Kasası parola yöneticilerini otomatik dışlar; sıfır telemetri.",
    ),
    (
        "6 · 3 Katmanlı Görev Çubuğu Kurtarma Güvencesi",
        "Sıfır UAC (asInvoker) · Sıfır explorer.exe Müdahalesi",
        "Çıkışta, çökmede (<100 ms Watchdog) veya çevrimdışı --restore-taskbar / --safe-mode komutlarıyla Windows görev çubuğu her koşulda deterministik olarak geri yüklenir.",
    ),
];

/// Renders the **6-Step First-Run Onboarding Wizard** page.
pub fn render_onboarding_page(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    let step = usize::from(ctx.state.onboarding_step.min(5));
    let mut y = ctx.draw_page_header(
        start_y,
        "6 Adımlı Başlangıç Sihirbazı",
        "Project Aurora v9.0 kurulum rehberi · İstediğiniz zaman tekrar açabilirsiniz",
        false,
    );

    let gap = 8.0_f32;
    let sw = (ctx.content_w() - gap * 5.0) / 6.0;
    for i in 0..6 {
        let r = RectF::new(ctx.content_x() + i as f32 * (sw + gap), y, sw, 6.0);
        let fill = if i <= step {
            ctx.theme.accent_primary
        } else {
            ctx.theme.surface3
        };
        ctx.painter.fill_rounded_rect(r, 3.0, fill);
    }
    y += 18.0;

    y = render_live_preview_stage(ctx, y, 168.0);

    let (heading, kicker, body) = ONBOARDING_STEPS[step];
    let card = RectF::new(ctx.content_x(), y, ctx.content_w(), 156.0);
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    ctx.painter.fill_rounded_rect(
        card,
        12.0,
        if is_light {
            ctx.theme.surface_elevated
        } else {
            ctx.theme.surface2.with_alpha(0.76)
        },
    );
    ctx.painter
        .stroke_rounded_rect(card, 12.0, ctx.theme.border_subtle, 1.0, false);

    ctx.painter.draw_text_role(
        kicker,
        RectF::new(card.x + 20.0, card.y + 16.0, card.w - 40.0, 16.0),
        TypeRole::SectionKicker,
        ctx.theme.accent_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        heading,
        RectF::new(card.x + 20.0, card.y + 36.0, card.w - 40.0, 26.0),
        TypeRole::SectionTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        body,
        RectF::new(card.x + 20.0, card.y + 68.0, card.w - 40.0, 68.0),
        TypeRole::Body,
        ctx.theme.text_secondary,
        TextAlign::Left,
        false,
        true,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let fy = card.bottom() + 18.0;
    let prev_r = RectF::new(ctx.content_x(), fy, 112.0, 34.0);
    let prev_st = if step == 0 {
        InteractionState::Disabled
    } else {
        ctx.interaction(StudioHitTarget::OnboardingPrev, false)
    };
    let prev_style = ctx
        .painter
        .draw_interaction_frame(prev_r, 8.0, prev_st, false, ctx.theme);
    ctx.painter.draw_icon(
        IconKind::ChevronLeft,
        prev_r.x + 18.0,
        prev_r.center_y(),
        13.0,
        prev_style.ink,
    );
    ctx.painter.draw_text_role(
        "Önceki",
        RectF::new(prev_r.x + 24.0, prev_r.y, prev_r.w - 30.0, prev_r.h),
        TypeRole::Control,
        prev_style.ink,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    if step > 0 {
        ctx.push_node(
            StudioHitTarget::OnboardingPrev,
            prev_r,
            A11yRole::Button,
            "Önceki Adım",
            None,
            false,
        );
    }

    let step_txt = format!("Adım {} / 6", step + 1);
    ctx.painter.draw_text_role(
        &step_txt,
        RectF::new(ctx.content_x() + 120.0, fy, ctx.content_w() - 260.0, 34.0),
        TypeRole::ControlNumeric,
        ctx.theme.text_secondary,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let (next_target, next_label) = if step < 5 {
        (StudioHitTarget::OnboardingNext, "Devam Et")
    } else {
        (StudioHitTarget::OnboardingFinish, "Tamamla")
    };
    let next_r = RectF::new(ctx.content_x() + ctx.content_w() - 134.0, fy, 134.0, 34.0);
    let next_st = ctx.interaction(next_target, false);
    let next_style = ctx
        .painter
        .draw_interaction_frame(next_r, 8.0, next_st, true, ctx.theme);
    ctx.painter.draw_text_role(
        next_label,
        RectF::new(next_r.x + 8.0, next_r.y, next_r.w - 28.0, next_r.h),
        TypeRole::Control,
        next_style.ink,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_icon(
        if step < 5 {
            IconKind::ChevronRight
        } else {
            IconKind::Check
        },
        next_r.right() - 18.0,
        next_r.center_y(),
        13.0,
        next_style.ink,
    );
    ctx.push_node(
        next_target,
        next_r,
        A11yRole::Button,
        next_label,
        None,
        false,
    );

    fy + 52.0
}
