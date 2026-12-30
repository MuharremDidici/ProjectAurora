//! **6-Step First-Run Onboarding Wizard** page for Project Aurora v9.0 Settings Studio.

use aurora_design::{InteractionState, TypeRole};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::pages::preview_stage::render_live_preview_stage;
use crate::pages::rows::PageCtx;
use crate::studio_palette::{
    draw_atelier_selected_card, draw_icon_medallion, MedallionHue, StudioRadii,
};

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
    let pal = ctx.palette();
    let step = usize::from(ctx.state.onboarding_step.min(5));
    let mut y = ctx.draw_page_header(
        start_y,
        "6 Adımlı Başlangıç Sihirbazı",
        "Project Aurora v9.0 kurulum rehberi · İstediğiniz zaman tekrar açabilirsiniz",
        false,
    );

    // Full-pill step progress segments
    let gap = 8.0_f32;
    let sw = (ctx.content_w() - gap * 5.0) / 6.0;
    for i in 0..6 {
        let r = RectF::new(ctx.content_x() + i as f32 * (sw + gap), y, sw, 5.0);
        let fill = if i == step {
            pal.primary
        } else if i < step {
            pal.primary
                .with_alpha(if pal.is_high_contrast { 1.0 } else { 0.45 })
        } else {
            pal.surface_track
        };
        ctx.painter.fill_rounded_rect(r, 2.5, fill);
        if pal.is_high_contrast && i > step {
            ctx.painter
                .stroke_rounded_rect(r, 2.5, pal.outline_variant, 1.0, false);
        }
    }
    y += 17.0;

    y = render_live_preview_stage(ctx, y, 168.0);

    // Calm Atelier main step card (`CARD_OUTER`) with semantic frosted step medallion
    let (heading, kicker, body) = ONBOARDING_STEPS[step];
    let (step_icon, step_hue) = match step {
        0 => (IconKind::Sparkles, MedallionHue::Primary),
        1 => (IconKind::Palette, MedallionHue::Violet),
        2 => (IconKind::Grid, MedallionHue::Sky),
        3 => (IconKind::Activity, MedallionHue::Emerald),
        4 => (IconKind::Search, MedallionHue::Teal),
        _ => (IconKind::Lock, MedallionHue::Amber),
    };
    let card = RectF::new(ctx.content_x(), y, ctx.content_w(), 170.0);
    draw_atelier_selected_card(ctx.painter, card, StudioRadii::CARD_OUTER, &pal, true);
    draw_icon_medallion(
        ctx.painter,
        card.x + 39.0,
        card.y + 39.0,
        34.0,
        step_icon,
        step_hue,
        true,
        &pal,
    );

    ctx.painter.draw_text_role(
        kicker,
        RectF::new(card.x + 68.0, card.y + 23.0, card.w - 92.0, 16.0),
        TypeRole::SectionKicker,
        pal.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        heading,
        RectF::new(card.x + 68.0, card.y + 40.0, card.w - 92.0, 26.0),
        TypeRole::SectionTitle,
        pal.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        body,
        RectF::new(card.x + 24.0, card.y + 80.0, card.w - 48.0, 72.0),
        TypeRole::Body,
        pal.text_secondary,
        TextAlign::Left,
        false,
        true,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    // Footer controls: quiet full-pill `Önceki` + refined full-pill `Devam Et` / `Tamamla`
    let fy = card.bottom() + 18.0;
    let prev_r = RectF::new(ctx.content_x(), fy, 114.0, 34.0);
    let prev_rad = prev_r.h * 0.5;
    let prev_st = if step == 0 {
        InteractionState::Disabled
    } else {
        ctx.interaction(StudioHitTarget::OnboardingPrev, false)
    };
    let prev_alpha = if prev_st == InteractionState::Disabled {
        0.48
    } else {
        1.0
    };
    let prev_fill = match prev_st {
        InteractionState::Hover => pal.surface_card_inset.lerp(pal.text_primary, 0.05),
        InteractionState::Pressed => pal.surface_track,
        _ => pal
            .surface_card_inset
            .with_alpha(if pal.is_high_contrast { 1.0 } else { 0.58 }),
    };
    ctx.painter
        .fill_rounded_rect(prev_r, prev_rad, prev_fill.with_alpha(prev_alpha));
    ctx.painter.stroke_rounded_rect(
        prev_r,
        prev_rad,
        if prev_st == InteractionState::Hover {
            pal.outline_strong
        } else {
            pal.outline_variant
        }
        .with_alpha(prev_alpha),
        if pal.is_high_contrast { 1.5 } else { 0.9 },
        false,
    );
    if prev_st == InteractionState::FocusVisible {
        ctx.painter.draw_focus_ring(prev_r, prev_rad, ctx.theme);
    }
    let prev_ink = pal.text_primary.with_alpha(prev_alpha);
    ctx.painter.draw_icon(
        IconKind::ChevronLeft,
        prev_r.x + 19.0,
        prev_r.center_y(),
        12.5,
        prev_ink,
    );
    ctx.painter.draw_text_role(
        "Önceki",
        RectF::new(prev_r.x + 25.0, prev_r.y, prev_r.w - 32.0, prev_r.h),
        TypeRole::Control,
        prev_ink,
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
        RectF::new(ctx.content_x() + 122.0, fy, ctx.content_w() - 266.0, 34.0),
        TypeRole::ControlNumeric,
        pal.text_secondary,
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
    let next_r = RectF::new(ctx.content_x() + ctx.content_w() - 136.0, fy, 136.0, 34.0);
    let next_rad = next_r.h * 0.5;
    let next_st = ctx.interaction(next_target, false);
    let next_bg = match next_st {
        InteractionState::Hover => pal.primary.lerp(pal.text_primary, 0.08),
        InteractionState::Pressed => pal.primary.lerp(pal.text_primary, 0.14),
        _ => pal.primary,
    };
    ctx.painter.fill_rounded_rect(next_r, next_rad, next_bg);
    if pal.is_high_contrast {
        ctx.painter
            .stroke_rounded_rect(next_r, next_rad, pal.outline_strong, 1.5, false);
    }
    if next_st == InteractionState::FocusVisible {
        ctx.painter.draw_focus_ring(next_r, next_rad, ctx.theme);
    }
    ctx.painter.draw_text_role(
        next_label,
        RectF::new(next_r.x + 8.0, next_r.y, next_r.w - 28.0, next_r.h),
        TypeRole::Control,
        pal.on_primary,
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
        pal.on_primary,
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
