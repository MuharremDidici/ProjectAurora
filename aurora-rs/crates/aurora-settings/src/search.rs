//! Turkish & English live fuzzy search index across every Settings Studio section, row, and tag.

use crate::model::StudioSection;

/// One searchable entry in the Settings Studio global fuzzy index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingSearchEntry {
    pub setting_id: &'static str,
    pub section: StudioSection,
    pub title_tr: &'static str,
    pub title_en: &'static str,
    pub description_tr: &'static str,
    pub tags: &'static str,
}

/// Ranked fuzzy search match returned by [`search_settings`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchMatch {
    pub entry: &'static SettingSearchEntry,
    pub score: i32,
}

/// Normalizes Turkish & English characters accurately (`İ/I/ı/i`, `Ş/ş`, `Ğ/ğ`, `Ü/ü`, `Ö/ö`, `Ç/ç`)
/// without naive ASCII `.to_lowercase()` corruption.
pub fn normalize_tr_search(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            'İ' | 'I' | 'ı' | 'i' => out.push('i'),
            'Ş' | 'ş' => out.push('s'),
            'Ğ' | 'ğ' => out.push('g'),
            'Ü' | 'ü' => out.push('u'),
            'Ö' | 'ö' => out.push('o'),
            'Ç' | 'ç' => out.push('c'),
            c if c.is_ascii_uppercase() => out.push(c.to_ascii_lowercase()),
            c if c.is_alphanumeric() || c.is_whitespace() => {
                for lc in c.to_lowercase() {
                    out.push(lc);
                }
            }
            '-' | '_' | '/' | '.' | '+' => out.push(' '),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

const fn entry(
    setting_id: &'static str,
    section: StudioSection,
    title_tr: &'static str,
    title_en: &'static str,
    description_tr: &'static str,
    tags: &'static str,
) -> SettingSearchEntry {
    SettingSearchEntry {
        setting_id,
        section,
        title_tr,
        title_en,
        description_tr,
        tags,
    }
}

use StudioSection as S;

/// Canonical bilingual index covering all 8 sections and every primary setting row.
pub const SETTINGS_SEARCH_INDEX: &[SettingSearchEntry] = &[
    // ── Overview ──
    entry("overview-summary", S::Overview, "Stüdyo Genel Bakış", "Studio Overview", "Aktif tema, kabuk mimarisi, GlassCrashGuard ve kaynak özeti.", "overview ozet status durum ram cpu"),
    entry("overview-quick-theme", S::Overview, "Koyu / Porselen Açık Geçişi", "Dark / Porcelain Light Toggle", "Tek tıkla Tahoe Liquid Glass ve Porcelain Silk arasında geçiş.", "dark light koyu acik porselen tema"),
    // ── Themes & Optics ──
    entry("theme-gallery", S::ThemesAndOptics, "Tema Galerisi (25 Küratörlü Paket)", "Theme Gallery (25 Curated Packs)", "8 Özgün Project Aurora İmza paketi, Tahoe Liquid Glass, Porcelain Silk, Kyoto Paper, OLED Carbon, Braun Atelier, Leica Dial.", "theme tema gallery imza signature tahoe porcelain silk kyoto oled braun leica high contrast"),
    entry("theme-wallpaper-sync", S::ThemesAndOptics, "Duvar Kağıdı Eşleme", "Theme Desktop Wallpaper Sync", "Aktif temanın vektörel sahnesini tek tıkla Windows duvar kağıdı yapın veya orijinaline dönün.", "duvar kagidi esleme wallpaper sync uygula orijinal geri don otomatik tema imza"),
    entry("theme-bosphorus", S::ThemesAndOptics, "Boğaz Şafağı · İmza Teması", "Bosphorus Dusk Signature Theme", "İstanbul kobaltı, altın yansıma — asma köprü ve şafak suyu duvar kağıdı paketi.", "bogaz safagi bosphorus dusk istanbul kobalt altin kopru imza tema duvar kagidi"),
    entry("theme-obsidian-silk", S::ThemesAndOptics, "Obsidyen İpek · İmza Teması", "Obsidian Silk Signature Theme", "Derin antrasit, sıvı gümüş kıvrım — modern titanyum minimalist duvar kağıdı paketi.", "obsidyen ipek obsidian silk antrasit gumus titanyum minimal imza tema duvar kagidi"),
    entry("theme-alpine-fjord", S::ThemesAndOptics, "Kuzey Fiyort · İmza Teması", "Alpine Fjord Signature Theme", "Buzul arduvaz, zümrüt su — sisli kuzey fiyordu ve ayna yansıma paketi.", "kuzey fiyort alpine fjord buzul arduvaz zumrut sis imza tema duvar kagidi"),
    entry("theme-amber-atelier", S::ThemesAndOptics, "Bakır Atölye · İmza Teması", "Amber Atelier Signature Theme", "Mat bazalt, sıcak kehribar ışık — mimari taş ve bakır ışık duvar kağıdı paketi.", "bakir atolye amber atelier bazalt kehribar mimari imza tema duvar kagidi"),
    entry("theme-cobalt-prism", S::ThemesAndOptics, "Kobalt Prizma · İmza Teması", "Cobalt Prism Signature Theme", "Optik safir, cam kırılımı — modern prizma ışık kırılımı duvar kağıdı paketi.", "kobalt prizma cobalt prism safir optik cam kirilim imza tema duvar kagidi"),
    entry("theme-sage-pavilion", S::ThemesAndOptics, "Adaçayı Pavyon · İmza Teması", "Sage Pavilion Signature Theme", "Sakin yeşim, mat taş — dingin mimari kemer ve fener ışığı duvar kağıdı paketi.", "adacayi pavyon sage pavilion yesim mat tas sakin imza tema duvar kagidi"),
    entry("theme-solar-ceramic", S::ThemesAndOptics, "Porselen Gün · İmza Teması", "Solar Ceramic Signature Theme", "Sıcak seramik beyaz, gün ışığı — aydınlık seramik ve traverten gündüz teması.", "porselen gun solar ceramic seramik beyaz aydinlik gunduz acik imza tema duvar kagidi"),
    entry("theme-velvet-nebula", S::ThemesAndOptics, "İndigo Ufuk · İmza Teması", "Velvet Nebula Signature Theme", "Derin lacivert, yumuşak lila ışık — uzamsal ambiyans ışık bulutu duvar kağıdı paketi.", "indigo ufuk velvet nebula lacivert lila mor uzamsal imza tema duvar kagidi"),
    entry("theme-contrast-boost", S::ThemesAndOptics, "Kontrast Güçlendirme (Standart / Yüksek / Maksimum)", "Independent Contrast Boost", "Herhangi bir temada metin, yüzey ve kenar netliğini bağımsız olarak artırın.", "kontrast contrast boost guclendirme okunaklilik wcag aaa standart yuksek maksimum"),
    entry("hsv-color-studio", S::ThemesAndOptics, "Bağımsız Renk Özelleştirici (2B HSV & Hızlı Palet)", "Independent Color Customizer & WCAG", "Butonlar & Seçili Öğe, Widget & Rozet Rengi, Dock & Panel Zemini, Kart & İkincil Yüzey renklerini 12 hızlı renk ve 2B HSV ile özelleştirin.", "hsv color renk accent vurgu wcag aaa aa contrast kontrast hex butonlar secili oge widget rozet dock panel zemini kart ikincil yuzey hizli palet ozel renk"),
    entry("wallpaper-accent", S::ThemesAndOptics, "Duvar Kağıdı Vurgu Çıkarımı", "Wallpaper Accent Extraction", "Masaüstü duvar kağıdından WCAG AA uyumlu vurgu rengi çıkarır.", "wallpaper duvar kagidi accent renk otomatik"),
    entry("material-selector", S::ThemesAndOptics, "Optik Materyal Seçici", "Optical Material Selector", "Clear Crystal, Liquid Glass, Frosted Mica, Porcelain Matte, OLED Ink.", "material materyal crystal liquid glass frosted mica porcelain oled"),
    entry("blur-sigma", S::ThemesAndOptics, "Cam Bulanıklığı (0–32 DIP)", "Backdrop Blur Sigma", "WinRT Composition HostBackdropBrush bulanıklık yoğunluğu (0–32 DIP).", "blur bulaniklik sigma backdrop glass cam"),
    entry("surface-opacity", S::ThemesAndOptics, "Yüzey Opaklığı (%50–%100)", "Surface Opacity", "Cam ve porselen yüzey opaklık dengesi (%50–%100).", "opacity opaklik seffaf transparency saydam"),
    entry("icon-look", S::ThemesAndOptics, "İkon Görünümü", "App Icon Look", "Orijinal, Sıvı Cam, Buzlu, Monokrom, Yuvarlatılmış, Minimal Çizgi.", "icon ikon look gorunum squircle monochrome monokrom frosted buzlu minimal cizgi yuvarlatilmis atlas"),
    entry("auto-day-night", S::ThemesAndOptics, "Otomatik Gündüz / Gece Teması", "Auto Day/Night Theme", "Gündüz açık porselen, gece koyu kristal temaya otomatik geçer.", "day night gunduz gece otomatik tema"),
    // ── Dock & Shell ──
    entry("shell-architectures", S::DockAndShell, "21 Kabuk Mimarisi Galerisi", "21 Shell Architectures", "Tahoe Glass, Fluent Mica, Linear Studio, Arc Split, Braun Atelier, Origami Prism, Leica Dial, Neon Monorail ve 13 mimari.", "architecture mimari 21 dock style tahoe fluent linear arc braun origami bento leica keycap monorail beads podium peninsula"),
    entry("dock-bar-layout", S::DockAndShell, "Dock Bölme Düzeni (3 Ada / Tek Gövde / Tam Genişlik)", "Dock Bar Layout", "3 Ayrı Ada (Widget | Uyg | Saat), Tek Gövde Bölmeli veya Tam Genişlik şerit seçimi.", "bolme duzen layout split3zone unified fullwidth 3 ada tek govde tam genislik island bolmeli"),
    entry("dock-edge", S::DockAndShell, "Dock Kenar Yerleşimi", "Dock Edge Placement", "Görev çubuğunu Alt, Sol veya Sağ monitör kenarına yerleştirir.", "edge kenar bottom left right alt sol sag dikey"),
    entry("dock-density", S::DockAndShell, "Görsel Yoğunluk", "Dock Density", "Kompakt (44 DIP), Standart (52 DIP) veya Rahat (60 DIP) şerit yüksekliği.", "density yogunluk compact standard cozy kompakt standart rahat"),
    entry("dock-visibility", S::DockAndShell, "Dock Görünürlük Modu", "Dock Visibility Mode", "Her Zaman Görünür, Akıllı Kaçış (SmartDodge) veya Otomatik Gizle.", "visibility gorunurluk auto hide smart dodge always visible gizle"),
    entry("dock-icon-size", S::DockAndShell, "Dock Simge Boyutu (Sabit Yükseklikte %44–%92 / Otomatik)", "Dock Icon Size", "Dock yüksekliğini değiştirmeden mevcut şerit içindeki simge boyutunu ayarlayın.", "simge boyutu ikon boyutu icon size dock simge buyutme kucultme kucuk normal buyuk tam yuzde sabit yukseklik otomatik"),
    entry("dock-scale", S::DockAndShell, "Dock Ölçeği (%75–%135)", "Dock Scale", "DPI uyumlu Dock ikon ve şerit boyut çarpanı.", "scale olcek boyut size zoom"),
    entry("dock-magnification", S::DockAndShell, "Manyetik Büyütme (Fitts)", "Magnetic Magnification", "Sıfır kaymalı Fitts yasası ikon yakınlaştırma seviyesi (%0–%80).", "magnification buyutme fitts hover spring yay"),
    entry("reserve-workarea", S::DockAndShell, "Pencereler Dock Arkasına Girmesin (Çalışma Alanı / AppBar)", "Reserve Dock Work Area", "Açıkken WhatsApp, tarayıcı vb. tam ekran pencereler Dock'un tam üstünde durur.", "workarea appbar calisma alani tam ekran fullscreen whatsapp ust uste binme arkaya girmesin"),
    entry("per-monitor-filter", S::DockAndShell, "Çoklu Monitör Pencere Filtresi", "Per-Monitor Window Filter", "Her ekranda yalnızca o monitördeki açık pencereleri listeler.", "monitor coklu ekran multi monitor filter"),
    entry("hide-native-taskbar", S::DockAndShell, "Yerel Windows Görev Çubuğunu Gizle", "Suppress Native Taskbar", "3 katmanlı Watchdog korumasıyla yerel görev çubuğunu güvenle gizler.", "taskbar gorev cubugu explorer watchdog gizle"),
    entry("dock-hub-style", S::DockAndShell, "Pencere Önizleme Stili", "Window Hover Preview Style", "Win11 Kartlar, 3D Yelpaze, Dendritik Küre veya Prizma Yay canlı DWM önizleme.", "hub dwm preview onizleme win11 kartlar yelpaze dendritic kure prizma yay fan3d cards radial"),
    entry("control-center-style", S::DockAndShell, "Kontrol Merkezi Stili", "Control Center Style", "Tahoe Sıvı Cam, Mica Vitrini, Bento Vitrin, Braun Atölye veya Kokpit HUD hızlı ayar ve bildirim paneli.", "kontrol merkezi bildirim merkezi hizli ayarlar wifi bluetooth ses parlaklik control center quick settings tahoe mica bento braun kokpit hud"),
    entry("dock-status-style", S::DockAndShell, "Dock Durum Alanı Stili", "Dock Status Cluster Style", "Kristal Kapsül, Yalın İkonlar, Bento Bölümler, Braun Kadran veya Aurora Işıltı Dock sağ durum alanı görünümü.", "dock durum alani stili kontrol merkezi gorunumu status style kristal kapsul yalin ikonlar bento braun aurora wifi ses pil bildirim"),
    entry("dock-indicator-style", S::DockAndShell, "Açık Uygulama Göstergesi", "Running App Indicator Style", "Parıltı, Nokta, Hap veya Çizgi çalışan uygulama durum göstergesi.", "indicator gosterge parilti nokta hap cizgi glow dot pill line active"),
    entry("dock-hover-style", S::DockAndShell, "Üzerine Gelme Efekti", "Dock Icon Hover Effect", "Yükselme, Dalga, Parlama veya Büyüme fare üzerine gelme tepkisi.", "hover uzerine gelme efekt yukselme dalga parlama buyume lift wave glow scale"),
    entry("teams-presence", S::DockAndShell, "Microsoft Teams Durum Rozetleri", "Teams Presence Jewels", "10 durumlu canlı Teams durum mücevheri ve 4 katmanlı okunmamış sayaç.", "teams presence durum rozet badge bildirim"),
    entry("per-app-audio", S::DockAndShell, "Uygulama Bazlı Ses Kontrolü", "Per-App Audio Indicator", "Dock simgesi üzerinde canlı ses seviyesi ve tek tıkla susturma.", "audio ses mikser mute sustur"),
    entry("dock-empty-dblclick", S::DockAndShell, "Boş Dock Çift Tık Hareketi", "Empty Dock Double-Click Action", "Masaüstünü Göster, Ekranı Kilitle, OmniSearch, Görev Yöneticisi veya Ayarlar.", "cift tik double click masaustu kilitle gorev yoneticisi fare mouse"),
    entry("dock-empty-midclick", S::DockAndShell, "Boş Dock Orta Tık Hareketi", "Empty Dock Middle-Click Action", "Medya Oynat/Duraklat, Masaüstünü Göster, Görev Görünümü, Sesi Sustur veya OmniSearch.", "orta tik middle click medya sustur fare mouse"),
    entry("dock-empty-wheel", S::DockAndShell, "Boş Dock Fare Tekerleği", "Empty Dock Scroll Wheel", "Ses Seviyesi, Ekran Parlaklığı, Sanal Masaüstü veya Medya Parça değiştir.", "tekerlek wheel scroll ses parlaklik sanal masaustu fare mouse"),
    entry("app-midclick", S::DockAndShell, "Uygulama Simgesi Orta Tık", "App Icon Middle-Click Action", "Yeni Pencere Aç, Pencereyi Kapat veya Göster/Küçült.", "uygulama orta tik app middle click yeni pencere kapat"),
    entry("dock-scrub-enabled", S::DockAndShell, "Widget Tekerlek Hareketleri", "Widget Scroll-Wheel Gestures", "Ses, parlaklık ve medya widget'ları üzerinde fare tekerleğiyle hızlı ayar.", "widget scrub tekerlek wheel gesture hareket"),
    // ── Dynamic Island ──
    entry("island-styles", S::DynamicIsland, "8 Dynamic Island Silueti", "8 Dynamic Island Silhouettes", "Sıvı Kapsül, Üst Çentik, Çift Kapsül, Ufuk Şeridi, Matris Kapsül ve 3 stil.", "island crown tac siluet notch pill twin horizon glyph orbital stealth"),
    entry("notification-toast-style", S::DynamicIsland, "Üst Bildirim Tarzı (5 Stil)", "Top Notification Toast Style", "Dinamik Ada, Editoryal Kart, Minimal Şerit, Braun Sinyal veya Prizma Vurgu gelen bildirim tasarımı.", "bildirim stili bildirim tarzi toast style ust bildirim dinamik ada editoryal kart minimal serit braun sinyal prizma vurgu"),
    entry("island-hover-open", S::DynamicIsland, "Fare Üzerine Gelince Otomatik Aç (Hover)", "Dynamic Island Hover to Open", "Fareyi üst adanın üzerine getirdiğinizde Kontrol Merkezi otomatik açılır.", "island hover fare uzerine gelince ac otomatik"),
    entry("island-visibility", S::DynamicIsland, "Ada Görünürlük Modu", "Island Visibility Mode", "Dinamik, Yalnızca Uyarılar veya Gizli.", "island visibility gorunurluk alerts dynamic"),
    entry("island-idle", S::DynamicIsland, "Boşta Bekleme Modu", "Island Idle Mode", "Medya Ortamı, Otomatik Gizlen, Hava Özeti, Sistem Nabzı veya Minimal Marka.", "idle bosta ambient stealth glance pulse"),
    entry("island-pin", S::DynamicIsland, "Genişletilmiş Kontrol Merkezini Sabitle", "Pin Expanded Control Center", "Simetrik 2 sütunlu Kontrol Merkezini açık tutar.", "pin sabitle control center kontrol merkezi"),
    entry("island-bt-popin", S::DynamicIsland, "Bluetooth Pil Açılır Kartı", "Bluetooth Battery Pop-in", "Kulaklık veya fare bağlandığında ada üzerinde canlı pil yüzdesi gösterir.", "bluetooth bt kulaklik pil popin"),
    entry("island-privacy", S::DynamicIsland, "Kamera / Mikrofon Gizlilik LED'i", "Privacy Guard LED", "Sıfır CPU kayıt izleyici ile aktif kamera ve mikrofon uyarısı.", "privacy gizlilik kamera mikrofon led"),
    entry("hardware-osd", S::DynamicIsland, "Donanım OSD Göstergesi", "Hardware OSD HUD", "Ses, parlaklık, mikrofon, CapsLock, NumLock ve BT için yay animasyonlu HUD.", "osd hud ses parlaklik caps num"),
    // ── Widgets Gallery ──
    entry("widgets-desktop-edit", S::WidgetsGallery, "Masaüstü Widget'larını Düzenle (Sürükle / Boyutlandır)", "Edit Desktop Widgets Mode", "Masaüstü widget'larını sürükleyip boyutlandırmak için etkileşimli düzenleme modunu açar.", "duzenle edit surukle boyutlandir drag resize masaustu desktop widget"),
    entry("widgets-desktop-skin", S::WidgetsGallery, "Masaüstü Widget Teması (6 Yüzey)", "Desktop Widget Skin & Theme", "Kristal Cam, Sıvı Cam, Porselen Mat, Çerçevesiz, Donanım Kadranı ve Neon HUD masaüstü yüzey temaları.", "masaustu widget temasi tema skin yuzey kristal cam sivi porselen mat cercevesiz donanim kadrani neon hud"),
    entry("widgets-sync-theme", S::WidgetsGallery, "Temayı Widget'lara Yedir", "Sync Active Theme to Widgets", "Aktif renk temasını ve kontrast ayarını masaüstü widget'larına otomatik olarak uygular.", "temayi widgetlara yedir sync theme widgets otomatik tema esle uyumlu"),
    entry("widgets-locked", S::WidgetsGallery, "Widget Konumlarını Kilitle", "Lock Desktop Widget Positions", "Masaüstü widget'larının yanlışlıkla taşınmasını veya boyutlandırılmasını önler.", "kilitle lock sabit konum masaustu widget"),
    entry("widgets-dock-zones", S::WidgetsGallery, "Dock Widget 4-Bölge Yerleşimi (En Sol / Sol / Sağ / En Sağ)", "4-Zone Dock Widget Placement", "66 Dock widget'ını En Sol, Sol, Sağ veya En Sağ bölmesine anında yerleştirin.", "bolge zone far-left apps-left apps-right far-right en sol sag yerlesim"),
    entry("widgets-dock-variants", S::WidgetsGallery, "Dock Widget Stili, Varyant ve Sıralama", "Dock Widget Style, Variant & Reorder", "Dock Medya (10 stil: Stüdyo Kapsül, Vinil Disk, Tam Kontrollü, Canlı Dalga, Braun Kaset, Minimal Rozet, Kristal CD Kutusu, B&O Kadran, Analog VU Metre, Sahne Camı) ve tüm Dock widget stilleri.", "varyant variant stil style sirala sira order reorder ok sol sag kompakt hap saniyeli grafikli studyo kapsul vinil disk tam kontrollu canli dalga braun kaset minimal rozet kristal cd jewel b&o bo beo kadran wheel analog vu metre sahne cami stage glass dock widget"),
    entry("widgets-dock-65", S::WidgetsGallery, "66 Dock ve Ada Widget Kataloğu", "66 Dock & Island Widgets", "Temel, Sistem, Ağ, Geliştirici, 9 AI Kotası, Üretkenlik ve Medya çipleri.", "widget 65 66 dock chip ai claude gemini codex weather cpu ram battery"),
    entry("widgets-desktop-23", S::WidgetsGallery, "23 Masaüstü Widget'ı (HWND_BOTTOM)", "23 Desktop Widgets", "Medya Stüdyosu (5 stil), 10 Saat, 4 Hava, 4 Kokpit, 4 Pil, 4 Not, 4 Fotoğraf, Dünya Saatleri, Depolama, Ağ Hız Ölçer ve Alışkanlık.", "desktop masaustu 23 19 widget hwnd bottom clock calendar notes todo world clock storage network habits"),
    entry("widgets-desktop-media-styles", S::WidgetsGallery, "Medya Oynatıcı Stilleri (Vinil Pikap / Braun Kaset / Albüm Vitrin)", "Media Player Pro Styles", "Stüdyo Cam, Vinil Pikap, Albüm Vitrin, Minimal Dalga ve Braun Kaset masaüstü medya stilleri.", "medya media stil variant studyo cam vinil pikap vinyl album vitrin artwork hero minimal dalga wave braun kaset cassette turntable"),
    entry("widgets-desktop-clock-styles", S::WidgetsGallery, "Masaüstü Saat (10 Stil), Hava, Kokpit ve Kart Stilleri", "Desktop Clock (10 Styles), Weather & Cockpit Styles", "Editoryal, Braun AW10, Kelime Saati, Mekanik Flip, Yörünge, İsviçre Garı (SBB), Mekanik Kronograf, Nixie Vakum Tüpü, LED Matris, Güneş Ufku, 4 Günlük Tahmin ve 35mm Film stilleri.", "saat clock analog braun aw10 kelime word flip yorunge orbital isvicre gari sbb swiss railway mondaine kronograf chronograph mekanik nixie vakum tupu led matris dot matrix nothing gunes ufku solar horizon hava weather atmosferik tahmin kokpit system halkalar rings sparkline yapiskan not film strip stil variant"),
    entry("widgets-desktop-world-clock", S::WidgetsGallery, "Dünya Saatleri Stüdyo (Masaüstü Widget)", "World Clock Studio Desktop Widget", "İstanbul, Londra, New York ve Tokyo için 4 canlı analog + dijital saat kadranı ve gece/gündüz rozeti.", "dunya saatleri world clock desk sehir istanbul londra tokyo new york utc analog masaustu widget"),
    entry("widgets-desktop-storage", S::WidgetsGallery, "Depolama & Diskler (Masaüstü Widget)", "Storage & Drives Desktop Widget", "NVMe/SSD disk kapasite çubukları (C:, D:), dolu/boş GB göstergesi ve doluluk uyarısı.", "depolama diskler storage desk nvme ssd gb kapasite surucu c d masaustu widget"),
    entry("widgets-desktop-network", S::WidgetsGallery, "Ağ Hız Ölçer (Masaüstü Widget)", "Network Speedometer Desktop Widget", "Canlı indirme/yükleme Mbps alan grafiği, Wi-Fi/Ethernet rozeti ve tek tıkla LAN IP kopyalama.", "ag hiz olcer network desk speedometer mbps download upload wifi ethernet lan ip masaustu widget"),
    entry("widgets-desktop-habits", S::WidgetsGallery, "Alışkanlık & Su Takibi (Masaüstü Widget)", "Habits & Water Tracker Desktop Widget", "Su, Derin Odak ve Hareket için dokunsal nokta ızgarası ve +1 hızlı sayaç hapları.", "aliskanlik su takibi habits desk water odak hareket sayac gunluk hedef masaustu widget"),
    entry("widgets-conditional", S::WidgetsGallery, "Koşullu Akıllı Görünürlük", "Conditional Visibility", "Pil, Bluetooth veya medya yokken gereksiz çipleri otomatik gizler.", "conditional kosullu akilli visibility gizle"),
    entry("widgets-cycling", S::WidgetsGallery, "Widget Döngü Grupları", "Widget Cycling Groups", "Aynı Dock yuvasında tekerlek veya zamanlayıcıyla birden çok widget döndürür.", "cycle cycling dongu grup slot wheel"),
    entry("widgets-presets", S::WidgetsGallery, "6 Masaüstü Düzen Ön Ayarı", "6 Desktop Layout Presets", "Atelier Vitrin, Minimal Odak, Geliştirici Kokpiti, Medya, Üretkenlik, Editoryal.", "preset on ayar layout duzen atelier minimal developer"),
    entry("widgets-sdk", S::WidgetsGallery, "Özel Widget SDK İçe Aktarma", "Custom Widget SDK Import", "Korumalı deklaratif JSON manifest ile özel widget ekleyin.", "sdk custom ozel widget json import"),
    // ── Tools & Privacy ──
    entry("tool-omnisearch", S::ToolsAndPrivacy, "OmniSearch ve Kısayol (Alt+Space / Win)", "OmniSearch & Win Key", "AST hesap makinesi, birim/döviz çevirici, 300+ uygulama ve > komut paleti.", "omni omnisearch arama win key hotkey kisayol hesap"),
    entry("tool-clipboard", S::ToolsAndPrivacy, "Pano Kasası (SQLite Gizlilik Korumalı)", "Clipboard Vault", "Parola yöneticisi kopyalarını dışlayan şifreli yerel pano geçmişi.", "clipboard pano vault kasa gecmis parola"),
    entry("tool-airdrop", S::ToolsAndPrivacy, "LAN QR AirDrop Dosya Paylaşımı", "LAN QR AirDrop", "128-bit geçici yerel ağ QR koduyla telefonlara anlık dosya aktarımı.", "qr airdrop lan dosya paylasim raf drop shelf"),
    entry("tool-notifications", S::ToolsAndPrivacy, "Bildirim Geçmişi ve Uygulama Susturma", "Notification History & Mute", "Yerel WPN bildirim köprüsü, arama ve uygulama bazlı sessize alma.", "notification bildirim gecmis mute sustur wpn"),
    entry("tool-profiles", S::ToolsAndPrivacy, "Çalışma Profilleri (Kişisel / İş / Odak / Oyun)", "Workspace Profiles", "Tema, odak modu ve widget düzenini tek tıkla değiştiren profiller.", "profile profil kisisel is odak oyun workspace"),
    entry("tool-snap-altdrag", S::ToolsAndPrivacy, "Pencere Yapıştırma ve Alt+Sürükle", "Snap Zones & Alt+Drag", "Shift+Sürükle bölgeleri ve Türkçe AltGr korumalı Sol-Alt pencere taşıma.", "snap zone alt drag altgr pencere"),
    // ── System & Recovery ──
    entry("sys-self-heal", S::SystemAndRecovery, "Otomatik Onarım ve Tanılama", "Self-Heal Diagnostics", "AppBar, bildirim köprüsü ve GPU yüzeyi sağlık denetimi.", "self heal onarim tanilama diagnostics"),
    entry("sys-backup", S::SystemAndRecovery, "Yedekle ve Geri Yükle (Arındırılmış)", "Backup & Restore", "API anahtarlarını hariç tutan güvenli JSON yedek dışa/içe aktarma.", "backup restore yedek geri yukle export import"),
    entry("sys-restore-taskbar", S::SystemAndRecovery, "Windows Görev Çubuğunu Geri Yükle", "Restore Windows Taskbar", "3 katmanlı kurtarma protokolüyle Shell_TrayWnd görünürlüğünü anında geri getirir.", "restore taskbar gorev cubugu kurtarma acil"),
    entry("sys-safe-mode", S::SystemAndRecovery, "Güvenli Mod (Safe Mode)", "Launch Safe Mode", "Eklentisiz, şeffaflıksız güvenli kurtarma başlangıcı.", "safe mode guvenli mod kurtarma sentinel"),
    entry("sys-glass-guard", S::SystemAndRecovery, "GlassCrashGuard Durumu", "GlassCrashGuard Status", "WinRT Backdrop 20 sn doğrulama durumu ve opak geri dönüş denetimi.", "glass guard dwm crash fallback opak"),
    entry("sys-updater", S::SystemAndRecovery, "Doğrulanmış Otomatik Güncelleyici", "Verified Auto-Updater", "HTTPS izin listesi + SHA-256 + SemVer + WinVerifyTrust imza kontrolü.", "update guncelleme sha256 semver authenticode"),
    // ── Onboarding ──
    entry("onboarding-wizard", S::Onboarding, "6 Adımlı Başlangıç Sihirbazı", "6-Step First-Run Onboarding", "Tema, kabuk, ada, widget, kısayol ve kurtarma güvencesi kurulum turu.", "onboarding wizard baslangic sihirbaz kurulum tur"),
];

/// Scores and ranks all matching settings for a Turkish or English fuzzy query.
pub fn search_settings(query: &str) -> Vec<SearchMatch> {
    let q = normalize_tr_search(query);
    if q.is_empty() {
        return Vec::new();
    }
    let query_tokens: Vec<&str> = q.split_whitespace().collect();
    let mut results = Vec::new();

    for entry in SETTINGS_SEARCH_INDEX {
        let title_tr = normalize_tr_search(entry.title_tr);
        let title_en = normalize_tr_search(entry.title_en);
        let desc = normalize_tr_search(entry.description_tr);
        let tags = normalize_tr_search(entry.tags);

        let mut total_score = 0i32;
        let mut all_tokens_matched = true;

        for token in &query_tokens {
            let best_token_score = score_field(&title_tr, token, 100)
                .max(score_field(&title_en, token, 95))
                .max(score_field(&tags, token, 75))
                .max(score_field(&desc, token, 50));
            if best_token_score <= 0 {
                all_tokens_matched = false;
                break;
            }
            total_score = total_score.saturating_add(best_token_score);
        }

        if all_tokens_matched && total_score > 0 {
            if title_tr.starts_with(&q) || title_en.starts_with(&q) {
                total_score = total_score.saturating_add(60);
            }
            results.push(SearchMatch {
                entry,
                score: total_score,
            });
        }
    }

    results.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.entry.setting_id.cmp(b.entry.setting_id))
    });
    results
}

fn score_field(field: &str, token: &str, weight: i32) -> i32 {
    if field.is_empty() || token.is_empty() {
        return 0;
    }
    if field == token {
        return weight + 45;
    }
    if field.starts_with(token) {
        return weight + 30;
    }
    if field.split_whitespace().any(|word| word == token) {
        return weight + 25;
    }
    if field.split_whitespace().any(|word| word.starts_with(token)) {
        return weight + 15;
    }
    if field.contains(token) {
        return weight;
    }
    if is_fuzzy_subsequence(field, token) {
        return (weight / 2).max(10);
    }
    0
}

fn is_fuzzy_subsequence(haystack: &str, needle: &str) -> bool {
    if needle.chars().count() < 2 {
        return false;
    }
    let mut n_iter = needle.chars();
    let Some(mut cur) = n_iter.next() else {
        return true;
    };
    for ch in haystack.chars() {
        if ch == cur {
            match n_iter.next() {
                Some(next) => cur = next,
                None => return true,
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turkish_diacritic_and_dotted_i_normalization_matches_accurately() {
        assert_eq!(
            normalize_tr_search("İstanbul Şeffaflık Işık"),
            "istanbul seffaflik isik"
        );
        assert_eq!(
            normalize_tr_search("GÜNCELLEME & ÇÖZÜNÜRLÜK"),
            "guncelleme cozunurluk"
        );

        let r1 = search_settings("seffaf");
        assert!(
            r1.iter().any(|m| m.entry.setting_id == "surface-opacity"),
            "Turkish ASCII query 'seffaf' must find surface-opacity"
        );

        let r2 = search_settings("güncelleme");
        assert_eq!(r2.first().map(|m| m.entry.setting_id), Some("sys-updater"));

        let r3 = search_settings("görev çubuğu");
        assert!(r3
            .iter()
            .any(|m| m.entry.setting_id == "sys-restore-taskbar"));

        let r4 = search_settings("kontrol merkezi");
        assert_eq!(
            r4.first().map(|m| m.entry.setting_id),
            Some("control-center-style")
        );
    }

    #[test]
    fn english_and_fuzzy_queries_resolve_exact_sections() {
        let hsv = search_settings("wcag hsv");
        assert_eq!(
            hsv.first().map(|m| m.entry.section),
            Some(StudioSection::ThemesAndOptics)
        );

        let island = search_settings("notch");
        assert_eq!(
            island.first().map(|m| m.entry.section),
            Some(StudioSection::DynamicIsland)
        );

        let fuzzy = search_settings("prcln");
        assert!(
            fuzzy.iter().any(|m| m.entry.setting_id == "theme-gallery"),
            "fuzzy subsequence 'prcln' should match porcelain theme gallery"
        );

        assert!(search_settings("   ").is_empty());
    }

    #[test]
    fn wave12_luxury_media_and_horological_clock_style_tags_match() {
        for q in ["Kristal CD", "B&O Kadran", "Analog VU", "Sahne Camı"] {
            let hits = search_settings(q);
            assert!(
                hits.iter()
                    .any(|m| m.entry.setting_id == "widgets-dock-variants"),
                "Dock Media style query `{q}` must match widgets-dock-variants (got {:?})",
                hits.iter().map(|m| m.entry.setting_id).collect::<Vec<_>>()
            );
        }
        for q in [
            "İsviçre Garı",
            "Kronograf",
            "Nixie",
            "LED Matris",
            "Güneş Ufku",
        ] {
            let hits = search_settings(q);
            assert!(
                hits.iter()
                    .any(|m| m.entry.setting_id == "widgets-desktop-clock-styles"),
                "Desktop Clock style query `{q}` must match widgets-desktop-clock-styles (got {:?})",
                hits.iter().map(|m| m.entry.setting_id).collect::<Vec<_>>()
            );
        }
    }
}
