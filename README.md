<div align="center">
  <img src="assets/aurora-icon.png" alt="Project Aurora Logo" width="112" height="112" />
  <h1>✦ Project Aurora v8.4</h1>
  <p><strong>Windows 11 için Saf Rust Motorlu Aurora OS Studio, Masaüstü Widget Motoru &amp; Kristal Görev Çubuğu</strong></p>
  <p>
    <a href="https://github.com/MuharremDidici/ProjectAurora/releases/latest">
      <img src="https://img.shields.io/github/v/release/MuharremDidici/ProjectAurora?style=flat-square&color=10B981&label=Son%20S%C3%BCr%C3%BCm" alt="Latest Release" />
    </a>
    <img src="https://img.shields.io/badge/Motor-Saf%20Rust%20%2B%201%20Payla%C5%9F%C4%B1ml%C4%B1%20WebView2-F97316?style=flat-square" alt="Hybrid Rust Engine" />
    <img src="https://img.shields.io/badge/.NET%2010-Kald%C4%B1r%C4%B1ld%C4%B1-06B6D4?style=flat-square" alt="Zero .NET" />
    <img src="https://img.shields.io/badge/Bo%C5%9Fta%20Y%C3%BCk-53%20MB%20WS%20%7C%20%250.05%20CPU-6366F1?style=flat-square" alt="Ultra Low Overhead" />
    <img src="https://img.shields.io/badge/G%C3%BCvenlik-S%C4%B1f%C4%B1r%20UAC%20%7C%20asInvoker-22C55E?style=flat-square" alt="Zero UAC" />
    <img src="https://img.shields.io/badge/Kurulum-~3.7%20MB%20Tek%20Dosya-38BDF8?style=flat-square" alt="3.7 MB Installer" />
  </p>
</div>

**Project Aurora v8.4**, Windows 11 için **.NET 10 gerektirmeyen** **6-crate Saf Rust Win32 / Direct2D motoru + tek paylaşımlı WebView2 renderer** üzerinde geliştirilmiş (MSVC x64 derlemelerinde 0 harici DLL; GNU derlemelerinde `WebView2Loader.dll` tek kurulum paketine gömülü); **yönetici izni (UAC) gerektirmeyen**, `explorer.exe`'ye dokunmayan veya DLL enjekte etmeyen, **çoklu monitör + karma DPI** destekli yeni nesil masaüstü kabuğudur.

---

## Gerçek Canlı Performans Kıyaslaması (`v2.5.1` .NET → Saf Rust Motoru)

*Ölçüm ortamı: Windows 11 x64 (`2560×1440 @ 125%` DPI), saniyeli saat, canlı pil/Bluetooth, bildirim köprüsü ve olay-tabanlı pano aktif.*

| Metrik | `v2.5.1` (C# .NET 10 + Çoklu WebView2) | **`v8.4` (Saf Rust + Tek Paylaşımlı WebView2)** | İyileşme |
| --- | ---: | ---: | ---: |
| **Çalışma Zamanı / Harici DLL** | .NET 10 (~198 MB, 220+ DLL) | **Saf Rust (MSVC: 0 harici DLL · GNU: gömülü `WebView2Loader.dll`)** | **%100 Bağımsız** |
| **Toplam WorkingSet RAM (Boşta)** | 490.1 MB | **53.0 MB** (`aurora.exe` 8.0 MB) | **9.2× Daha Düşük** |
| **Boşta CPU (Saniyeli Saat Açık)** | %0.71 | **%0.052** (`aurora.exe` %0.000) | **13.6× Daha Düşük** |
| **Arka Plan Pano & Bildirim G/Ç** | Sürekli polling | **`WM_CLIPBOARDUPDATE` + `mtime` kapılı + delta ikon IPC** | **%90+ Daha Hafif IPC** |
| **Soğuk Arayüz Hazır Süresi** | ~900 ms | **Crown 40 ms · Dock 72 ms** | **12× Daha Hızlı** |
| **Tek Dosya Kurulum Paketi** | 92.4 MB | **~3.7 MB** (`zstd -19` atomik yükseltme) | **25× Daha Küçük** |

---

## v8.4 Başlıca Yetenekler

- **Windows Senkron Mikrofon & Sıfır-CPU Gizlilik İzleyicisi (`v8.4.9`):**
  - CoreAudio `eCapture` (`eConsole` + `eCommunications`) anlık callback'leri, `AURORA_AUDIO_CTX_GUID` çift-OSD koruması, BT HFP stereo güvenliği ve boşta %0 CPU tüketen `RegNotifyChangeKeyValue` gizlilik izleyicisi (`PrivacyWatcher`) eklendi; Dock `mic-privacy` widget'ı (6 Windows durumu), Hızlı Kontroller mikrofon sürgüsü/giriş cihazı seçici çipleri ve Dinamik Ada **`Sustur`** / **`Aç`** / **`Engelli`** senkronu tamamlandı.
- **Gerçek `Shell_TrayWnd` Proxy & Anında Sistem Tepsisi Menüleri (`v8.4.8`):**
  - Eski görev çubuğu ve `Win+B`/UIA hileleri tamamen kaldırılıp görünmez gerçek `Shell_TrayWnd` `WM_COPYDATA` (`SHELLTRAYDATA`) proxy motoruna geçildi; canlı tepsi ikonları doğrudan yakalanıp **~16–39 ms** içinde hibrit `#32768` / `native_opened` geçişiyle açılır, 120 sn sıcak önbellek ve 280 ms sessiz açılış kapısı ile sıfır spinner/titreme deneyimi sunulur.
- **Yerel Sistem Tepsisi Sağ Tık Menüleri (`v8.4.7`):**
  - Dock ve Crown sistem tepsisi uygulamalarına sağ tıklandığında (veya **`⋯`** düğmesine basıldığında) canlı Win32 `#32768` / UIA menü yakalama ve çalıştırma (alt menü geçişi, kısayollar, onay/radyo durumları, Jump List yedeği) ile yönetici olarak çalıştırma, dosya konumunu açma, sabitleme, susturma, doğal menü açma ve güvenli kapatma eylemleri cam efektli `#dockTrayCtxPop` / `#crownTrayCtxPop` kartlarında sunulur.
- **Yerel Windows Jump List & Sağ Tık Uygulama Menüsü (`v8.4.6`):**
  - Alt Dock uygulama simgelerine sağ tıklandığında veya pencere önizleme kartındaki **`⋯`** düğmesine basıldığında `.customDestinations-ms` / `.automaticDestinations-ms` üzerinden Windows **Görevler** (ör. Edge *Yeni pencere*, *Yeni InPrivate penceresi*, Terminal profilleri), **Sabitlenenler**, **Sık/Son Kullanılanlar**, **Yönetici olarak çalıştır**, **Dosya konumunu aç**, sabitleme, bildirim susturma ve pencere kapatma seçenekleri sunulur.
- **Klavye Düzeni Dock Widget'ı (`v8.4.5`):**
  - Alt Dock için TSF (`ITfInputProcessorProfileMgr`) + Win32 tabanlı `keyboard-layout` micro-widget'ı eklendi; Türkçe Q (`TRQ`), Türkçe F (`TRF`), English (`ENG`) ve yüklü tüm Windows klavyeleri arasında tek tık, ikili geçiş (`split`), fare tekerleği ve açılır seçiciyle anında geçiş yapılabilir.
- **Uyku & Kilit Açma Sonrası Şeffaflık Kurtarma (`v8.4.4`):**
  - Uyku/Modern Standby uyanışı (`GUID_CONSOLE_DISPLAY_STATE` / `GUID_SESSION_DISPLAY_STATUS`), oturum kilit açma (`WM_WTSSESSION_CHANGE`), `WM_DWMCOMPOSITIONCHANGED` ve DPI değişimlerinde DWM cam çerçevesi + WebView2 `DefaultBackgroundColor` şeffaflığı ve `SetWindowRgn` bölgesi aşamalı olarak onarılarak üst Dinamik Ada (Crown) etrafında beyaz opak çerçeve kalması önlendi.
- **Uygulama İçi Otomatik Güncelleyici CDN Desteği (`v8.4.3`):**
  - `is_allowed_release_url` izin listesi GitHub'ın yeni `release-assets.githubusercontent.com` ve `github-releases.githubusercontent.com` sürüm dosyası yönlendirmelerini kapsayacak şekilde genişletildi; GitHub Releases API yedeği `assets[*].digest` alanından SHA-256 doğrulama özetini otomatik çıkarır.
- **Tam Ekran Video & AppBar Kararlılığı (`v8.4.2`):**
  - `ABN_FULLSCREENAPP` içinde görünmez AppBar slotunu gizleyen (`SWP_HIDEWINDOW`) ve çalışma alanını (`rcWork`) sıfırlayarak tam ekran tarayıcı videolarını küçülten regresyon kaldırıldı; `refit_mismatched_maximized_windows_once` ve periyodik AppBar senkronizasyonu tam ekran aktifken korunarak Chromium/Opera GX 2 adımlı geçişlerinde Dock/Crown anında gizlenir.
- **Birleşik OmniSearch & Anlık Arama Kararlılığı (`v8.4.1`):**
  - Ön-indeksli Türkçe arama, `rAF` render birleştirme, `toImageDataUri` önbelleği ve IME korumasıyla 0 gecikmeli yazma; sabit `#omnibar` geometrisi ve idempotent Win32 odak yönetimi; 30 sn TTL önbellekli yerel dosya indeksi + ayrı `aurora-bg-search` coalescing worker'ı.
- **6-Crate Saf Rust Mimarisi & Paylaşımlı UI Temeli (`v8.4.0`):**
  - Motor **6 yalın crate** (`aurora-core`, `aurora-storage`, `aurora-render`, `aurora-win32`, `aurora-app`, `aurora-setup`) üzerine sadeleştirildi ve gereksiz eski yüzey/yerleşim katmanları temizlendi.
  - Crown, Dock ve Masaüstü Widget yüzeyleri ortak `ui/shared/{tokens.css,common.js,omni.js}` temeline taşındı; birleşik özyinelemeli-iniş (`AuroraOmni`) arama motoru ve katı **Content Security Policy (CSP)** etkinleştirildi.
- **Güvenlik & Kararlılık Sertleştirmesi (`v8.4.0`):**
  - **WebView2 Koruması:** `ProcessFailed` otomatik yüzey kurtarma (hız sınırlı yeniden oluşturma), `NavigationStarting` ve `NewWindowRequested` ile `https://aurora.local/` dışı gezinti/açılır pencere kilidi.
  - **XSS-to-RCE Kapanışı & Gizlilik:** `runOmniCommand` ayrımıyla genel başlatıcıda kabuk komutu yürütülmesi engellendi; `sanitize_backup_bundle` içe aktarma temizliği, API anahtarları için Windows **DPAPI** şifrelemesi ve `ExcludeClipboardContentFromMonitorProcessing` / `CanIncludeInClipboardHistory` pano sır dışlaması uygulandı.
  - **Donanım & Kabuk Dayanıklılığı:** `BrightnessController` için RAII `Arc` yaşam döngüsü koruması ve `explorer.exe` yeniden başladığında `TaskbarCreated` üzerinden otomatik AppBar/görev çubuğu yeniden bağlanması eklendi.
- **Evrensel Dock Bildirim & Canlı Durum Rozetleri, Bildirim Geçmişi & Kabuk Dayanıklılığı (`v8.3.0`–`v8.3.5`):**
  - WhatsApp, Microsoft Teams, Discord, Slack, Telegram, Antigravity, tarayıcılar ve tüm masaüstü uygulamaları için 4 katmanlı (`wpndatabase.db` canlı `badge`, pencere başlığı okunmamış sayacı, canlı oturum `toast` takibi, `HSHELL_FLASH`) çift sayımsız Dock bildirim rozeti.
  - **Microsoft Teams Canlı Durum (Presence) Rozeti (`v8.3.5`):** Dock simgesi üzerinde 10 farklı durum için (`Çevrimiçi`, `Dışarıda`, `Meşgul`, `Toplantıda`, `Çağrıda`, `Sunum Yapıyor`, `Rahatsız Etmeyin`, `Hemen Dönecek`, `Ofis Dışında`, `Çevrimdışı`) modern durum mücevheri, toplantı/çağrıda nabız halkası, canlı hover durum hapı, önbellekli PID ile sıfır-boşta-yük takibi ve Ayarlar aç/kapa anahtarı.
  - **Uygulama Bazlı Bildirim Susturma & Kalıcı Bildirim Geçmişi (`NotificationHistory`):** Gürültülü uygulamaları genel Rahatsız Etmeyin modunu açmadan susturma, arama/uygulama filtresiyle kalıcı SQLite bildirim geçmişini görüntüleme ve tek tıkla temizleme.
  - **Çalışma Alanı Profilleri, Tam JSON Yedekleme & Tanılama:** Kalıcı SQLite `WorkspaceProfiles` yönetimi, dosya seçicili tam `AuroraBackupBundle` dışa/içe aktarımı, masaüstü widget'ları için ızgara yapışma (`Snap Grid`)/geri alma (`Undo`)/ekran içi hizalama (`Clamp`) ve yerleşik kabuk kendi kendini onarım (`Self-Heal`) araçları.
  - Windows 11 birleşik Bluetooth kulaklıklar için PnP `ContainerId` tabanlı HFP koruması & azaltılmış CoreAudio geri çağrım yenilemesi; üst bildirim kartlarında istenmeyen Dinamik Ada hover tetiklemesinin önlenmesi; sıkılaştırılmış HTTPS + SemVer + SHA-256 güncelleyici doğrulaması.

- **Boşta CPU/RAM Optimizasyonu & Sıfır-Hata Sertleştirme (`v8.2.0`):**
  - Saat-hizalı boşta çekirdek bekleme (`200–1015 ms`), `20s` imza fark-filtreli tepsi yoklaması, adaptif gizlilik yoklaması, 30 dakikada bir periyodik bellek kırpma ve üretim kodunda `0` `.unwrap()`/`panic!()`.
  - 26 benzersiz temada isim netleştirmesi (`Arktik Gece`, `Bordo Kadife`), `widgets_layout.json` Türkçe mojibake otomatik onarımı (`Yeni YÄ±l` → `Yeni Yıl`) ve satır içi JS kaçış güvenliği (`escJsAttr`).

- **Çakışmasız Dock Motoru, 8 Dock/Ada Stili & Amiral Gemisi Widget'lar (`v8.1.0`):**
  - Adaptif `fitDockZones()` yerleşim motoru, yan yana tepsi rozet/ok düzeni, gerçek kenarlıksız `clean` Dock widget'ları, `quick-tools` ve 1 tıkla Dock Tasarım seçicisi.
  - 8 özgün Dock tasarımı, 8 Dinamik Ada stili (gizlilik koruması altında dahi korunan özgün siluetler) + görsel **Ayarlar Tasarım Galerisi**, **Günlük Özet (`daily-brief`)**, **Çok Halkalı Pil (`multi-ring`)**, **Kokpit Telemetri (`cockpit`)**, **Atmosferik Hava Durumu (`atmospheric`)** ve **`atelier-showcase`** masaüstü şablonu.
- **Flagship Tasarım & 26 WCAG AA+/AAA Tema (`v8.0.0`):**
  - 6 yeni amiral gemisi tema (`OLED Karbon`, `Kyoto Kağıt`, `Arktik Gece`, `Bordo Kadife`, `Zümrüt Stüdyo`, `Alabaster Sis`) ile toplam **26 WCAG AA+/AAA tema**, geliştirilmiş açık-mod kontrastı ve Stüdyo Cam görev çubuğu + masaüstü widget'ları.
  - Yüzey başına revizyon bazlı **`iconCacheDelta` IPC** ile tekrarlı durum iletilerinde `%90+` daha küçük payload boyutu, akıllı boşta telemetri kısma, otomatik `wpn_snap` anlık görüntü temizliği ve gelişmiş **OmniSearch** (AST hesap makinesi, birim/döviz çevirici, DST uyumlu dünya saatleri, hızlı web/sistem komutları).
  - Tam çerçevesiz Dock ve Masaüstü Stüdyo Müzik Çubuğu (`0:00 —●—— 2:21` gerçek WinRT GSMTC zaman çizelgesi + canlı sürüklenebilir `mediaSeek` sarıcı, buzlu cam kontroller, ses seviyesi göstergesi).
  - İki satırlı Stüdyo Hava Durumu / Pil / CPU-RAM Dock widget'ları, başparmak topuzlu ince ses/parlaklık kaydırıcıları ve Dinamik Ada Canlı Sahne mini zaman çubuğu.

- **21 Kabuk Tasarım Mimarisi (6 Temel + 5 UX Mimarisi + 10 Deneysel/Yenilikçi):**
  - *6 Temel:* `Tahoe Cam`, `Fluent Mica`, `Linear Stüdyo` *(ultra-ince `40 px` WorkArea)*, `Arc Bölünmüş`, `Braun Atölye`, `Zen Hayalet`
  - *5 UX Mimarisi:* `Üçlü Ada`, `Kürsü Raf`, `Yarımada Sekme`, `Mekanik Tuş`, `Komut Rayı`
  - *10 Deneysel / Yenilikçi:* `Manyetik Boncuklar`, `Origami Prizma`, `Vinil Pikap`, `Ufuk Şeridi`, `Aurora Hale`, `Bento Tuğlalar`, `Leica Kadran`, `Kinetik Dalga`, `Yüzen Kartlar`, `Neon Monoray`
  — tamamı Açık/Koyu temalar ve Yatay/Dikey Dock yerleşimleriyle uyumludur (emekliye ayrılan eski mimari kimlikleri otomatik göç edilir).
- **Yeni Nesil Dinamik Ada (`Aurora Crown`) & 4 Sekmeli Canlı Sahne:**
  - **8 Ada Stili + 5 Boşta Modu:** `Sıvı Hap`, `Mac Çentik`, `İkili Kapsül`, `Ufuk Çizgisi`, `Nothing Kapsül`, `Yörünge Halka`, `Stüdyo Şerit`, `Gizli Ufuk`; boşta `Medya Ortamı`, `Otomatik Gizli`, `Hava Durumu`, `Sistem Nabzı` veya `Minimal Marka` modları.
  - **Canlı Sahne & Donanım OSD HUD:** Medya/Bluetooth/Gizlilik LED ve `Canlı Sahne · Hızlı Kontrol · Araçlar · Telemetri` sekmeleri; CoreAudio (`<2 ms`) geri çağrımı ve donanım OSD HUD.
- **Birleşik OmniSearch (`AuroraOmni`) & Gerçek Windows 11 Sistem Tepsisi:**
  - **Crown & Alt Dock Ortak Arama (`omni.js`):** Özyinelemeli-iniş (`eval`-siz) AST hesap makinesi, birim/döviz çevirici, DST uyumlu dünya saatleri, 300+ Win32/MSIX uygulama, yerel dosya ve `>` sistem komutları.
  - **Gerçek Windows 11 Sistem Tepsisi (`NotifyIconSettings`):** Arka plan tepsi uygulamaları gerçek ikonlarıyla listelenir; tıklandığında önce açık pencereye odaklanır, yoksa AUMID/EXE başlatır.
- **19 Masaüstü Widget Türü & 15 4-Bölgeli Sürükle-Bırak Dock Widget'ı:**
  - `HWND_BOTTOM` arka plan widget motoru (19 küratörlü widget türü: `Saat`, `Medya Stüdyo`, `Hava Durumu (Open-Meteo şehir arama)`, `Pil & BT Çoklu Halka`, `Sistem Kokpiti`, `Uygulama Ses Mikseri`, `Masaüstü Pano & Dosya`, `Günlük Özet`, `Etkileşimli Aylık Takvim`, `Hızlı Not`, `Görev Listesi`, `Odak Zamanlayıcı`, `Hızlı Başlatıcı`, `Piyasa & Döviz`, `Widget Başına Geri Sayım`, `Sanat Fotoğraf Çerçevesi`, `Odak Aktivite Halkaları`, `Yerel AI Monitör`, `Dürüst 3 Katmanlı AI Kota (API / CLI Log / Sayaç, DPAPI şifreli)` — çoklu monitör masaüstü widget monitör seçicisi ve boş masaüstünde `%100` tıklama geçirgenliği).
  - Yatay ve **dikey (`Sol` / `Sağ`) Dock** üzerinde `En Sol / Uyg. Solu / Uyg. Sağ / En Sağ` bölgelerine sürüklenebilen 16 Dock widget'ı (canlı `GetIfTable2` ağ Mbps hızı ve anlık klavye düzeni dahil) + 4 çoklu pencere dallanma stili (`Dendritic Küre`, `3D Yelpaze`, `Win11 Kartlar`, `Prism Arc`).
- **14 Küratörlü WCAG AA+/AAA Tema + Kesin Kontrast Mürekkep Seçimi:** Eski tema kimlikleri için geriye dönük uyumlu takma ad desteği, `pick_readable_ink` ile kesin WCAG kontrast seçimi, 2D HSV canlı özelleştirici ve duvar kağıdı vurgu rengi uyarlaması.
- **Endüstriyel Odak & Tek Tık Dış Kapanma (`v7.2.0`):**
  - `Alt+Tab` sırasında `VK_MENU` koruması ve senkron `ShowWindow` blokajı olmadan anında odak geçişi; tam ekran video algılamasında `XamlExplorerHostIslandWindow` / `MultitaskingViewFrame` istisnası.
  - Alt Tepsi dahil **tüm Dock ve Crown açılır menüleri** dışarıya veya Dock boşluğuna yapılan ilk tıklamada anında kapanır ve klavye odağını aktif pencereye geri bırakır.

---

## Ekran Görüntüleri

<table>
  <tr>
    <td width="50%" align="center">
      <strong>Liquid Glass — Kontrol &amp; Donanım</strong><br />
      <img src="docs/screenshots/theme_liquid-glass.png" alt="Liquid Glass" />
    </td>
    <td width="50%" align="center">
      <strong>Bento Silk — Porselen Açık Tema</strong><br />
      <img src="docs/screenshots/theme_bento-silk.png" alt="Bento Silk" />
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <strong>Mono Matrix — Nokta Matris &amp; 3-LED</strong><br />
      <img src="docs/screenshots/theme_mono-matrix.png" alt="Mono Matrix" />
    </td>
    <td width="50%" align="center">
      <strong>Cyber HUD — Kırpılmayan Neon &amp; Blueprint</strong><br />
      <img src="docs/screenshots/theme_cyber-prism.png" alt="Cyber HUD" />
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <strong>Stüdyo &amp; Canlı 2D HSV Renk Özelleştirici</strong><br />
      <img src="docs/screenshots/deck_studio.png" alt="Stüdyo ve 2D HSV Renk Stüdyosu" />
    </td>
    <td width="50%" align="center">
      <strong>Süper Raf, SQLite Pano &amp; LAN QR AirDrop</strong><br />
      <img src="docs/screenshots/deck_shelf.png" alt="Süper Raf ve LAN QR AirDrop" />
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <strong>Canlı Telemetri Sparkline &amp; Bildirimler</strong><br />
      <img src="docs/screenshots/deck_metrics.png" alt="Canlı Telemetri" />
    </td>
    <td width="50%" align="center">
      <strong>Yüzen Dock, Canlı OSD HUD &amp; Bildirim</strong><br />
      <img src="docs/screenshots/floating_dock_osd_toast.png" alt="Yüzen Dock, OSD ve Bildirim" />
    </td>
  </tr>
</table>

---

## Tek Tık Kurulum & Otomatik Yükseltme (Windows 11 x64 — ~3.7 MB)

1. [Releases (Son Sürüm)](https://github.com/MuharremDidici/ProjectAurora/releases/latest) sayfasından **`Aurora-Kurulum-v8.4.9-x64.exe`** dosyasını indirin.
2. Çift tıklayıp **"Kurulumu Başlat"** butonuna basın — **Yönetici izni (UAC) veya .NET kurulumu gerekmez** (~2 saniyede kurulur).
3. **Eski Sürümlerden (`v2.x` .NET ve `v3.x+` Rust) Yükseltme:**
   - Mevcut kurulumlar uygulama içi **Güncelle** butonuyla `v8.4.9`'u SHA-256 doğrulamalı olarak otomatik indirip kurar (`--update` ve `--silent` tam desteklidir).
   - `%LOCALAPPDATA%\ProjectAurora\data\` içindeki tüm ayarlarınız, sabit uygulamalarınız, widget yerleşiminiz, pano kasası ve ajandanız **%100 korunur**.

---

## Saf Rust Modüler Workspace Mimarisi (`aurora-rs/`)

```text
aurora-rs/ (6 Crate — Rust Stable + Win32 Native + Direct2D/DirectComposition + Shared WebView2)
├── crates/aurora-core/      # 21 kabuk mimarisi, 8 ada stili, 14 WCAG AA+/AAA tema + aliaslar, 19 masaüstü / 16 dock widget modeli, WorkArea fiziği, omni calc/DST/fuzzy
├── crates/aurora-storage/   # Atomik JSON, havuzlu WAL SQLite (aurora.db, clipboard_vault.db), ön-doğrulamalı HTTPS + SHA-256 güncelleyici
├── crates/aurora-render/    # Direct3D 11 / Direct2D 1.3 / DirectComposition motoru (OCR/GIF/Snap + ikon çıkarımı + aurora-setup)
├── crates/aurora-win32/     # Native AppBar (TaskbarCreated), CoreAudio, BrightnessController RAII Arc, Live BT, GSMTC, NotifyIconSettings, GetIfTable2 Mbps, DPAPI AI kota, pano gizliliği
├── crates/aurora-app/       # Hibrit Rust konağı (`aurora.exe`), tek paylaşımlı WebView2, CSP + ProcessFailed kurtarma, ui/shared/{tokens.css,common.js,omni.js}, Crown/Dock/Widgets UI
└── crates/aurora-setup/     # ~3.7 MB zstd-19 gömülü atomik retry sıfır-UAC kurulum & kaldırma sihirbazı
```

---

## Geliştiriciler İçin Derleme & Sürüm Yayınlama

```powershell
# Katı Clippy denetimi + tüm workspace birim testleri
cargo clippy --manifest-path .\aurora-rs\Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path .\aurora-rs\Cargo.toml --workspace

# Tek dosya zstd-19 kurulum paketi ve SHA-256 manifesti (dist/)
.\Build-Installer.ps1 -Version "8.4.9"
```

Diğer belgeler: [Sürüm Notları](RELEASE_NOTES.md) · [Mimari Özeti](docs/Architecture/Architecture_Overview.md) · [Kurulum & Dağıtım](docs/Product/Tek_Tik_Kurulum_ve_Dagitim_Kilavuzu.md) · [Kod İmzalama](docs/Kod-Imzalama-ve-Dagitim.md) · [Görev Çubuğu Kurtarma](docs/QA/Native_Taskbar_Recovery_Guide.md) · [ADR-013 Saf Rust](docs/ADR/ADR-013-Pure-Rust-Hybrid-Shell-Evolution.md)
