# Project Aurora — Saf Rust Hibrit Mimari Özeti (`v8.4.0`)

## 1. Workspace Yapısı (`aurora-rs/`, 6 Crate)

```text
aurora-rs/ (6 Crate — Rust Stable + Win32 Native + Direct2D/DirectComposition + Tek Paylaşımlı WebView2)
├── crates/aurora-core/      # Modeller, 14 küratörlü WCAG AA+/AAA tema (+ eski ID takma adları, pick_readable_ink), 21 kabuk mimarisi, 8 ada stili, 19 masaüstü + 15 dock widget modeli, WorkArea hesabı, omni calc/DST/fuzzy
├── crates/aurora-storage/   # Atomik JSON tercihleri, havuzlu WAL SQLite (aurora.db, clipboard_vault.db), ön-doğrulamalı HTTPS + SHA-256 güncelleyici
├── crates/aurora-render/    # Direct3D 11 / Direct2D 1.3 / DirectComposition motoru (OCR/GIF/Snap yakalama, ikon çıkarımı + aurora-setup)
├── crates/aurora-win32/     # Native AppBar (TaskbarCreated yeniden bağlanma), CoreAudio, BrightnessController RAII Arc (DDC/CI EDID), Live Bluetooth, GSMTC, NotifyIconSettings, GetIfTable2 ağ Mbps, 3 katmanlı AI kota, pano gizliliği, OCR/GIF/QR
├── crates/aurora-app/       # Ana kabuk konağı (`aurora.exe`), tek paylaşımlı WebView2 (`https://aurora.local/`), ui/shared/{tokens.css,common.js,omni.js}, Watchdog & Crown/Dock/Widgets UI
└── crates/aurora-setup/     # Tek dosya (~3.7 MB) zstd-19 gömülü atomik retry sıfır-UAC kurulum & kaldırma sihirbazı
```

## 2. Paylaşımlı UI Temeli & Yüzey Tasarım Sistemi

- **Paylaşımlı UI Modülleri (`aurora-app/ui/shared/`):**
  - `tokens.css`, `common.js` (`AuroraCommon`) ve `omni.js` (`AuroraOmni`) dosyaları Crown, Dock ve Masaüstü Widget yüzeyleri tarafından ortak kullanılır; tekrarlanan tema/yardımcı/arama kodu tekleştirilmiştir.
  - `AuroraOmni`, `eval()` içermeyen özyinelemeli-iniş (recursive-descent) matematik ayrıştırıcısı, birim/döviz dönüşümü, DST uyumlu dünya saatleri ve hızlı komutları tek merkezde sunar.
  - Tüm WebView2 sayfaları katı `Content-Security-Policy` (`default-src 'self' https://aurora.local data: blob:`) başlığı ile yüklenir.
- **21 Kabuk Mimarisi + 8 Dinamik Ada Stili + 14 WCAG AA+/AAA Tema:**
  - 6 temel (`Tahoe Cam`, `Fluent Mica`, `Linear Stüdyo`, `Arc Bölünmüş`, `Braun Atölye`, `Zen Hayalet`), 5 UX mimarisi (`Üçlü Ada`, `Kürsü Raf`, `Yarımada Sekme`, `Mekanik Tuş`, `Komut Rayı`) ve 10 deneysel/yenilikçi (`Manyetik Boncuklar`, `Origami Prizma`, `Vinil Pikap`, `Ufuk Şeridi`, `Aurora Hale`, `Bento Tuğlalar`, `Leica Kadran`, `Kinetik Dalga`, `Yüzen Kartlar`, `Neon Monoray`) mimari (emekliye ayrılan eski kimlikler otomatik göç edilir) + 8 Dinamik Ada stili.
  - 14 küratörlü tema (`aurora-glass-dark`, `aurora-glass-light`, `obsidian-pro-dark`, `mono-matrix-dark`, `aurora-flow-dark`, `nebula-dark`, `nordic-frost-light`, `warm-latte-light`, `midnight-emerald-dark`, `sunset-kyoto-dark`, `oled-obsidian-dark`, `aurora-high-contrast`, `frosted-quartz-light`, `alabaster-mist`) eski tema kimlikleri için geriye dönük takma ad desteği (`canonical_theme_id`) ve `pick_readable_ink` kesin WCAG kontrast seçimiyle çalışır.
- **19 Masaüstü Widget'ı & 15 Dock Widget'ı:**
  - Masaüstü (`widgets.html`): Çoklu monitör widget monitör seçicisi (`widgetsMonitorId`), etkileşimli aylık takvim, widget başına bağımsız geri sayım yapılandırması, Open-Meteo şehir arama, 3 katmanlı dürüst AI kota telemetrisi (`API Canlı` / `CLI Log` / `API Bağlı` / `Sayaç`).
  - Dock (`dock.html`): Yatay (`Alt`) ve dikey (`Sol`/`Sağ`) Dock kenarlarında da çalışan 15 sürükle-bırak widget + canlı `GetIfTable2` (NDIS filtre katmanlarını hariç tutan) ağ Mbps telemetrisi.

## 3. Güvenlik, Kararlılık & Temel Mimari İlkeler

- **WebView2 Dayanıklılık & Gezinti Kilidi (`webview_host.rs`, `main.rs`):** `ProcessFailed` olayında hız sınırlı otomatik yüzey yeniden oluşturma; `NavigationStarting` ve `NewWindowRequested` üzerinden yalnızca `https://aurora.local/` ve `about:blank` izniyle harici gezinti ve popup kilitlemesi.
- **XSS-to-RCE Kapanışı & Gizlilik Sertleştirmesi (`bridge.rs`, `hooks_and_overlays.rs`, `ai_quota.rs`):**
  - `runOmniCommand` hızlı kabuk komutları genel `launchApp`/`openWebUrl` yollarından ayrılmıştır; yedek geri yüklemelerinde `sanitize_backup_bundle` tüm kimlikleri, URL'leri, kısayolları ve dosya yollarını temizler.
  - AI API anahtarları Windows **DPAPI** (`CryptProtectData` / `CryptUnprotectData`) ile korunur; pano izleyici `ExcludeClipboardContentFromMonitorProcessing` ve `CanIncludeInClipboardHistory=0` işaretli parola yöneticisi/gizli kopyaları `clipboard_vault.db`'ye almaz.
- **Donanım & Explorer Kurtarma (`brightness.rs`, `appbar.rs`):** `BrightnessController` RAII `Arc` ile yaşam döngüsü güvenliği sağlar; `explorer.exe` yeniden başladığında `TaskbarCreated` mesajı yakalanarak `reattach_after_explorer_restart` ile AppBar rezervasyonu ve görev çubuğu gizlemesi otomatik yenilenir.
- **Sıfır .NET & Tek Paylaşımlı WebView2 Renderer:** MSVC x64 derlemelerinde 0 harici DLL (GNU derlemelerinde `WebView2Loader.dll` tek kurulum ikilisine gömülür); Crown (`surface=0`), çoklu monitör Dock (`dock.html`) ve `HWND_BOTTOM` Masaüstü Widget yüzeyi (`widgets.html`) tek WebView2 ortamını paylaşır (`--process-per-site`).
- **Piksel Kesin Tıklama Geçirgenliği (`SetWindowRgn`), Kilitlenmez Girdi & Acil Kurtarma:** `ResizeObserver` tabanlı `SetWindowRgn` ile boş pikseller `%100` geçirgendir; `AttachThreadInput` kullanılmaz; `explorer.exe` yamalanmaz; `aurora.exe --restore-taskbar`, `aurora.exe --safe-mode` ve Watchdog (<100 ms) her senaryoda Windows görev çubuğunu korur.
