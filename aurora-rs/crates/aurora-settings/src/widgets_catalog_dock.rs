//! Complete 65-widget Dock & Dynamic Island catalog metadata (`16 + 12 + 8 + 14 + 10 + 5`).

use aurora_render::IconKind as I;

use crate::widgets_catalog::{entry as w, WidgetCatalogEntry, WidgetGalleryFilter as F};

/// Complete 65-widget Dock & Dynamic Island catalog matching Project Aurora v9.0.
pub const DOCK_WIDGET_CATALOG: &[WidgetCatalogEntry] = &[
    // ── Core 16 Aurora Migrated (42 variants) ──
    w(
        ("clock", "Saat ve Tarih", "Clock & Date"),
        (F::Core, I::Clock),
        (true, "Her zaman", 7),
    ),
    w(
        ("media", "Medya Çalar", "Media Player"),
        (F::Core, I::Headphones),
        (true, "Her zaman", 10),
    ),
    w(
        ("quick-tools", "Hızlı Araçlar", "Quick Tools"),
        (F::Core, I::Bolt),
        (false, "Her zaman", 2),
    ),
    w(
        ("volume-slider", "Ses Kaydırıcı", "Volume Slider"),
        (F::Core, I::Volume),
        (false, "Her zaman", 2),
    ),
    w(
        (
            "brightness-slider",
            "Parlaklık (DDC/CI)",
            "Brightness DDC/CI",
        ),
        (F::Core, I::Sun),
        (false, "Her zaman", 2),
    ),
    w(
        ("mic-privacy", "Mikrofon Gizlilik", "Mic Privacy LED"),
        (F::Core, I::Mic),
        (false, "Mikrofon aktif", 2),
    ),
    w(
        ("desktops", "Sanal Masaüstleri", "Virtual Desktops"),
        (F::Core, I::Desktop),
        (false, "Her zaman", 2),
    ),
    w(
        ("weather", "Hava Durumu", "Weather"),
        (F::Core, I::Cloud),
        (true, "Her zaman", 2),
    ),
    w(
        ("ai-quota", "AI Kota Özeti", "AI Quota Summary"),
        (F::Core, I::Sparkles),
        (false, "Kota < %25", 3),
    ),
    w(
        ("battery", "Pil ve Şarj", "Battery Status"),
        (F::Core, I::Battery),
        (false, "Pil mevcut", 3),
    ),
    w(
        ("system", "CPU / RAM Monitör", "CPU & RAM Monitor"),
        (F::Core, I::Activity),
        (false, "Her zaman", 4),
    ),
    w(
        ("network", "Ağ Hızı (Mbps)", "Network Speed"),
        (F::Core, I::Globe),
        (false, "Ağ aktif", 1),
    ),
    w(
        ("pomodoro", "Pomodoro Zamanlayıcı", "Pomodoro Timer"),
        (F::Core, I::Coffee),
        (false, "Her zaman", 2),
    ),
    w(
        ("market", "Döviz ve Piyasa", "Market Ticker"),
        (F::Core, I::Activity),
        (false, "Her zaman", 1),
    ),
    w(
        ("clipboard", "Pano Kasası", "Clipboard Vault"),
        (F::Core, I::Clip),
        (false, "Her zaman", 1),
    ),
    w(
        ("keyboard-layout", "Klavye Düzeni", "Keyboard Layout"),
        (F::Core, I::Keyboard),
        (false, "Her zaman", 4),
    ),
    // ── System & Hardware (12) ──
    w(
        ("gpu-stats", "GPU / VRAM / Isı", "GPU Utilization"),
        (F::System, I::Activity),
        (false, "Her zaman", 2),
    ),
    w(
        ("disk-io", "Disk Okuma/Yazma", "Disk I/O"),
        (F::System, I::Layers),
        (false, "Her zaman", 1),
    ),
    w(
        ("storage-space", "Depolama Alanı", "Storage Free Space"),
        (F::System, I::Folder),
        (false, "Her zaman", 1),
    ),
    w(
        ("thermal-sensor", "Termal Sensör", "Thermal Sensor"),
        (F::System, I::Activity),
        (false, "Sensör mevcut", 1),
    ),
    w(
        ("power-mode", "Güç Planı", "Power Plan"),
        (F::System, I::Power),
        (false, "Her zaman", 1),
    ),
    w(
        ("keep-awake", "Uyanık Tut", "Keep Awake"),
        (F::System, I::Coffee),
        (false, "Her zaman", 1),
    ),
    w(
        ("lock-leds", "Caps / Num LED", "Lock Key LEDs"),
        (F::System, I::Keyboard),
        (false, "Tuş aktif", 1),
    ),
    w(
        ("audio-output", "Ses Çıkış Seçici", "Audio Output"),
        (F::System, I::Volume),
        (false, "Her zaman", 1),
    ),
    w(
        ("active-window", "Aktif Pencere", "Active Window Pill"),
        (F::System, I::Monitor),
        (false, "Her zaman", 1),
    ),
    w(
        ("uptime", "Çalışma Süresi", "Session Uptime"),
        (F::System, I::Clock),
        (false, "Her zaman", 1),
    ),
    w(
        ("screen-time", "Ekran Süresi", "Screen Time"),
        (F::System, I::Activity),
        (false, "Her zaman", 1),
    ),
    w(
        ("screenshot-tool", "OCR / Ekran Aracı", "OCR & Capture"),
        (F::System, I::Scissors),
        (false, "Her zaman", 1),
    ),
    // ── Network & Connectivity (8) ──
    w(
        ("wifi-signal", "Wi-Fi Sinyal", "Wi-Fi Signal"),
        (F::Network, I::Wifi),
        (false, "Wi-Fi aktif", 1),
    ),
    w(
        ("vpn-status", "VPN / WireGuard", "VPN Status"),
        (F::Network, I::Lock),
        (false, "VPN aktif", 1),
    ),
    w(
        ("local-ip", "Yerel LAN IP", "Local IP Copy"),
        (F::Network, I::Globe),
        (false, "Ağ aktif", 1),
    ),
    w(
        ("ping-watch", "Gecikme (Ping)", "Ping Watch"),
        (F::Network, I::Activity),
        (false, "Ağ aktif", 1),
    ),
    w(
        ("bt-battery-chip", "Bluetooth Pil", "BT Battery Chip"),
        (F::Network, I::Bluetooth),
        (false, "BT pil mevcut", 1),
    ),
    w(
        ("bt-quick", "Bluetooth Hızlı", "BT Quick Connect"),
        (F::Network, I::Bluetooth),
        (false, "Her zaman", 1),
    ),
    w(
        ("hotspot-status", "Hotspot / Uçak", "Hotspot Status"),
        (F::Network, I::Wifi),
        (false, "Aktifken", 1),
    ),
    w(
        ("dns-link", "DNS Bağlantısı", "DNS Link"),
        (F::Network, I::Globe),
        (false, "Her zaman", 1),
    ),
    // ── Developer & 9 AI Quota Providers (14) ──
    w(
        ("git-branch", "Git Dal & Durum", "Git Branch"),
        (F::DeveloperAi, I::Layers),
        (false, "Repo açık", 1),
    ),
    w(
        ("wsl-docker", "WSL / Docker Nabız", "WSL & Docker"),
        (F::DeveloperAi, I::Bolt),
        (false, "Konteyner", 1),
    ),
    w(
        ("port-watch", "Localhost Portları", "Port Listener"),
        (F::DeveloperAi, I::Globe),
        (false, "Port dinliyor", 1),
    ),
    w(
        ("ci-status", "Derleme / CI Durumu", "Build & CI Pill"),
        (F::DeveloperAi, I::Check),
        (false, "Opt-in", 1),
    ),
    w(
        ("dev-hash-epoch", "Epoch / UUID Aracı", "Epoch & UUID"),
        (F::DeveloperAi, I::Copy),
        (false, "Her zaman", 1),
    ),
    w(
        ("local-ai-pulse", "Yerel AI (Ollama)", "Local AI Pulse"),
        (F::DeveloperAi, I::Sparkles),
        (false, "Ollama aktif", 1),
    ),
    w(
        ("ai-claude", "Claude Kotası", "Claude Quota"),
        (F::DeveloperAi, I::Sparkles),
        (false, "Kota < %30", 2),
    ),
    w(
        ("ai-codex", "Codex Kotası", "Codex Quota"),
        (F::DeveloperAi, I::Sparkles),
        (false, "Kota < %30", 2),
    ),
    w(
        ("ai-gemini", "Gemini Kotası", "Gemini Quota"),
        (F::DeveloperAi, I::Sparkles),
        (false, "Kota < %30", 2),
    ),
    w(
        ("ai-copilot", "Copilot Kotası", "Copilot Quota"),
        (F::DeveloperAi, I::Sparkles),
        (false, "Kota < %30", 2),
    ),
    w(
        ("ai-opencode", "OpenCode Kotası", "OpenCode Quota"),
        (F::DeveloperAi, I::Sparkles),
        (false, "Kota < %30", 2),
    ),
    w(
        ("ai-cursor", "Cursor Kotası", "Cursor Quota"),
        (F::DeveloperAi, I::Sparkles),
        (false, "Kota < %30", 2),
    ),
    w(
        ("ai-deepseek", "DeepSeek Kotası", "DeepSeek Quota"),
        (F::DeveloperAi, I::Sparkles),
        (false, "Kota < %30", 2),
    ),
    w(
        ("ai-openai", "OpenAI Kotası", "OpenAI Quota"),
        (F::DeveloperAi, I::Sparkles),
        (false, "Kota < %30", 2),
    ),
    w(
        ("ai-anthropic", "Anthropic API", "Anthropic API"),
        (F::DeveloperAi, I::Sparkles),
        (false, "Kota < %30", 2),
    ),
    // ── Productivity & Time (10) ──
    w(
        ("world-clock", "Dünya Saatleri", "World Clock"),
        (F::Productivity, I::Globe),
        (false, "Her zaman", 2),
    ),
    w(
        ("day-progress", "Gün İlerlemesi", "Day Progress"),
        (F::Productivity, I::Clock),
        (false, "Her zaman", 1),
    ),
    w(
        ("year-progress", "Yıl İlerlemesi", "Year Progress"),
        (F::Productivity, I::Calendar),
        (false, "Her zaman", 1),
    ),
    w(
        ("stopwatch", "Kronometre", "Stopwatch"),
        (F::Productivity, I::Clock),
        (false, "Her zaman", 1),
    ),
    w(
        ("countdown-chip", "Geri Sayım", "Countdown Chip"),
        (F::Productivity, I::Calendar),
        (false, "Her zaman", 1),
    ),
    w(
        ("scratchpad-chip", "Hızlı Notlar", "Quick Scratchpad"),
        (F::Productivity, I::Note),
        (false, "Her zaman", 1),
    ),
    w(
        ("color-swatch", "Renk Pipeti", "Color Swatch"),
        (F::Productivity, I::Pipette),
        (false, "Her zaman", 1),
    ),
    w(
        ("meeting-next", "Sonraki Toplantı", "Next Meeting"),
        (F::Productivity, I::Calendar),
        (false, "Toplantı", 1),
    ),
    w(
        ("folder-pin", "Klasör Sabitleme", "Pinned Folder"),
        (F::Productivity, I::Folder),
        (false, "Her zaman", 1),
    ),
    w(
        ("hydration-habit", "Su / Alışkanlık", "Habit Counter"),
        (F::Productivity, I::Coffee),
        (false, "Her zaman", 1),
    ),
    // ── Media & Ambience (5) ──
    w(
        ("mini-spectrum", "Mini Spektrum", "Mini Spectrum"),
        (F::Media, I::Activity),
        (false, "Medya aktif", 1),
    ),
    w(
        ("album-companion", "Albüm Kapağı", "Album Companion"),
        (F::Media, I::Headphones),
        (false, "Medya aktif", 1),
    ),
    w(
        ("ambient-mixer", "Odak Ses Mikseri", "Ambient Mixer"),
        (F::Media, I::Volume),
        (false, "Her zaman", 1),
    ),
    w(
        ("wallpaper-quick", "Duvar Kağıdı", "Wallpaper Switch"),
        (F::Media, I::Palette),
        (false, "Her zaman", 1),
    ),
    w(
        ("sun-arc", "Gün Işığı Yayı", "Daylight Arc"),
        (F::Media, I::Sun),
        (false, "Her zaman", 1),
    ),
];
