//! Plain-Turkish names and concise 1-line descriptions for Themes, Materials, Icon Looks,
//! Dock Architectures, Dynamic Island Silhouettes, and Mouse/Gesture Actions.
//!
//! Zero technical jargon (`52 DIP`, `oled-ink`, `HostBackdropBrush`) on end-user cards!

use aurora_design::{
    canonical_theme_id, scene_for_theme, scene_subtitle_tr, IconLook, MaterialKind,
    SIGNATURE_THEME_IDS,
};

/// Friendly Turkish material display name shown in cards and the Top Active Status Ribbon.
pub fn material_name_tr(kind: MaterialKind) -> &'static str {
    match kind {
        MaterialKind::ClearCrystal => "Saydam Kristal",
        MaterialKind::LiquidGlass => "Sıvı Cam",
        MaterialKind::FrostedMica => "Buzlu Mica",
        MaterialKind::PorcelainMatte => "Porselen Mat",
        MaterialKind::OledInk => "OLED Mürekkep",
        MaterialKind::ForcedHighContrast => "Yüksek Kontrast",
    }
}

/// Plain 1-line Turkish explanation of what each hardware material changes on Dock & Island.
pub fn material_desc_tr(kind: MaterialKind) -> &'static str {
    match kind {
        MaterialKind::ClearCrystal => "Arka planı hafif yumuşatan berrak ve parlak günlük cam.",
        MaterialKind::LiquidGlass => "Kenarları ışığı kıran, derin ve parlak modern cam hissi.",
        MaterialKind::FrostedMica => "Buzlu doku; renkli duvar kağıtlarında en yüksek okunaklılık.",
        MaterialKind::PorcelainMatte => "Bulanıklıksız, pürüzsüz ve aydınlık seramik kağıt yüzeyi.",
        MaterialKind::OledInk => "Şeffaflıksız derin mat siyah; sıfır parlama ve keskin kenar.",
        MaterialKind::ForcedHighContrast => {
            "Erişilebilirlik için saf opak zemin ve belirgin çerçeveler."
        }
    }
}

/// Friendly Turkish display name for each of the 6 App Icon Looks.
pub fn icon_look_name_tr(look: IconLook) -> &'static str {
    match look {
        IconLook::Original => "Orijinal",
        IconLook::LiquidGlass => "Sıvı Cam",
        IconLook::Frosted => "Buzlu",
        IconLook::Monochrome => "Monokrom",
        IconLook::Squircle => "Yuvarlatılmış",
        IconLook::MinimalLine => "Minimal Çizgi",
    }
}

/// Plain 1-line Turkish explanation for each App Icon Look.
pub fn icon_look_desc_tr(look: IconLook) -> &'static str {
    match look {
        IconLook::Original => "Uygulamaların kendi simgeleri, kutusuz ve doğal görünüm.",
        IconLook::LiquidGlass => "Her simgeyi renk uyumlu parlak cam kare içine alır.",
        IconLook::Frosted => "Simgeleri sakin, tekdüze mat buzlu zeminde toplar.",
        IconLook::Monochrome => "Tüm simgeleri temaya uyumlu sade tek tona çevirir.",
        IconLook::Squircle => "Yumuşak köşeli modern uygulama rozeti çerçevesi ekler.",
        IconLook::MinimalLine => "Ultra sade, yalnızca ince çizgili minimalist görünüm.",
    }
}

/// Plain-Turkish 1-line vibe description for every one of the 25 curated themes
/// (delegating directly to `aurora_design::scene_subtitle_tr` for Signature packs).
pub fn theme_vibe_tr(theme_id: &str) -> &'static str {
    let canonical = canonical_theme_id(theme_id);
    // Keep Studio card subtitles concise so zero cards truncate with "..." at 1024-1440 px.
    match canonical {
        "bosphorus-dusk" => return "İstanbul kobaltı, altın",
        "obsidian-silk" => return "Antrasit, sıvı gümüş",
        "alpine-fjord" => return "Buzul arduvaz, zümrüt",
        "amber-atelier" => return "Mat bazalt, kehribar",
        "cobalt-prism" => return "Optik safir, cam",
        "sage-pavilion" => return "Sakin yeşim, mat taş",
        "solar-ceramic" => return "Seramik beyaz, gün ışığı",
        "velvet-nebula" => return "Lacivert, yumuşak lila",
        _ => {}
    }
    if SIGNATURE_THEME_IDS.contains(&canonical) {
        return scene_subtitle_tr(scene_for_theme(canonical));
    }
    match canonical {
        "aurora-glass-dark" => "Koyu şeffaf Apple camı, buz mavisi vurgu",
        "aurora-glass-light" => "Aydınlık porselen kağıt, sakin mavi ton",
        "oled-obsidian-dark" => "Saf siyah OLED kontrastı, sıfır parlama",
        "warm-latte-light" => "Sıcak krem kağıt, göz yormayan ton",
        "obsidian-pro-dark" => "Mat grafit yüzey, zümrüt yeşil vurgu",
        "midnight-emerald-dark" => "Derin orman camı, zümrüt ve sıcak altın",
        "sunset-kyoto-dark" => "Bordo kadife cam, mercan gül dokunuşu",
        "arctic-night-dark" => "Buzul gecesi koyu mavi, yüksek okunaklılık",
        "aurora-flow-dark" => "Yüzen mor-çivit kapsül, yumuşak cam",
        "nebula-dark" => "Keskin köşeli koyu cam, camgöbeği çizgiler",
        "alabaster-mist" => "Serin beyaz taş camı, dingin petrol rengi",
        "nordic-frost-light" => "Buzlu kuzey ışığı, berrak okyanus mavisi",
        "frosted-quartz-light" => "Yumuşak buzlu lavanta, aydınlık mor vurgu",
        "braun-atelier-theme" => "Endüstriyel mat kömür, turuncu kadran",
        "leica-dial-theme" => "Mat kamera gövdesi, klasik kırmızı nokta",
        "mono-matrix-dark" => "Nokta desenli mat siyah, kırmızı sinyal",
        "aurora-high-contrast" => "Şeffaflıksız saf kontrast, tam okunaklılık",
        _ => scene_subtitle_tr(scene_for_theme(canonical)),
    }
}

/// Plain-Turkish friendly name for all 21 Dock architectures.
pub fn dock_arch_name_tr(id: &str) -> &'static str {
    match id {
        "tahoe-glass" => "Tahoe Cam",
        "fluent-mica" => "Fluent Tam Şerit",
        "linear-studio" => "İnce Stüdyo",
        "arc-split" => "İkili Bölünmüş",
        "braun-atelier" => "Braun Atölye",
        "zen-ghost" => "Sade Hayalet",
        "tri-island" => "Üçlü Yüzen Ada",
        "shelf-pedestal" => "Cam Raf",
        "peninsula-tab" => "Yarımada Şerit",
        "keycap-deck" => "Mekanik Tuş",
        "command-rail" => "Komut Rayı",
        "magnetic-beads" => "Yuvarlak Kapsül",
        "origami-prism" => "Origami Prizma",
        "vinyl-deck" => "Mat Plak",
        "horizon-ribbon" => "Ufuk Şeridi",
        "aurora-halo" => "Işıltılı Hale",
        "bento-bricks" => "Bento Kutular",
        "leica-dial" => "Leica Kadran",
        "kinetic-wave" => "Akıcı Dalga",
        "floating-cards" => "Yüzen Kartlar",
        "neon-monorail" => "Parlak Ray",
        _ => "Tahoe Cam",
    }
}

/// Plain 1-line Turkish description of how each of the 21 Dock styles looks (zero tech jargon).
pub fn dock_arch_desc_tr(id: &str) -> &'static str {
    match id {
        "tahoe-glass" => "Kenardan hafif yüksekte duran yuvarlak şeffaf cam şerit",
        "fluent-mica" => "Ekranın altını boydan boya kaplayan buzlu Windows şeridi",
        "linear-studio" => "İnce, keskin hatlı ve sıfır parlamalı profesyonel şerit",
        "arc-split" => "Başlat ve uygulamalar için dengeli iki ayrı yüzen cam kapsül",
        "braun-atelier" => "Mat kömür donanım görünümü ve ince gösterge çizgileri",
        "zen-ghost" => "Neredeyse görünmez çerçeveli, çok sade yüzen çubuk",
        "tri-island" => "Tam yuvarlak kenarlı, ferah aralıklı üç ayrı kapsül",
        "shelf-pedestal" => "Simgelerin üzerinde durduğu alçak cam raf görünümü",
        "peninsula-tab" => "Alt kenara yaslanan yuvarlak köşeli kompakt şerit",
        "keycap-deck" => "Koyu mat yüzeyli, tuş takımı hissiyatlı yüzen çubuk",
        "command-rail" => "İnce buzlu komut rayı, altı çizgili açık pencere işareti",
        "magnetic-beads" => "Tam yuvarlak kapsül içinde derin parlak sıvı cam",
        "origami-prism" => "Kesik köşeli geometrik prizma ve belirgin vurgu kenarı",
        "vinyl-deck" => "Mat siyah yuvarlak kapsül, sade nokta göstergeleri",
        "horizon-ribbon" => "Alt kenara yapışık, boydan boya berrak kristal şerit",
        "aurora-halo" => "Yumuşak parlak kenarlı yüzen sıvı cam kapsül",
        "bento-bricks" => "Porselen dokulu üç ayrı kutucuk, aydınlık düzenli görünüm",
        "leica-dial" => "Anodize kamera gövdesi estetiği ve keskin gösterge",
        "kinetic-wave" => "Akıcı yuvarlak sıvı cam, canlı vurgu göstergeli",
        "floating-cards" => "Kenardan daha yüksekte duran ferah yüzen kart grupları",
        "neon-monorail" => "Koyu ince ray üzerinde parlak vurgulu modern görünüm",
        _ => "Modern yüzen şeffaf cam görev çubuğu",
    }
}

/// Plain-Turkish display name for each of the 8 Dynamic Island silhouettes.
pub fn island_name_tr(id: &str) -> &'static str {
    match id {
        "liquid-pill" => "Sıvı Kapsül",
        "mac-notch" => "Üst Çentik",
        "twin-split" => "Çift Kapsül",
        "horizon-bar" => "Ufuk Şeridi",
        "nothing-glyph" => "Matris Kapsül",
        "orbital-ring" => "Yörünge Halka",
        "studio-strip" => "Stüdyo Şeridi",
        "stealth-horizon" => "Gizli Çizgi",
        _ => "Sıvı Kapsül",
    }
}

/// Plain 1-line Turkish description for each of the 8 Dynamic Island silhouettes.
pub fn island_desc_tr(id: &str) -> &'static str {
    match id {
        "liquid-pill" => "Yuvarlak ve şeffaf klasik üst ada görünümü.",
        "mac-notch" => "Üst kenara yapışık, sade siyah çentik formu.",
        "twin-split" => "Medya ve saat iki ayrı kapsül olarak durur.",
        "horizon-bar" => "Üst kenarda ince, geniş buzlu bilgi şeridi.",
        "nothing-glyph" => "Nokta desenli koyu donanım kapsül tasarımı.",
        "orbital-ring" => "Parlak kenar çizgili geniş sıvı cam kapsül.",
        "studio-strip" => "İnce ve ferah profesyonel üst kontrol çubuğu.",
        "stealth-horizon" => "Boştayken ince çizgi, uyarı gelince büyür.",
        _ => "Canlı medya ve kontrol için üst ada.",
    }
}

/// Plain-Turkish label for Dock edge placement.
pub fn dock_edge_name_tr(edge: &str) -> &'static str {
    match edge {
        "Left" => "Sol",
        "Right" => "Sağ",
        _ => "Alt",
    }
}

/// Plain-Turkish label for Dock Bar Layout (`Split3Zone` / `Unified` / `FullWidth`).
pub fn dock_bar_layout_name_tr(layout: &str) -> &'static str {
    match layout {
        "Unified" => "Tek Gövde Bölmeli",
        "FullWidth" => "Tam Genişlik",
        _ => "3 Ayrı Ada",
    }
}

/// Plain-Turkish label for Island visibility mode.
pub fn island_visibility_name_tr(mode: &str) -> &'static str {
    match mode {
        "AlertsOnly" => "Sadece Uyarı",
        "Hidden" => "Gizli",
        _ => "Akıllı",
    }
}
