<div align="center">
  <img src="assets/aurora-icon.png" alt="Project Aurora Logo" width="112" height="112" />
  <h1>✦ Project Aurora v9.0 Pure Native</h1>
  <p><strong>Windows 11 için %100 Saf Native GPU (Direct3D 11 · Direct2D 1.3 · DirectWrite · WinRT Composition) Masaüstü Kabuğu, 89 Yerel Widget &amp; Aurora Crystal v9 Stüdyosu</strong></p>
  <p>
    <a href="https://github.com/MuharremDidici/ProjectAurora/releases/latest">
      <img src="https://img.shields.io/github/v/release/MuharremDidici/ProjectAurora?style=flat-square&color=10B981&label=S%C3%BCr%C3%BCm%20v9.1.2" alt="Latest Release" />
    </a>
    <img src="https://img.shields.io/badge/Motor-%25100%20Saf%20Native%20Rust%20GPU-F97316?style=flat-square" alt="Pure Native Rust GPU Engine" />
    <img src="https://img.shields.io/badge/WebView2%20%2F%20Chromium-0%20S%C3%BCre%C3%A7-06B6D4?style=flat-square" alt="Zero WebView2" />
    <img src="https://img.shields.io/badge/Bo%C5%9Fta%20CPU-%250.029%20%7C%200%20WebView2-6366F1?style=flat-square" alt="Ultra Low CPU" />
    <img src="https://img.shields.io/badge/G%C3%BCvenlik-S%C4%B1f%C4%B1r%20UAC%20%7C%20asInvoker-22C55E?style=flat-square" alt="Zero UAC" />
    <img src="https://img.shields.io/badge/Kurulum-4.48%20MiB%20Tek%20Dosya-38BDF8?style=flat-square" alt="4.48 MiB Installer" />
  </p>
</div>

**Project Aurora v9.0 Pure Native**, Windows 11 için **sıfır WebView2**, **sıfır Chromium**, **sıfır HTML/CSS/JS** ve **sıfır .NET** içeren **11-crate Saf Rust GPU motoru** (`Direct3D 11 + Direct2D 1.3 + DirectWrite + DirectComposition + WinRT Windows.UI.Composition`) üzerinde çalışan yeni nesil masaüstü kabuğudur. Yönetici izni (**UAC**) gerektirmez (`asInvoker`), `explorer.exe`'ye enjekte olmaz, üç katmanlı görev çubuğu kurtarma güvenliği sunar ve **66 Dock/Ada + 23 Masaüstü = 89 yerel GPU widget'ını** tek işlem altında çalıştırır.

---

## Gerçek Canlı Windows 11 Performans Ölçümleri (`v2.5.1` → `v8.4.9` → `v9.0.0 Pure Native`)

*`v9.0.0` ölçüm ortamı: Windows 11 x64 (`Build 26320`, `2560×1440 @ 165 Hz`, Intel Core i7-12700H 20T, NVIDIA GeForce RTX 3070 Ti Laptop GPU — sürücü `32.0.15.9186`), `aurora-rs\target\release\aurora.exe` üzerinde `aurora-xtask bench` ile 8 sn kararlı pencere ölçümleri ve `QueryWorkingSetEx` sayfa tablosu profili.*

| Metrik | `v2.5.1` (.NET 10 + Çoklu WebView2) | `v8.4.9` (Rust + 1 Paylaşımlı WebView2) | **`v9.0.0` Pure Native (Standart)** | **`v9.0.0` Pure Native (89 Canlı Widget)** |
| --- | ---: | ---: | ---: | ---: |
| **`msedgewebview2.exe` Süreçleri** | Çoklu Chromium süreci | 1 paylaşımlı ortam (~45 MB) | **0 süreç (`0.00 MB`)** | **0 süreç (`0.00 MB`)** |
| **Gömülü HTML/CSS/JS & Disk Önbelleği** | WebView2 + `cache/ui/` | `1.66 MB` + `cache/wv2_rs/` | **0 bayt** | **0 bayt** |
| **Boşta CPU (Ölçüm)** | `%0.71` | `%0.052` | **`%0.0293`** *(1.8× düşük)* | **`%0.1465`** *(89 canlı telemetri)* |
| **Görev Yöneticisi Özel RAM (Private WS)** | `490.1 MB` | `~53.0 MB` toplam | **`17.13 MB`** *(~3.1× hafif)* | **`27.23 MB`** *(+10.10 MB / 89 widget)* |
| **Toplam WorkingSet (Paylaşımlı OS/GPU DLL Dahil)\*** | `490.1 MB` | `53.0 MB` (`aurora.exe` 8.0 MB) | **`60.18 MB`** *(`43.51 MB` paylaşımlı DLL)* | **`74.24 MB`** *(oturmuş walk `72.10 MB`)* |
| **Açık Çekirdek Tutamaçları (Handles)** | — | — | **`575`** | **`597`** *(+22 tutamaç / 89 widget)* |
| **İlk Kareye Açılış Süresi (D3D11)** | `~900 ms` | Crown `40 ms` · Dock `72 ms` *(ortam sonrası)* | **`348.37 ms`** *(soğuk süreç)* | **`266.25 ms`** *(sıcak OS önbellek)* |
| **Ayarlar Stüdyosu Kapalıyken RAM** | Sürekli DOM'da | Paylaşımlı WebView2 içinde | **`0.00 MB`** *(ayrı `--studio` süreci)* | **`0.00 MB`** |
| **Yayın İkili & Tek Dosya Kurulum** | `92.4 MB` kurulum | `8.86 MiB` exe · `~3.7–3.98 MiB` kurulum | **`8.94 MiB` `aurora.exe`** | **`4.48 MiB` `aurora-setup.exe`** (`zstd -19`) |

> \* **Şeffaf Donanım Notu:** `v9.0.0` testleri harici **NVIDIA RTX 3070 Ti** (`dGPU`) sisteminde yapılmıştır; `QueryWorkingSetEx` sayfa analizi `60.39 MB` toplam WorkingSet'in **`43.51 MB`'ının (%72.1)** Windows ve diğer GPU uygulamalarıyla paylaşılan salt-okunur OS/NVIDIA sürücü DLL sayfaları (`nvwgf2umx.dll`, `nvgpucomp64.dll`, `d2d1`/`d3d11`/`DWrite`/`dcomp`) olduğunu doğrular. Görev Yöneticisi'nin raporladığı gerçek **Özel RAM yalnızca `17.13 MB`**'tır; **89 canlı widget** aynı anda açıldığında toplam ek bellek artışı yalnızca **`+10.10 MB`** (~`116 KB`/widget) ve ek tutamaç sayısı yalnızca **`+22`**'dir.

---

## v9.0 Pure Native — Ekran Görüntüleri (Doğrudan Direct2D / GPU Çıktıları)

<table>
  <tr>
    <td colspan="2" align="center">
      <strong>8 Özgün Project Aurora İmza Teması &amp; Saf Direct2D Prosedürel Duvar Kağıdı Paketleri</strong><br />
      <img src="docs/screenshots/v9_aurora_signature_themes_showcase.png" alt="8 Original Project Aurora Signature Themes" />
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <strong>Tahoe Liquid Glass Yüzen Dock — Snell Prizma Kenar &amp; 6 İkon Görünümü</strong><br />
      <img src="docs/screenshots/v9_floating_dock_tahoe_dark.png" alt="Tahoe Liquid Glass Floating Dock" />
    </td>
    <td width="50%" align="center">
      <strong>Dinamik Ada (Aurora Crown) &amp; Simetrik 2 Sütunlu Kontrol Merkezi</strong><br />
      <img src="docs/screenshots/v9_dynamic_island_control.png" alt="Dynamic Island Control Center" />
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <strong>5-Tema Optik Kıyaslama — Porcelain Silk · Tahoe · OLED · Braun · High Contrast</strong><br />
      <img src="docs/screenshots/v9_theme_comparison_strip.png" alt="5-Theme Optical Comparison" />
    </td>
    <td width="50%" align="center">
      <strong>21 Kabuk Mimarisi, 8 Ada Silueti &amp; Donanım OSD HUD</strong><br />
      <img src="docs/screenshots/v9_dock_styles_and_islands.png" alt="21 Shell Architectures and 8 Island Silhouettes" />
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <strong>Birleşik Tasarım Stüdyosu (Üst) — Canlı Sahne, Dock Şekli &amp; İmza (8) Duvar Kağıdı</strong><br />
      <img src="docs/screenshots/v9_settings_studio_dark.png" alt="Unified Design Studio Top View" />
    </td>
    <td width="50%" align="center">
      <strong>Birleşik Tasarım Stüdyosu — Bağımsız Renk Özelleştirici, Gerçek GPU Bulanıklık &amp; Kontrast</strong><br />
      <img src="docs/screenshots/v9_design_studio_colors_glass.png" alt="Unified Design Studio Colors and Glass Controls" />
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <strong>İsteğe Bağlı Ayarlar Stüdyosu (Porcelain Silk Açık) — Sıfır Karmaşa Satırları</strong><br />
      <img src="docs/screenshots/v9_settings_studio_porcelain_light.png" alt="Settings Studio Porcelain Light" />
    </td>
    <td width="50%" align="center">
      <strong>OmniSearch Satır İçi Güç Onayı &amp; Tam Kaydırma (27+ Komut)</strong><br />
      <img src="docs/screenshots/v9_omnisearch_confirm.png" alt="OmniSearch Inline Power Confirmation" />
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <strong>66 Yerel Dock/Ada Widget Kataloğu — Tek GPU Yüzeyinde Tabular Çipler</strong><br />
      <img src="docs/screenshots/v9_widgets_65_catalog.png" alt="66 Native Dock Widgets Catalog" />
    </td>
    <td width="50%" align="center">
      <strong>23 Masaüstü Widget Atölyesi — Koyu &amp; Porselen Açık Katmanlar</strong><br />
      <img src="docs/screenshots/v9_desktop_widgets_atelier.png" alt="23 Desktop Widgets Atelier" />
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <strong>10 Lüks Dock Medya Stili — Çalıyor (Canlı Kapak) &amp; Boşta Her Zaman Görünür</strong><br />
      <img src="docs/screenshots/v9_dock_media_styles.png" alt="10 Luxury Dock Media Styles" />
    </td>
    <td width="50%" align="center">
      <strong>10 Saatçilik Masaüstü Saati — SBB, Kronograf, Nixie, LED Matris, Güneş Ufku</strong><br />
      <img src="docs/screenshots/v9_desktop_clocks_horology.png" alt="10 Horological Desktop Clock Styles" />
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <strong>Dinamik Ada 3 Seçenekli Sürükle-Bırak — Süper Raf · LAN QR · Hızlı Dönüştür</strong><br />
      <img src="docs/screenshots/v9_crown_drop_3zones.png" alt="Dynamic Island 3-Zone Drop Chooser" />
    </td>
    <td width="50%" align="center">
      <strong>Genişletilmiş Masaüstü Widget Stil Galerisi (14 Yeni Stil)</strong><br />
      <img src="docs/screenshots/v9_desktop_styles_gallery.png" alt="Expanded Desktop Widget Styles Gallery" />
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <strong>Özel Dock WidgetDetail Açılır Panelleri (Hava · Pil · AI Kota · Medya)</strong><br />
      <img src="docs/screenshots/v9_widget_details.png" alt="Dedicated Dock WidgetDetail Panels" />
    </td>
    <td width="50%" align="center">
      <strong>Etkileşimli Takvim &amp; Ajanda + Odak Zamanlayıcısı &amp; Görevler</strong><br />
      <img src="docs/screenshots/v9_calendar_agenda.png" alt="Interactive Calendar and Agenda" />
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <strong>5 Masaüstü Medya Stili &amp; Yeni Flagship Widget'lar (Koyu &amp; Porselen Açık)</strong><br />
      <img src="docs/screenshots/v9_media_styles.png" alt="5 Desktop Media Styles and Flagship Widgets" />
    </td>
    <td width="50%" align="center">
      <strong>Saf Native OmniSearch — Canlı AST Matematik, Türkçe Bulanık Arama &amp; Komutlar</strong><br />
      <img src="docs/screenshots/v9_omnisearch_dark.png" alt="Native OmniSearch" />
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center">
      <strong>Uygulama Sağ Tık Menüsü, Windows Jump List &amp; Sistem Tepsisi</strong><br />
      <img src="docs/screenshots/v9_context_jumplist.png" alt="Context Menu and Jump Lists" width="50%" />
    </td>
  </tr>
</table>

---

## v9.0 Pure Native Öne Çıkan Yenilikler

- **%100 Saf Native GPU Motoru (`aurora-render` v2 &amp; `aurora-design`):**
  - Tek paylaşımlı `GpuContext` (`Direct3D 11 + Direct2D 1.3 + DirectWrite + DirectComposition + WIC`), `WinRT Windows.UI.Composition` canlı `HostBackdropBrush` optik cam, Rec. 709 **Adaptif Parlaklık Sınırlayıcı**, Snell (`n = 1.5`) yönlü prizma kenar ışığı ve 20 sn `dwm.exe` PID doğrulamalı **`GlassCrashGuard`** otomatik opak yedekleme.
  - Sıfır-tahsisatlı `PaintCache`, OpenType tabular rakamlı (`tnum`) + Türkçe/CJK/RTL/Emoji destekli `TextLayoutCache` (cap `512`), arka planda pişirilen 6 ikon görünümlü (`Original`, `Liquid Glass`, `Frosted`, `Monochrome`, `Squircle`, `Minimal Line`) sınırlı GPU **`IconAtlas`** (cap `256` / `<= 12 MiB`), 8 dikdörtgenli kısmi `Present1`, `DXGI_ERROR_DEVICE_REMOVED` kurtarma ve hareketsizken **0 kare** çizen VBlank `FrameScheduler`.
  - **Analitik Kapalı-Form Yay Fiziği (`aurora-core::spring`):** 60/120/144/240 Hz monitörlerde sıfır sapmalı 6 kanonik yay profili, durma anında piksel kilitleme (`snap_if_rest`) ve `SPI_GETCLIENTAREAANIMATION` azaltılmış hareket desteği.
- **Aurora Crystal v9 Görsel Dili &amp; 17 WCAG AA+/AAA Tema:**
  - *Sıfır Cam-Üstü-Cam*, *Sıfır Kart-İçinde-Kart*, *Sıfır Dekoratif Gradyan*, *Yüzey Başına Tek Vurgu* ve *2 Satırlı Çip Bütçesi* kuralları; 17 yerleşik tema (*Tahoe Liquid Glass*, *Porcelain Silk*, *Kyoto Paper*, *Alabaster Mist*, *OLED Carbon*, *Midnight Obsidian*, *Emerald Studio*, *Velvet Burgundy*, *Arctic Night*, *Braun Atelier*, *Leica Dial*, *Mono Matrix*, *High Contrast* ve eski tema takma adları).
- **66 Dock/Ada + 23 Masaüstü Yerel GPU Widget &amp; Özel Widget SDK (`aurora-widgets`):**
  - 16 klasik Aurora Dock widget'ına ek olarak Sistem/Donanım, Ağ/VPN, Geliştirici (Git/WSL/Docker/Port), **9 AI Kota Sağlayıcısı** (Claude, Codex, Gemini, Copilot, OpenCode, Cursor, DeepSeek, OpenAI, Anthropic), Üretkenlik ve Medya kategorilerinde toplam **66 Dock/Ada widget'ı** (her zaman görünür 10 lüks Dock Medya stili, 12 özel `WidgetDetail` paneli, 2 sütunlu sağ tık stil menüsü); 23 `HWND_BOTTOM` tıklama-geçirgen Masaüstü widget'ı (3–5 stil, 10 saatçilik saat, 5 medya stili, 6 yerel kabuk, 6 şablon, Undo/Redo, `Win+D` `SHELLDLL_DefView` koruması) ve deklaratif güvenli **Custom Widget SDK**.
- **İsteğe Bağlı `Frosted Mica` Ayarlar &amp; Tema Stüdyosu (`aurora-settings`):**
  - `aurora.exe --studio` ayrı süreciyle anında açılır, kapatıldığında **`0 MB`** arka plan belleği bırakır; duyarlı `1040×740 DIP` yerleşim, Türkçe/İngilizce anlık ayar araması, canlı mini Dock/Ada önizleme sahnesi, 2D HSV + gerçek zamanlı **WCAG AAA/AA** kontrast rozeti, 21 Kabuk Mimarisi &amp; 8 Ada Silueti galerisi ve 6 adımlı ilk kurulum rehberi.
- **Olay-Tabanlı İşletim Sistemi Veri Katmanı &amp; 3 Katmanlı Görev Çubuğu Güvenliği (`aurora-win32`, `aurora-storage`):**
  - `DataDemand` talep bit-maskesi, WinRT GSMTC olay izleyicisi (`MediaSessionWatcher`), CoreAudio `eCapture` mikrofon senkronu, `%0` boşta CPU `PrivacyWatcher`, gerçek `Shell_TrayWnd` `WM_COPYDATA` tepsi vekili, Windows Jump List, Microsoft Teams 10-durum rozeti, metadata-öncelikli hızlı uygulama kataloğu + ham BGRA ikon çıkarımı, DPAPI sır kasası, pano sır dışlaması, `sanitize_backup_bundle`, `WinVerifyTrust` Authenticode güncelleyici ve **3 katmanlı görev çubuğu kurtarma** (süreç içi + `<100 ms` `--watchdog-pid` + `--restore-taskbar` / `--safe-mode`).

---

## Tek Tık Kurulum &amp; Sıfır-Kayıplı Yükseltme (Windows 11 x64 — 4.48 MiB)

1. [Releases (Son Sürüm)](https://github.com/MuharremDidici/ProjectAurora/releases/latest) sayfasından **`Aurora-Kurulum-v9.1.2-x64.exe`** dosyasını indirin.
2. Çift tıklayıp **"Kurulumu Başlat"** butonuna basın — **Yönetici izni (UAC), WebView2 veya .NET gerekmez**.
3. **Eski Sürümlerden (`v2.x` ve `v8.4.x`) Yükseltme:**
   - Kurulum eski `v8.x` `WebView2Loader.dll`, `cache\ui\` ve `cache\wv2_rs\` artıklarını otomatik temizlerken `%LOCALAPPDATA%\ProjectAurora\data\` içindeki tüm ayarlarınızı, sabit uygulamalarınızı, widget yerleşiminizi, SQLite pano kasasını, profillerinizi ve DPAPI anahtarlarınızı **%100 korur**.

---

## 11-Crate Saf Rust Workspace Mimarisi (`aurora-rs/`)

```text
aurora-rs/ (11 Crate · 308 Rust dosyası · 0 WebView2 · [workspace.lints] 11/11)
├── crates/aurora-core/      # Saf Rust domain modelleri, WorkArea fiziği, AuroraOmni AST/DST/fuzzy, kapalı-form yaylar (#![forbid(unsafe_code)])
├── crates/aurora-design/    # Aurora Crystal v9 ThemeSnapshot, 17 tema, 5 optik materyal, Snell/WCAG, 21 Dock + 8 Ada, 6 IconLook (#![forbid(unsafe_code)])
├── crates/aurora-storage/   # Atomik JSON, WAL SQLite (aurora.db, clipboard_vault.db), GlassCrashGuard, backup_sanitize, WinVerifyTrust güncelleyici
├── crates/aurora-win32/     # Win32/COM/WinRT servisleri: AppBar, desktop_host, drop_target, Shell_TrayWnd proxy, CoreAudio, GSMTC watcher, DataDemand
├── crates/aurora-render/    # D3D11 + D2D 1.3 + DirectWrite + DComp + WinRT OpticalGlassHost, PaintCache, TextLayoutCache, IconAtlas, LayoutFrame
├── crates/aurora-ui/        # Saf Native Dock (21 stil + 4 hub), Crown (8 siluet + 3-seçenek drop), Flyouts, WidgetDetail, OmniSearch, OSD HUD, UIA
├── crates/aurora-widgets/   # 66 Dock/Ada + 23 Masaüstü GPU widget motoru (10 medya + 10 saat stili), DesktopCanvas, Custom Widget SDK
├── crates/aurora-settings/  # İsteğe bağlı Frosted Mica Ayarlar & Tema Stüdyosu (--studio, kapalıyken 0 MB, canlı dış senkron)
├── crates/aurora-app/       # Yalın bileşim kökü (aurora.exe, 8.94 MiB): CLI (--studio/--watchdog-pid/--safe-mode/--restore-taskbar/--bench-mode)
├── crates/aurora-setup/     # 4.48 MiB zstd-19 Saf Native D2D sıfır-UAC kurulum & kaldırma sihirbazı
└── crates/aurora-xtask/     # Otomasyon: check (fmt/clippy/test/LOC/sıfır-panic), bench (canlı Win11 ölçüm), golden (GPU PNG)
```

---

## Geliştiriciler İçin Doğrulama, Benchmark &amp; Sürüm Derleme

```powershell
# Tam kalite kapısı (fmt + clippy -D warnings + tüm testler + LOC/sıfır-panic tarayıcı)
cargo run --manifest-path .\aurora-rs\Cargo.toml -p aurora-xtask -- check

# Tüm 4 GPU crate'inden 11 yüksek-DPI altın PNG üretimi (.reports/golden/)
cargo run --manifest-path .\aurora-rs\Cargo.toml -p aurora-xtask -- golden

# Canlı Windows 11 release performans ölçümü (.reports/bench-*.json)
cargo build --manifest-path .\aurora-rs\Cargo.toml --release --bin aurora
cargo run --manifest-path .\aurora-rs\Cargo.toml -p aurora-xtask -- bench --launch .\aurora-rs\target\release\aurora.exe --duration-secs 10 --terminate -- --bench-mode

# Tek dosya zstd-19 kurulum paketi ve SHA-256 manifesti (dist/)
.\Build-Installer.ps1 -Version "9.1.2"
```

Diğer belgeler: [Mimari (ARCHITECTURE.md)](ARCHITECTURE.md) · [Tasarım Sistemi (DESIGN_SYSTEM.md)](DESIGN_SYSTEM.md) · [Yol Haritası (ROADMAP.md)](ROADMAP.md) · [ADR-014 Pure Native](docs/ADR/ADR-014-Pure-Native-Zero-WebView2-GPU-Shell.md) · [Güvenlik (SECURITY.md)](SECURITY.md) · [Gizlilik (PRIVACY.md)](PRIVACY.md) · [Görev Çubuğu Kurtarma](docs/QA/Native_Taskbar_Recovery_Guide.md) · [Kod İmzalama](docs/Kod-Imzalama-ve-Dagitim.md)
