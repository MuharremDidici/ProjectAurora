//! Built-in Turkish/English searchable OmniSearch shell command catalog (`30` actions),
//! including Power & Session commands with 2-step confirmation metadata.

use aurora_render::IconKind;

use crate::snapshot::OmniCommandEntry;

/// Returns `true` when executing `cmd` requires inline 2-step user confirmation in OmniSearch
/// (destructive Power & Session actions: shutdown, restart, hibernate, sign out).
pub fn requires_power_confirmation(cmd: &str) -> bool {
    matches!(
        cmd.trim().to_ascii_lowercase().as_str(),
        "aurora:power:shutdown"
            | "aurora:power:restart"
            | "aurora:power:hibernate"
            | "aurora:power:signout"
    )
}

/// Returns the semantic vector icon for a built-in OmniSearch command ID.
pub fn icon_for_omni_command(cmd: &str) -> IconKind {
    match cmd.trim().to_ascii_lowercase().as_str() {
        "aurora:power:shutdown" | "aurora:power:signout" => IconKind::Power,
        "aurora:power:restart" => IconKind::Restart,
        "aurora:power:hibernate" | "aurora:sleep" => IconKind::Sleep,
        "aurora:lock" => IconKind::Lock,
        _ => IconKind::Bolt,
    }
}

/// Returns all built-in Project Aurora OmniSearch commands (Settings Studio sections,
/// capture/shelf/clipboard tools, quick controls, Pomodoro presets, and shell/power actions).
pub fn default_omni_commands() -> Vec<OmniCommandEntry> {
    let mk = |c: &str, t: &str, s: &str, h: &str| OmniCommandEntry {
        command: c.into(),
        title: t.into(),
        subtitle: s.into(),
        shortcut_hint: h.into(),
    };
    vec![
        // Settings Studio sections
        mk(
            "aurora:studio",
            "Aurora Ayarlar Stüdyosu",
            "Genel bakış, tema, dock, ada ve widget ayarlarını aç",
            "Studio",
        ),
        mk(
            "aurora:studio:themes",
            "Temalar ve Optik Stüdyo",
            "Renk paleti, cam materyali, bulanıklık ve ikon stilleri",
            "> tema ayar",
        ),
        mk(
            "aurora:studio:dock",
            "Dock ve Kabuk Ayarları",
            "Dock mimarisi, yerleşim, boyut, kenar ve hareketler",
            "> dock ayar",
        ),
        mk(
            "aurora:studio:widgets",
            "Widget Galerisi (66+23)",
            "Dock ve masaüstü widgetlarını ekle, özelleştir",
            "> widget galeri",
        ),
        mk(
            "aurora:studio:island",
            "Dinamik Ada Ayarları",
            "Ada görünümü, hover açılış, gizlilik ve bildirimler",
            "> ada ayar",
        ),
        mk(
            "aurora:studio:tools",
            "Araçlar ve Gizlilik",
            "Pano kasası, kısayollar, OCR, GIF ve gizlilik kontrolleri",
            "> arac ayar",
        ),
        mk(
            "aurora:studio:system",
            "Sistem ve Kurtarma",
            "Başlangıç, yedekleme, tanı ve görev çubuğu kurtarma",
            "> sistem",
        ),
        // Tools & Overlays
        mk(
            "aurora:widgets-edit",
            "Masaüstü Widget Düzenleme Modu",
            "Widgetları taşı, boyutlandır, tema değiştir veya sil",
            "> duzenle",
        ),
        mk(
            "aurora:ocr",
            "OCR Metin Yakala",
            "Ekrandan bölge seçip metni panoya kopyala",
            "> ocr",
        ),
        mk(
            "aurora:eyedropper",
            "Renk Seçici (Pipette)",
            "Ekrandaki herhangi bir pikselin HEX rengini al",
            "> renk",
        ),
        mk(
            "aurora:gif",
            "GIF Kaydedici",
            "Ekrandan seçilen alanı 10 FPS animasyonlu GIF kaydet",
            "> gif",
        ),
        mk(
            "aurora:clipboard",
            "Pano Kasası",
            "Son kopyalanan metin ve görselleri ara ve yönet",
            "> pano",
        ),
        mk(
            "aurora:qr-share",
            "LAN QR AirDrop Paylaş",
            "Dosya seçip yerel ağda QR kod ile telefona gönder",
            "> qr",
        ),
        mk(
            "aurora:calendar",
            "Takvim ve Ajanda",
            "Aylık takvim, günlük notlar ve hızlı görevleri aç",
            "> takvim",
        ),
        mk(
            "aurora:control-center",
            "Kontrol Merkezi",
            "Wi-Fi, Bluetooth, ses, parlaklık ve bildirim panelini aç",
            "> kontrol",
        ),
        mk(
            "aurora:notifications",
            "Bildirim Merkezi",
            "Windows bildirim geçmişini görüntüle ve yönet",
            "> bildirim",
        ),
        // Quick Controls & Focus
        mk(
            "aurora:focus",
            "Odak Modunu Aç / Kapat",
            "Bildirimleri sustur ve kesintisiz çalış",
            "> odak",
        ),
        mk(
            "aurora:keep-awake",
            "Uyanık Kal (Caffeine)",
            "Ekranın ve sistemin uykuya geçmesini önle",
            "> uyanik",
        ),
        mk(
            "aurora:theme",
            "Sonraki Temaya Geç",
            "Bir sonraki Aurora Crystal v9 tema paketini uygula",
            "> tema",
        ),
        mk(
            "aurora:toggle-mute",
            "Sesi Sustur / Aç",
            "Ana ses çıkışını anında kapat veya aç",
            "> sessiz",
        ),
        mk(
            "aurora:toggle-mic",
            "Mikrofonu Sustur / Aç",
            "Varsayılan mikrofon girişini anında sustur/aç",
            "> mic",
        ),
        mk(
            "aurora:timer:25",
            "25 Dk Pomodoro Başlat",
            "Klasik odak zamanlayıcısını başlat",
            "> timer 25",
        ),
        mk(
            "aurora:timer:50",
            "50 Dk Derin Çalışma",
            "Uzun derin çalışma zamanlayıcısını başlat",
            "> timer 50",
        ),
        // Shell & Power
        mk(
            "aurora:self-heal",
            "Kabuk ve AppBar Yenile",
            "Dock hizalamasını, ikonları ve temayı tazele",
            "> yenile",
        ),
        mk(
            "aurora:dock-autohide",
            "Dock Otomatik Gizle Aç / Kapat",
            "Her zaman görünür veya otomatik gizli moda geç",
            "> gizle",
        ),
        mk(
            "aurora:check-updates",
            "Güncellemeleri Kontrol Et",
            "GitHub üzerinden yeni Aurora sürümünü denetle",
            "> guncelle",
        ),
        mk(
            "aurora:lock",
            "Ekranı Kilitle",
            "Oturum · Windows oturumunu hemen kilitle",
            "Win+L kilit lock oturum güç",
        ),
        mk(
            "aurora:sleep",
            "Uyku Modu",
            "Güç · Bilgisayarı düşük güç uyku moduna al",
            "> sleep uyku güç",
        ),
        mk(
            "aurora:power:shutdown",
            "Bilgisayarı Kapat",
            "Güç · Windows'u güvenli şekilde kapat (onay ister)",
            "> kapat bilgisayarı kapat shutdown power off güç",
        ),
        mk(
            "aurora:power:restart",
            "Yeniden Başlat",
            "Güç · Bilgisayarı yeniden başlat (onay ister)",
            "> yeniden başlat restart reboot güç",
        ),
        mk(
            "aurora:power:hibernate",
            "Hazırda Beklet",
            "Güç · Oturumu diske kaydedip kapat (onay ister)",
            "> hazırda beklet hibernate derin uyku güç",
        ),
        mk(
            "aurora:power:signout",
            "Oturumu Kapat",
            "Oturum · Windows oturumunu kapat (onay ister)",
            "> oturumu kapat sign out logout çıkış güç",
        ),
    ]
}
