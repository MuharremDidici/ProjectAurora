# Project Aurora — Sürüm Notları

## v9.1.6
> Summary: Windows görev çubuğu standartlarında modern Aurora Crystal v9 Dock uygulama sağ tık menüsü, gerçek uygulama ikonlu kaydırılabilir Windows Jump List entegrasyonu, açık pencere denetimleri, Yönetici olarak çalıştır / Dosya konumunu aç / Özellikler kabuk eylemleri, uygulama bazlı ses kısma kapsülü ve katlanabilir Simge Görünümü seçicisi yayınlandı.

### Modern Windows Dock Uygulama Sağ Tık Menüsü & Jump List
- **Aurora Crystal v9 Uygulama Bağlam Menüsü ([jump_list_menu.rs](aurora-rs/crates/aurora-ui/src/jump_list_menu.rs), [app_context_paint.rs](aurora-rs/crates/aurora-ui/src/app_context_paint.rs), [app_context_sections.rs](aurora-rs/crates/aurora-ui/src/app_context_sections.rs), [flyouts.rs](aurora-rs/crates/aurora-ui/src/flyouts.rs), [anchor.rs](aurora-rs/crates/aurora-ui/src/anchor.rs)):** Dock uygulamalarına sağ tıklandığında tıklanabilir uygulama başlığı, uygulama bazlı ses kısma kapsülü, katlanabilir 2×3 `Simge Görünümü` seçicisi ve yumuşak mercan kapatma alt çubuğuyla modern cam bağlam menüsü oluşturuldu; koyu ve açık tema ile yüksek DPI (%150) görsel doğrulaması eklendi ([ui_golden.rs](aurora-rs/crates/aurora-ui/tests/ui_golden.rs)).
- **Gelişmiş Windows Jump List & Gerçek İkon Desteği ([jump_lists.rs](aurora-rs/crates/aurora-win32/src/jump_lists.rs), [icon_atlas.rs](aurora-rs/crates/aurora-render/src/icon_atlas.rs), [icons.rs](aurora-rs/crates/aurora-render/src/icons.rs), [vector_icons_ext.rs](aurora-rs/crates/aurora-render/src/vector_icons_ext.rs), [slow.rs](aurora-rs/crates/aurora-app/src/workers/slow.rs)):** Tüm açık pencereler, Electron/Squirrel `.lnk` kısayolları, masaüstü kısayolları ve yaygın AppID yedekleri üzerinden en fazla 4 kategori / 24 öğeye kadar gerçek 24×24 BGRA ikonlu ve kaydırılabilir Jump List akışı eklendi; 15 sn TTL önbellek, uygulamalar arası izolasyon ve asenkron yükleme sonrası otomatik pencere yeniden boyutlandırma sağlandı ([surfaces.rs](aurora-rs/crates/aurora-app/src/shell/surfaces.rs), [replies.rs](aurora-rs/crates/aurora-app/src/shell/replies.rs)).
- **Yerel Windows Kabuk & Pencere Eylemleri ([shell_extras.rs](aurora-rs/crates/aurora-win32/src/shell_extras.rs), [window_cmds.rs](aurora-rs/crates/aurora-app/src/commands/window_cmds.rs), [hit_dispatch.rs](aurora-rs/crates/aurora-app/src/shell/hit_dispatch.rs)):** Açık pencereler için Küçült / Büyüt / Kapat veya çoklu pencere listesi (`Tümünü gör ▸`), `Yeni pencere aç`, `Yönetici olarak çalıştır` (UAC kalkan ikonu), `Dosya konumunu aç` (Windows 11 `WindowsApps` alias çözümü dahil), yerel Windows `Özellikler` (`ShellExecuteExW` `"properties"` fiili, URI/UNC/sandbox korumalı) ve `Dock'a sabitle / Dock'tan kaldır` eylemleri eklendi.

## v9.1.5
> Summary: 8 gömülü İmza tema sahne görseli, sakin Atelier Ayarlar Stüdyosu, Sequoia menü/açılır paneller, Dinamik Ada ve Kontrol Merkezi görsel yenilemesi, masaüstü widget cam tasarımı, AppBar yeniden boyutlandırma döngüsünü bitiren kabuk/Safe Mode sertleştirmesi ve Windows `shell:AppsFolder` tabanlı akıllı OmniSearch uygulama sıralaması yayınlandı.

### 8 Gömülü İmza Sahne Görseli & 25 Tema Görsel Yenilemesi
- **Gömülü İmza Sanat Eserleri & Klasik Sahneler ([scene_artwork.rs](aurora-rs/crates/aurora-render/src/scene_artwork.rs), [wallpaper_scenes.rs](aurora-rs/crates/aurora-render/src/wallpaper_scenes.rs), [wallpaper_scenes_classic.rs](aurora-rs/crates/aurora-render/src/wallpaper_scenes_classic.rs), [theme_catalog.rs](aurora-rs/crates/aurora-design/src/theme_catalog.rs)):** 8 İmza teması için gömülü yüksek çözünürlüklü sahne görselleri (`aurora-render/assets/scenes/*.jpg`) eklendi; kalan 17 klasik temadaki düz geometrik şekiller mimari ışık/cam geçişlerine yükseltildi ve **Frosted Quartz** açık tema paleti ferah soğuk alabaster tonuna rafine edildi.
- **Sakin Atelier Ayarlar Stüdyosu ([studio_palette.rs](aurora-rs/crates/aurora-settings/src/studio_palette.rs), [studio_primitives.rs](aurora-rs/crates/aurora-settings/src/studio_primitives.rs), [themes_gallery.rs](aurora-rs/crates/aurora-settings/src/pages/themes_gallery.rs), [themes_gallery_card.rs](aurora-rs/crates/aurora-settings/src/pages/themes_gallery_card.rs), [turkish_copy.rs](aurora-rs/crates/aurora-settings/src/pages/turkish_copy.rs)):** Açık/koyu mod kart yüzeyleri, tek satır filtre/araç çubuğu, modern sürgü/anahtar kontrolleri ve 25 temanın tamamında kesilmesiz Türkçe alt başlıklar hizalandı.

### Dinamik Ada, Kontrol Merkezi, Sequoia Menüler & Masaüstü Widget Camı
- **Dinamik Ada & Kontrol Merkezi ([control_center_paint.rs](aurora-rs/crates/aurora-ui/src/control_center_paint.rs), [surfaces.rs](aurora-rs/crates/aurora-app/src/shell/surfaces.rs), [painter_editorial.rs](aurora-rs/crates/aurora-render/src/painter_editorial.rs)):** Canlı GSMTC albüm kapağı tema değişimlerinde kalıcı hale getirildi; Kontrol Merkezi Mikser sürgü çakışması giderildi, açık mod kart/anahtar kontrastı dengelendi ve Dinamik Ada sekmeleri (Canlı Sahne, Süper Raf, Araçlar, Telemetri) rafine edildi.
- **Sequoia Açılır Paneller & Masaüstü Widget'ları ([calendar_panel.rs](aurora-rs/crates/aurora-ui/src/calendar_panel.rs), [clipboard_panel.rs](aurora-rs/crates/aurora-ui/src/clipboard_panel.rs), [skin_frame.rs](aurora-rs/crates/aurora-widgets/src/desktop/skin_frame.rs), [widgets_media.rs](aurora-rs/crates/aurora-widgets/src/desktop/widgets_media.rs), [widgets_productivity.rs](aurora-rs/crates/aurora-widgets/src/desktop/widgets_productivity.rs)):** Dock sağ tık menüleri, Widget seçici, Sistem Tepsisi, Takvim, Pano Kasası ve Masaüstü Widget'ları ortak ince cam kenarlık ve temiz tipografi dilinde birleştirildi.

### AppBar Kararlılığı, Görev Çubuğu & Safe Mode Sertleştirmesi
- **Pencere Yeniden Boyutlandırma Döngüsü Giderildi ([appbar.rs](aurora-rs/crates/aurora-win32/src/appbar.rs), [window_host.rs](aurora-rs/crates/aurora-ui/src/window_host.rs), [event_loop.rs](aurora-rs/crates/aurora-app/src/shell/event_loop.rs)):** `ABM_SETPOS` sonrası asenkron yerleşim beklemesi eklendi, yetersiz çalışma alanı durumunda `ProjectAurora_NativeAppBarSlot` kaydının silinip `rcWork` sıfırlamasına yol açması önlendi; görünür pencerelerde (`apply_bounds_and_dpi`) gereksiz `SWP_SHOWWINDOW` çağrısı kaldırılarak Dinamik Ada üzerine gelindiğinde açık uygulamaların yeniden boyutlanması durduruldu ve `ABN_POSCHANGED` geri besleme döngüsü kırıldı.
- **Safe Mode & Watchdog Koruması ([aux_state.rs](aurora-rs/crates/aurora-storage/src/aux_state.rs), [watchdog.rs](aurora-rs/crates/aurora-app/src/watchdog.rs), [main.rs](aurora-rs/crates/aurora-app/src/main.rs), [system_cmds.rs](aurora-rs/crates/aurora-app/src/commands/system_cmds.rs)):** `appbar_recovery.json` başlangıç doğrulaması, `ABS_AUTOHIDE` geçiş beklemesi, `StartupCrashSentinel` için 180 sn çökme penceresi, watchdog örnek çakışma koruması, temiz çıkış için `--quit` komutu ve Safe Mode'dan tek tık kurtarma akışı eklendi.

### Windows `shell:AppsFolder` Tabanlı OmniSearch Uygulama Sıralaması
- **Gerçek Windows Uygulama Kataloğu & Katmanlı Skorlama ([shell_extras.rs](aurora-rs/crates/aurora-win32/src/shell_extras.rs), [calc.rs](aurora-rs/crates/aurora-core/src/calc.rs), [telemetry.rs](aurora-rs/crates/aurora-app/src/workers/telemetry.rs), [icon_loader.rs](aurora-rs/crates/aurora-app/src/shell/icon_loader.rs), [shell_cmds.rs](aurora-rs/crates/aurora-app/src/commands/shell_cmds.rs)):** OmniSearch artık `shell:AppsFolder` + kısayollar + MSIX + App Paths + yerleşik Windows Ayarları/Araçları üzerinden web kısayolu/kaldırıcı gürültüsünü filtreleyerek kademeli (tam eşleşme > ön ek > kelime > akronim `vsc`/`wt` > Türkçe/İngilizce anahtar kelime) sıralama ve kalıcı kullanım sıklığı (frecency) uygular; AUMID (`appsfolder:`) ikon yüklemesi desteklenir.

## v9.1.4
> Summary: Sabit Dock yüksekliğinde simge boyutu ayarı (`%44–%92` / `Oto`), eşzamanlı çoklu pencere canlı DWM önizlemeleri, anlık AC şarj / pil OSD geri bildirimi ve zümrüt şarj kapsülü, tüm tepsi uygulamalarını gösteren 4 sütunlu Izgara/Liste + kaydırmalı Sistem Tepsisi, 5 seçilebilir üst bildirim tarzı ve 5 seçilebilir Dock durum alanı stili eklendi.

### Sistem Tepsisi Yeniden Tasarımı (Tüm Uygulamalar + Izgara/Liste + Kaydırma)
- **`.take(7)` Sınırı Kaldırıldı ([tray_popover.rs](aurora-rs/crates/aurora-ui/src/tray_popover.rs), [tray_popover_views.rs](aurora-rs/crates/aurora-ui/src/tray_popover_views.rs), [anchor.rs](aurora-rs/crates/aurora-ui/src/anchor.rs), [flyouts.rs](aurora-rs/crates/aurora-ui/src/flyouts.rs)):** 17+ ve 100 adede kadar tüm arka plan sistem tepsisi uygulamaları artık eksiksiz gösterilir; varsayılan 4 sütunlu modern **Izgara** görünümü 20 uygulamayı kaydırmadan tek bakışta sunar.
- **Izgara / Liste Geçişi & Kesilmeyen Sayaç:** Başlıkta `17 uygulama` hap rozeti (kesilme yok), tek tık **Izgara / Liste** değiştiricisi, her iki modda fare tekerleği kaydırma ve ince kaydırma çubuğu eklendi; sağ tık yerel bağlam menüsü ve Dock sabitleme desteği korundu.

### 5 Seçilebilir Üst Bildirim Tarzı (`NotificationToastStyle`)
- **Dynamic Island Gelen Bildirim Stilleri ([crown_toast_styles.rs](aurora-rs/crates/aurora-ui/src/crown_toast_styles.rs), [crown.rs](aurora-rs/crates/aurora-ui/src/crown.rs), [crown_paint.rs](aurora-rs/crates/aurora-ui/src/crown_paint.rs), [island_page.rs](aurora-rs/crates/aurora-settings/src/pages/island_page.rs)):**
  - **Dinamik Ada (`aurora-island`):** Akışkan cam kapsül, rozet, `Şimdi` hapı ve alt ilerleme çizgisi.
  - **Editoryal Kart (`porcelain-card`):** Sol dikey vurgu şeridi, uygulama etiketi ve yükseltilmiş ikon karosu.
  - **Minimal Şerit (`minimal-ticker`):** Tek satır, kompakt ve dikkat dağıtmayan ince üst şerit.
  - **Braun Sinyal (`braun-signal`):** LED noktalı, hassas çerçeveli ve ayraçlı endüstriyel tasarım.
  - **Prizma Vurgu (`neon-prism`):** Çift ton üst ışık çizgisi ve parıltılı ikon halkası.

### 5 Seçilebilir Dock Durum Alanı Stili (`DockStatusStyle`) & Şarj Geri Bildirimi
- **Modern Kontrol Merkezi Tetikleyicileri ([dock_status.rs](aurora-rs/crates/aurora-ui/src/dock_status.rs), [dock_paint.rs](aurora-rs/crates/aurora-ui/src/dock_paint.rs), [shell_behavior_tab.rs](aurora-rs/crates/aurora-settings/src/pages/shell_behavior_tab.rs), [preview_stage.rs](aurora-rs/crates/aurora-settings/src/pages/preview_stage.rs)):** **Kristal Kapsül**, **Yalın İkonlar**, **Bento Bölümler**, **Braun Kadran** ve **Aurora Işıltı** stilleri eklendi; `Ctrl+F` arama indeksi ve canlı önizleme senkronize edildi.
- **Anlık Şarj / Pil OSD & Zümrüt Şarj Kapsülü ([osd.rs](aurora-rs/crates/aurora-ui/src/osd.rs), [privacy_and_metrics.rs](aurora-rs/crates/aurora-win32/src/privacy_and_metrics.rs)):** Güç kablosu takıldığında veya çıkarıldığında anlık `PowerCharging` / `PowerBattery` OSD bildirimi ve Dock durum alanında belirgin zümrüt pil + şimşek göstergesi devreye girer.

### Sabit Yükseklikte Dock Simge Boyutu & Çoklu Canlı DWM Önizleme
- **Sabit Şerit Yüksekliğinde Simge Boyutu ([models.rs](aurora-rs/crates/aurora-core/src/models.rs), [dock_layout.rs](aurora-rs/crates/aurora-ui/src/dock_layout.rs)):** Dock yüksekliğine veya çalışma alanına (AppBar) dokunmadan simge boyutu `%44–%92` aralığında veya `Otomatik` olarak ayarlanabilir.
- **Eşzamanlı Çoklu DWM Pencere Önizlemeleri ([hooks_and_overlays.rs](aurora-rs/crates/aurora-win32/src/hooks_and_overlays.rs), [dwm_hub.rs](aurora-rs/crates/aurora-app/src/shell/dwm_hub.rs), [dock_hubs.rs](aurora-rs/crates/aurora-ui/src/dock_hubs.rs)):** Aynı uygulamaya ait açık pencereler `WindowHub` üzerinde eşzamanlı canlı DWM önizleme havuzuyla (en fazla 6 pencere) gösterilir; `"Canlı Önizleme"` yer tutucu yazısı kaldırıldı.

## v9.1.3
> Summary: %100 saf native Direct3D 11 + Direct2D 1.3 Kontrol Merkezi ve Bildirim Merkezi (`FlyoutKind::ControlCenter`) eklendi; Dock durum hapı, `> kontrol` OmniSearch komutu, 5 özgün görsel stil (Tahoe Sıvı Cam, Mica Vitrini, Bento Vitrin, Braun Atölye, Kokpit HUD), dikey ve sıvı kapsül sürgüler, renkli uygulama monogramlı bildirim merkezi, uygulama bazlı ses mikseri ve Ayarlar Stüdyosu entegrasyonu sunuldu.

### Dock Tetikleyicisi & Canlı OS Bağlantısı
- **Dock Durum Hapı (`NODE_DOCK_CONTROL_CENTER`) & Toggle ([dock_layout.rs](aurora-rs/crates/aurora-ui/src/dock_layout.rs), [anchor.rs](aurora-rs/crates/aurora-ui/src/anchor.rs), [dock_paint.rs](aurora-rs/crates/aurora-ui/src/dock_paint.rs), [dock_events.rs](aurora-rs/crates/aurora-ui/src/dock_events.rs), [sync_timers.rs](aurora-rs/crates/aurora-app/src/shell/sync_timers.rs)):** Sistem Tepsisi ile Saat arasında canlı Wi-Fi, ses/sessiz ve okunmamış bildirim göstergeli tetikleyici hap eklendi; saat Dock widget'ı aktifken dahi görünür kalır ve OmniSearch `> kontrol` komutuyla da açılır.
- **Gerçek Zamanlı Projeksiyon & Güvenlik ([media_audio.rs](aurora-rs/crates/aurora-app/src/state/media_audio.rs), [state/mod.rs](aurora-rs/crates/aurora-app/src/state/mod.rs), [hit_dispatch.rs](aurora-rs/crates/aurora-app/src/shell/hit_dispatch.rs), [commands/mod.rs](aurora-rs/crates/aurora-app/src/commands/mod.rs)):** Canlı Wi-Fi SSID/sinyal yüzdesi, Bluetooth cihaz sayısı, dikey/yatay sürgü sürükleme, fare tekerleği kaydırma ve `ms-settings:` izin listeli güvenli hızlı ayar bağlantıları bağlandı.

### 5 Özgün Görsel Stil & Özel GPU Bileşenleri
- **Özel Direct2D GPU Kütüphanesi ([control_center_widgets.rs](aurora-rs/crates/aurora-ui/src/control_center_widgets.rs), [control_center_paint.rs](aurora-rs/crates/aurora-ui/src/control_center_paint.rs), [control_center_styles.rs](aurora-rs/crates/aurora-ui/src/control_center_styles.rs), [control_center_styles_b.rs](aurora-rs/crates/aurora-ui/src/control_center_styles_b.rs)):**
  - **Tahoe Sıvı Cam (`aurora-glass`):** Snell prizmatik kenar ışıklı `26px` cam gövde, 4 kademeli Wi-Fi sinyal çubuğu, Bluetooth pil halkası, 2×2 parlayan küresel hızlı kontroller ve sıvı kapsül sürgüler.
  - **Mica Vitrini (`windows-fluent`):** Üstte gömülü Mica bildirim destesi, altta üst kenarı ışıklı Fluent 2 bölünmüş kontrol kutuları ve kapsül sürgüler.
  - **Bento Vitrin (`macos-bento`):** 3 sütunlu asimetrik Bento düzeni, dikey sürüklenebilir ikili sıvı cam sürgüler (`Parlaklık` / `Ana Ses`) ve 4 çubuklu ekolayzır dalgalı Medya Stüdyo kapsülü.
  - **Braun Atölye (`atelier-matte`):** Nokta matrisli mat gövde, üstte tek tıkla 5 stil seçici, köşesinde LED göstergeli tuşlar ve 14 kademeli donanım sürgüleri.
  - **Kokpit HUD (`compact-command`):** `cyber_blueprint` köşe nişangâhlı gövde, üçlü dairesel gösterge halkası (`Ana Ses`, `Parlaklık`, `Şarj`), ışıklı 6 tuşlu komut şeridi ve taktik bildirim akışı.

### Bildirim Merkezi, Ses Mikseri & Ayarlar Stüdyosu
- **Entegre Sekmeler ([control_center_tabs.rs](aurora-rs/crates/aurora-ui/src/control_center_tabs.rs), [flyouts.rs](aurora-rs/crates/aurora-ui/src/flyouts.rs)):** Türkçe karakter duyarlı canlı bildirim arama, uygulama filtre hapları, renkli uygulama monogram madalyonları, susturma/kapatma/tümünü temizleme, ses çıkış/giriş cihaz seçici, mikrofon gizlilik/BT HFP rozeti, çoklu monitör DDC/CI parlaklık, güç modu ve uygulama bazlı ses mikseri eklendi.
- **Stüdyo Entegrasyonu & Golden Testler ([models.rs](aurora-rs/crates/aurora-core/src/models.rs), [shell_behavior_tab.rs](aurora-rs/crates/aurora-settings/src/pages/shell_behavior_tab.rs), [search.rs](aurora-rs/crates/aurora-settings/src/search.rs), [studio_apply.rs](aurora-rs/crates/aurora-app/src/commands/studio_apply.rs), [ui_golden.rs](aurora-rs/crates/aurora-ui/tests/ui_golden.rs)):** `control_center_style` tercihi, **Dock ve Kabuk -> Kontrol Merkezi Stili** seçicisi, `Ctrl+F` arama kaydı, canlı hot-reload ve `150% DPI` koyu/açık tema golden görsel testleri eklendi.

## v9.1.2
> Summary: Ayarlar ve Tasarım Stüdyosu saf native Direct2D 1.3 + DirectWrite üzerinde Material 3 Atelier tasarım diliyle baştan sona yenilendi; 5 katmanlı tonal StudioPalette, tam boy sol navigasyon rayı, çerçeveli canlı önizleme sahnesi, geniş ekranda 7:5 asimetrik 2 sütunlu Tasarım Stüdyosu ve 8 bölümün tamamında yükseltilmiş kartlar ile tam hap kontroller eklendi.

### Material 3 Atelier Palet, Sol Ray & Ortak Bileşenler
- **`StudioPalette` & `StudioRadii` ([studio_palette.rs](aurora-rs/crates/aurora-settings/src/studio_palette.rs), [chrome.rs](aurora-rs/crates/aurora-settings/src/chrome.rs), [chrome_nav.rs](aurora-rs/crates/aurora-settings/src/chrome_nav.rs), [chrome_search.rs](aurora-rs/crates/aurora-settings/src/chrome_search.rs), [rows.rs](aurora-rs/crates/aurora-settings/src/pages/rows.rs), [rows_controls.rs](aurora-rs/crates/aurora-settings/src/pages/rows_controls.rs)):** 25 yerleşik tema ve Yüksek Kontrast için WCAG AAA garantili 5 katmanlı tonal yükseklik merdiveni, kesintisiz tam boy sol navigasyon rayı, iki satırlı marka kilidi, `1px` çerçeveli yükseltilmiş aktif sekme kartı, tam hap sayaç rozetleri, altta RAM durum kartı ve üst araç çubuğu (`Ctrl+F` arama, `Koyu`/`Açık` geçişi, pencere kontrolleri) eklendi.

### Yenilenen `Tasarım Stüdyosu` (7:5 Asimetrik 2 Sütunlu Yerleşim)
- **Çerçeveli Canlı Sahne & 2 Sütunlu Grid ([themes_page.rs](aurora-rs/crates/aurora-settings/src/pages/themes_page.rs), [preview_stage.rs](aurora-rs/crates/aurora-settings/src/pages/preview_stage.rs), [preview_icons.rs](aurora-rs/crates/aurora-settings/src/pages/preview_icons.rs), [themes_gallery.rs](aurora-rs/crates/aurora-settings/src/pages/themes_gallery.rs), [themes_dock_strip.rs](aurora-rs/crates/aurora-settings/src/pages/themes_dock_strip.rs), [themes_hsv_tab.rs](aurora-rs/crates/aurora-settings/src/pages/themes_hsv_tab.rs), [themes_hsv_pad.rs](aurora-rs/crates/aurora-settings/src/pages/themes_hsv_pad.rs), [themes_material_tab.rs](aurora-rs/crates/aurora-settings/src/pages/themes_material_tab.rs), [themes_contrast_section.rs](aurora-rs/crates/aurora-settings/src/pages/themes_contrast_section.rs)):** `STAGE_OUTER (18 DIP)` çerçeveli canlı masaüstü önizleme sahnesi (konsantrik iç tuval, Dynamic Island, WCAG AAA rozeti, Widget kartı ve canlı Dock), geniş ekranda (`>= 960 DIP`) 7:5 asimetrik 2 sütunlu yerleşim, 4×2 çerçeveli İmza tema kartları, bağımsız renk özelleştirici ve Material 3 okunabilirlik rozetleri eklendi.

### Tüm 8 Bölümde Görsel Bütünlük & Golden Testler
- **Gruplanmış Kartlar & Tam Hap Çipler ([shell_pages.rs](aurora-rs/crates/aurora-settings/src/pages/shell_pages.rs), [shell_behavior_tab.rs](aurora-rs/crates/aurora-settings/src/pages/shell_behavior_tab.rs), [shell_folders_section.rs](aurora-rs/crates/aurora-settings/src/pages/shell_folders_section.rs), [config_flow_bar.rs](aurora-rs/crates/aurora-settings/src/pages/config_flow_bar.rs), [island_page.rs](aurora-rs/crates/aurora-settings/src/pages/island_page.rs), [widgets_gallery_page.rs](aurora-rs/crates/aurora-settings/src/pages/widgets_gallery_page.rs), [widgets_gallery_rows.rs](aurora-rs/crates/aurora-settings/src/pages/widgets_gallery_rows.rs), [widgets_skin_bar.rs](aurora-rs/crates/aurora-settings/src/pages/widgets_skin_bar.rs), [widgets_and_tools.rs](aurora-rs/crates/aurora-settings/src/pages/widgets_and_tools.rs), [system_and_onboarding.rs](aurora-rs/crates/aurora-settings/src/pages/system_and_onboarding.rs), [onboarding_page.rs](aurora-rs/crates/aurora-settings/src/pages/onboarding_page.rs)):** Dock ve Kabuk, Dynamic Island, Widget Galerisi, Araçlar ve Gizlilik, Genel Bakış, Sistem ve Kurtarma ile Başlangıç Sihirbazı sayfaları aynı Material 3 Atelier diliyle gruplanmış yükseltilmiş kartlar ve tam hap çiplerle güncellendi.
- **Kalıcı `150% DPI` 2 Sütunlu Golden Testler ([settings_golden.rs](aurora-rs/crates/aurora-settings/tests/settings_golden.rs)):** **Porselen Gün** (Açık) ve **Bakır Atölye** (Koyu) `2400×1500 px` görsel doğrulama senaryoları eklendi.

## v9.1.1
> Summary: Bloklamayan doğrulanmış güncelleme denetimi ve tek tıkla SHA-256 + WinVerifyTrust kurulum akışı eklendi; tüm kabuk güncelleme çağrı noktalarındaki hatalı manifest URL parametresi düzeltildi; OmniSearch güncelleme bildirimleri, Sistem sayfası 2 satırlı Türkçe açıklama yüksekliği, Türkçe Cam Koruması etiketi ve dinamik başlık çubuğu sürüm rozeti iyileştirildi.

### Doğrulanmış Asenkron Güncelleyici & Çağrı Noktası Düzeltmeleri
- **3 Çağrı Noktasında URL Düzeltmesi ([studio_apply.rs](aurora-rs/crates/aurora-app/src/commands/studio_apply.rs), [omni_cmds.rs](aurora-rs/crates/aurora-app/src/commands/omni_cmds.rs), [sync_timers.rs](aurora-rs/crates/aurora-app/src/shell/sync_timers.rs), [slow.rs](aurora-rs/crates/aurora-app/src/workers/slow.rs), [mod.rs](aurora-rs/crates/aurora-app/src/workers/mod.rs)):** `check_for_updates` artık `AURORA_VERSION` yerine `prefs.update_manifest_url` (varsayılan `""` — resmi GitHub manifesti) ile çağrılıyor; OmniSearch manuel denetimleri tamamlandığında Dynamic Island üzerinden sonuç bildirimi gösteriliyor ([shell.rs](aurora-rs/crates/aurora-app/src/state/shell.rs), [replies.rs](aurora-rs/crates/aurora-app/src/shell/replies.rs)).
- **Bloklamayan Stüdyo Güncelleyicisi ([studio_updater.rs](aurora-rs/crates/aurora-settings/src/studio_updater.rs), [studio_host.rs](aurora-rs/crates/aurora-settings/src/studio_host.rs), [studio_wndproc.rs](aurora-rs/crates/aurora-settings/src/studio_wndproc.rs)):** `StudioUpdatePhase` durum makinesi, arka plan `std::thread` + `PostMessageW(WM_STUDIO_UPDATE_EVENT)` uyandırması, izin listeli GitHub sürüm notları açıcı ve SHA-256 + `WinVerifyTrust` doğrulamalı tek tıkla kurulum (`--update --wait-pid=<PID>`) eklendi.

### Sistem Sayfası & Arayüz İyileştirmeleri
- **Canlı Güncelleme Kartı & Satır İçi Aksiyon ([system_and_onboarding.rs](aurora-rs/crates/aurora-settings/src/pages/system_and_onboarding.rs)):** Yeni sürüm bulunduğunda hem üst kartta (**`İndir ve Kur`**, **`Sürüm Notları`**) hem de alt satırda canlı durum ve doğrudan **`İndir ve Kur`** düğmesi gösteriliyor; indirme ilerleme çubuğu, dürüst başlangıç metni, hatada **`GitHub'da Aç`** düğmesi ve Türkçe **`Cam Koruması`** etiketi eklendi.
- **2 Satırlı Türkçe Açıklamalar & Dinamik Sürüm Rozeti ([rows.rs](aurora-rs/crates/aurora-settings/src/pages/rows.rs), [chrome.rs](aurora-rs/crates/aurora-settings/src/chrome.rs)):** `row_height_for_copy` ile uzun Türkçe açıklamaların alttan kesilmesi giderildi (`>= 62 DIP`); başlık çubuğundaki sabit `v9.0` rozeti dinamik `aurora_version` (`v9.1.1`) olarak güncellendi.

## v9.1.0
> Summary: 8 özgün Project Aurora İmza Teması ve 4K prosedürel Direct2D duvar kağıdı senkronu, tek ekranda birleşik Tasarım Stüdyosu ve bağımsız renk özelleştirici, gerçek WinRT D2D1GaussianBlur GPU bulanıklığı, 21/21 Dock mimarisinde canlı zemin rengi, sıfıra sıfır FullWidth hizalaması, 1-tık odak kararlılığı, 1 sn medya sayacı, OmniSearch satır içi güç onayı/Esc düzeltmesi ve Teams + Edge/WhatsApp rozet kararlılığı eklendi.

### 8 Özgün İmza Teması & 4K Prosedürel GPU Duvar Kağıdı Senkronu
- **Özgün Tasarım Paketleri ([atmosphere.rs](aurora-rs/crates/aurora-design/src/atmosphere.rs), [theme_catalog.rs](aurora-rs/crates/aurora-design/src/theme_catalog.rs), [wallpaper_scenes.rs](aurora-rs/crates/aurora-render/src/wallpaper_scenes.rs), [wallpaper_showcase.rs](aurora-rs/crates/aurora-render/src/wallpaper_showcase.rs)):** **Boğaz Şafağı**, **Obsidyen İpek**, **Kuzey Fiyort**, **Bakır Atölye**, **Kobalt Prizma**, **Adaçayı Pavyon**, **Porselen Gün** *(açık)* ve **İndigo Ufuk** paketleriyle yerleşik tema sayısı `17 → 25`'e yükseldi (`ThemeCategory::Signature` — tamamı WCAG AA+/AAA).
- **Güvenli Duvar Kağıdı Uygulama & Yedek ([wallpaper.rs](aurora-rs/crates/aurora-win32/src/wallpaper.rs), [wallpaper_apply.rs](aurora-rs/crates/aurora-app/src/commands/wallpaper_apply.rs)):** Aktif monitörün gerçek fiziksel çözünürlüğünde (`1920×1080`–`3840×2160`) offscreen GPU PNG üretilip sıfır UAC (`SPI_SETDESKWALLPAPER`) ile uygulanır; Windows 11 `TranscodedWallpaper` dahil orijinal duvar kağıdı sihirli bayt tespitiyle otomatik yedeklenip tek tıkla geri yüklenir.

### Birleşik `Tasarım Stüdyosu`, Bağımsız Renk Özelleştirici & Widget Tema Uyumu
- **Tek Ekranda Akıcı İş Akışı ([themes_page.rs](aurora-rs/crates/aurora-settings/src/pages/themes_page.rs), [themes_dock_strip.rs](aurora-rs/crates/aurora-settings/src/pages/themes_dock_strip.rs), [themes_hsv_tab.rs](aurora-rs/crates/aurora-settings/src/pages/themes_hsv_tab.rs)):** 4 gizli alt sekme birleştirildi; üstte canlı sahne (`Dock + Dinamik Ada + Widget Kartı [Tema] + WCAG AAA`), altında sırasıyla **Dock Şekli & Düzeni** (temadan %100 bağımsız), **Tema Seçimi & Duvar Kağıdı**, **Bağımsız Renk Özelleştirici** (`Butonlar & Seçili Öğe`, `Widget & Rozet Rengi`, `Dock & Panel Zemini`, `Kart & İkincil Yüzey` + 12 hızlı renk + 2B HSV + canlı okunabilirlik ölçeri) ve **Cam, Kontrast & İkon Görünümü** yer alır.
- **`Widget'lara Tema Yedir` & `Kontrast Güçlendirme` ([skin_frame.rs](aurora-rs/crates/aurora-widgets/src/desktop/skin_frame.rs), [themes_contrast_section.rs](aurora-rs/crates/aurora-settings/src/pages/themes_contrast_section.rs), [theme.rs](aurora-rs/crates/aurora-design/src/theme.rs)):** Varsayılan açık `sync_theme_to_widgets` ile tüm Dock ve Masaüstü widget'ları aktif temayı otomatik alır; `Kontrast Güçlendirme` özel `Surface1` rengini ve açık opaklık ayarını bozmadan metin/kenarlık netliğini artırır.

### Gerçek WinRT GPU Bulanıklık & 21/21 Dock Mimarisinde Canlı Zemin Rengi
- **Gerçek `D2D1GaussianBlur` & 5 Belirgin Materyal ([glass_blur.rs](aurora-rs/crates/aurora-render/src/glass_blur.rs), [glass.rs](aurora-rs/crates/aurora-render/src/glass.rs), [material.rs](aurora-rs/crates/aurora-design/src/material.rs), [model_actions_optics.rs](aurora-rs/crates/aurora-settings/src/model_actions_optics.rs)):** Saf Rust COM `IGraphicsEffect` + `IGraphicsEffectD2D1Interop` ile `CompositionEffectBrush` gerçek DWM bulanıklığı üretir; materyal değiştirince imza bulanıklık/opaklık varsayılanları anında uygulanır, opak materyalde bulanıklık/opaklık kaydırılınca cam modu otomatik açılır.
- **21/21 Dock Mimarisi `Surface1` Desteği ([dock_architectures.rs](aurora-rs/crates/aurora-ui/src/dock_architectures.rs), [dock_arch_previews_b.rs](aurora-rs/crates/aurora-settings/src/pages/dock_arch_previews_b.rs)):** `leica-dial`, `braun-atelier`, `linear-studio`, `keycap-deck`, `vinyl-deck`, `bento-bricks`, `neon-monorail`, `magnetic-beads` ve `floating-cards` dahil tüm mimariler sabit renkler yerine seçtiğiniz `Surface1` zemin rengini, cam materyalini ve opaklığını canlı yansıtır.

### Hizalama, 1-Tık Odak, 1 sn Medya Sayacı, OmniSearch & Rozet Kararlılığı
- **Sıfıra Sıfır `FullWidth` Dock & Sıfır Titreme ([models.rs](aurora-rs/crates/aurora-core/src/models.rs), [appbar.rs](aurora-rs/crates/aurora-win32/src/appbar.rs), [appbar_sync.rs](aurora-rs/crates/aurora-app/src/shell/appbar_sync.rs)):** `effective_dock_bar_layout()` artık `"FullWidth"` değerini koruyor (`0 DIP` marj, `0 px` boşluk); 2.5 sn'lik periyodik pencere refit döngüsü kaldırıldı ve yalnızca Dock kenarını kontrol eden sınırlı refit önbelleği eklendi.
- **1-Tık Odak & 1 sn Medya Sayacı ([windows_catalog.rs](aurora-rs/crates/aurora-win32/src/windows_catalog.rs), [window_proc.rs](aurora-rs/crates/aurora-ui/src/window_proc.rs), [hit_dispatch.rs](aurora-rs/crates/aurora-app/src/shell/hit_dispatch.rs), [media_audio.rs](aurora-rs/crates/aurora-app/src/state/media_audio.rs)):** Maskesiz `VK_MENU KEYUP` kaldırılıp `0xE8` maskeli `force_foreground_window`'a geçildi (`SC_KEYMENU` yutulan ilk tıklama hatası bitti); `DRAG_CAPTURE_THRESHOLD_PX` `12 px` yapıldı, sürüklenmeyen Dock düğmeleri ve medya kontrolleri `LeftDown`'da tetikleniyor ve oynatma saniyeleri ek COM yoklaması olmadan her `1 sn`'de akıcı ilerliyor.
- **OmniSearch `Esc` & Satır İçi Güç Onayı ([sync_timers.rs](aurora-rs/crates/aurora-app/src/shell/sync_timers.rs), [window_host.rs](aurora-rs/crates/aurora-ui/src/window_host.rs), [omni_confirm.rs](aurora-rs/crates/aurora-ui/src/omni_confirm.rs), [omni_cmds.rs](aurora-rs/crates/aurora-app/src/commands/omni_cmds.rs)):** `Esc` sonrası ekranda takılı kalma hatası koşulsuz `close_omni` + `ShowWindow(SW_HIDE)` ile giderildi; **Bilgisayarı Kapat / Yeniden Başlat / Hazırda Beklet / Oturumu Kapat** komutlarına aynı satır içinde **`Onayla` / `İptal`** onayı eklendi ve çalıştırmadan önce görev çubuğu güvenle geri yüklenir.
- **Teams & Edge/WhatsApp Rozet Kararlılığı ([notifications.rs](aurora-rs/crates/aurora-win32/src/notifications.rs), [badge_matching.rs](aurora-rs/crates/aurora-app/src/state/badge_matching.rs), [badges.rs](aurora-rs/crates/aurora-app/src/state/badges.rs)):** Canlı NTFS tutamaç boyutu okuma, güncel New Teams log/WPN rozet yakalayıcısı, `appsfolder:` AUMID eşleşmesi ve WhatsApp Web sekme başlığı değişimine karşı `6000 ms` `HeldTitleBadge` titreme önleme eklendi.

## v9.0.2
> Summary: Harici/ofis monitörlerinde Dock AppBar ve büyütülmüş pencere hizalaması düzeltildi; masaüstü ve Dock widget'larındaki statik veriler kaldırılıp canlı Win32 sensörlere bağlandı; OmniSearch 27 yerleşik komut, genişletilmiş son dosya indeksi ve tam kaydırma desteğiyle yenilendi.

### Ofis / Harici Monitör Dock Hizalaması & Pencere Yeniden Sığdırma
- **Stale AppBar & Monitör/DPI Değişimi ([appbar.rs](aurora-rs/crates/aurora-win32/src/appbar.rs), [appbar_sync.rs](aurora-rs/crates/aurora-app/src/shell/appbar_sync.rs), [sync_timers.rs](aurora-rs/crates/aurora-app/src/shell/sync_timers.rs), [event_loop.rs](aurora-rs/crates/aurora-app/src/shell/event_loop.rs), [hit_dispatch.rs](aurora-rs/crates/aurora-app/src/shell/hit_dispatch.rs), [widgets_input.rs](aurora-rs/crates/aurora-app/src/shell/widgets_input.rs)):** Monitör takıp çıkarma, uyku dönüşü, `WM_DPICHANGED`, `TaskbarCreated` ve `ABN_POSCHANGED` sonrası eski AppBar yuvaları bırakılıp yeni çalışma alanı (`rcWork`) yeniden ayrılıyor ve settle gecikmesinden sonra tam ekran olmayan büyütülmüş pencereler yeniden sığdırılıyor.
- **`Chrome_WidgetWin_1` Büyütülmüş Pencere Desteği:** Özel başlık çubuklu Chromium/Electron pencereleri (`WS_THICKFRAME | WS_MAXIMIZEBOX`) Dock üst sınırına göre yeniden hizalanıyor; `WS_POPUP` F11/çerçevesiz tam ekran pencerelere dokunulmuyor.

### %100 Canlı Win32 Widget Sensörleri & Statik Veri Temizliği
- **Sıfır Vitrin/Sahte Veri Tabanı ([data.rs](aurora-rs/crates/aurora-widgets/src/data.rs), [dock_projection.rs](aurora-rs/crates/aurora-app/src/state/dock_projection.rs)):** Canlı yansıtma `sample_showcase()` yerine `WidgetDataSnapshot::empty_live()` üzerine taşındı; hava durumu, piyasa, AI kota, yerel AI, ses mikseri, sıcaklık/fan ve ağ/disk widget'larındaki sabit yedek değerler (`aurora-widgets/src/desktop/*`, `aurora-widgets/src/dock_catalog/*`) dürüst boş durumlara çevrildi.
- **Saf Win32 Canlı Sensörler ([live_sensors.rs](aurora-rs/crates/aurora-win32/src/live_sensors.rs), [live_widget_data.rs](aurora-rs/crates/aurora-app/src/state/live_widget_data.rs), [telemetry.rs](aurora-rs/crates/aurora-app/src/state/telemetry.rs)):** RAII korumalı `DXGI` GPU VRAM, `PDH` (`PdhAddEnglishCounterW`) disk/GPU kullanımı, `Wlanapi` Wi-Fi SSID/sinyal/bant, `GetAdaptersAddresses` VPN/DNS/IPv4/Ethernet hızı, TCP ping, `GetExtendedTcpTable` yerel portlar, `GetKeyState` kilit LED'leri, aktif duvar kağıdı adı, DST uyumlu dünya saatleri, NOAA güneş saatleri ve gerçek oturum ekran süresi bağlandı.

### OmniSearch Tam Komut Kataloğu, Geniş Dosya İndeksi & Kaydırma
- **27 Yerleşik Komut & Sıkı İzolasyon ([omni_commands.rs](aurora-rs/crates/aurora-ui/src/omni_commands.rs), [omni_cmds.rs](aurora-rs/crates/aurora-app/src/commands/omni_cmds.rs)):** Stüdyo bölümleri, widget düzenleme, OCR, renk seçici, GIF, pano, QR paylaşım, takvim, bildirimler, odak modu, uyanık tutma, tema değiştirme, ses/mikrofon susturma, zamanlayıcı (`25`/`50` dk), kendini onarma, otomatik gizleme, güncelleme kontrolü, kilitleme ve uyku komutları eklendi (`cmdrun:` reddi korundu).
- **Genişletilmiş Son Dosya İndeksi & Tam Kaydırma ([productivity.rs](aurora-rs/crates/aurora-win32/src/productivity.rs), [search.rs](aurora-rs/crates/aurora-app/src/workers/search.rs), [omni.rs](aurora-rs/crates/aurora-ui/src/omni.rs), [omni_paint.rs](aurora-rs/crates/aurora-ui/src/omni_paint.rs), [topology.rs](aurora-rs/crates/aurora-app/src/shell/topology.rs)):** `Videos` ve `OneDrive` kökleri dahil derinlik `<= 3` / `10.000` dosyalık son değiştirilme sıralı indeks (`48` sonuç), açılışta anında güncel dosya yüklemesi, `.take(6)` yerine tam `ScrollView` (fare tekerleği, `↑/↓`, `PageUp`/`PageDown`, kaydırma çubuğu) ve canlı sonuç sayacı alt çubuğu eklendi.

## v9.0.1
> Summary: Pure Native OmniSearch satırlarına tek tıkla Dock'a sabitleme/kaldırma (`IconKind::Pin` düğmesi + `Ctrl+P` kısayolu) eklendi; kurulu uygulamalar (`.exe`, UWP `appsfolder:`, `ms-settings:`) ve açık pencere satırları OmniSearch kapanmadan anında sabitlenip kaldırılabilir.

### OmniSearch Uygulama Sabitleme
- **Satır İçi Sabitleme (`IconKind::Pin`) & `Ctrl+P` Kısayolu ([omni.rs](aurora-rs/crates/aurora-ui/src/omni.rs), [omni_paint.rs](aurora-rs/crates/aurora-ui/src/omni_paint.rs), [lib.rs](aurora-rs/crates/aurora-ui/src/lib.rs)):** `UYGULAMA` ve `PENCERE` sonuç satırlarının sağında `z_index: 9` öncelikli **Dock'a Sabitle / Dock'tan Kaldır** düğmesi eklendi; sabitli uygulamalarda vurgulu rozet sürekli görünür, `Ctrl+P` kısayolu seçili satırı OmniSearch kapanmadan sabitler veya kaldırır (`DOSYA` ve `KOMUT` satırları temiz tutulur).
- **Kalıcı Dock Entegrasyonu & Şema Güvenliği ([actions.rs](aurora-rs/crates/aurora-ui/src/actions.rs), [commands/mod.rs](aurora-rs/crates/aurora-app/src/commands/mod.rs), [shell_cmds.rs](aurora-rs/crates/aurora-app/src/commands/shell_cmds.rs)):** Yeni `UiAction::TogglePinInstalledApp` ve `toggle_pin_installed_app` ile kurulu `.exe`, UWP `appsfolder:` ve `ms-settings:` hedefleri `aurora.db`'ye atomik kaydedilip Dock ve OmniSearch aynı karede yenilenir; `cmdrun:`, `javascript:`, `vbscript:` ve `data:` şemaları engellenir.
- **Doğrulama & Görsel:** GPU `z_index: 9` hit-test ve güvenli şema reddi testleri eklendi; `docs/screenshots/v9_omnisearch_dark.png` ekran görüntüsü yenilendi.

## v9.0.0
> Summary: %100 Saf Native Rust GPU mimarisine geçiş (Direct3D 11 + Direct2D 1.3 + DirectWrite + DirectComposition + WinRT Composition — sıfır WebView2/Chromium), Aurora Crystal v9 görsel dili, 89 yerel GPU widget (66 Dock/Ada + 23 Masaüstü), 10 lüks Dock Medya stili, 10 saatçilik Masaüstü Saati, 3 seçenekli Dinamik Ada sürükle-bırak ve isteğe bağlı 0 MB Ayarlar Stüdyosu.

### Saf Native GPU Motoru & Sıfır WebView2
- **11-Crate Saf Rust Workspace (`aurora-rs/`):** `aurora-core`, `aurora-design`, `aurora-storage`, `aurora-win32`, `aurora-render`, `aurora-ui`, `aurora-widgets`, `aurora-settings`, `aurora-app`, `aurora-setup` ve `aurora-xtask` üzerine taşındı.
- **Sıfır Tarayıcı Yükü:** `webview2-com`, Chromium (`msedgewebview2.exe`), `WebView2Loader.dll` ve legacy `ui/*.html` dosyaları tamamen kaldırıldı (`0` `msedgewebview2.exe`, `0` bayt HTML/CSS/JS ve disk önbelleği).
- **Optik GPU Altyapısı:** Tek paylaşımlı `GpuContext`, `WinRT Windows.UI.Composition` canlı arka plan camı, `GlassCrashGuard` otomatik opak yedekleme, sınırlı GPU `IconAtlas`, OpenType `tnum` destekli `TextLayoutCache`, `DXGI_ERROR_DEVICE_REMOVED` kurtarma ve kapalı-form analitik yay fiziği (`aurora-core::spring`).

### Aurora Crystal v9, 21 Kabuk Mimarisi, 8 Ada Silueti & 17 WCAG AA+/AAA Tema
- **Canlı Stüdyo & Senkronizasyon:** Ayrı süreç olarak açılan `aurora.exe --studio` kapatıldığında **`0.00 MB`** bellek tüketir; değişiklikler `<16 ms` içinde canlı kabuğa yansır ve masaüstünde silinen/düzenlenen widget'lar `"AuroraV9WidgetsChanged"` yayınıyla açık Stüdyo'ya geri senkronize edilir.
- **Kabuk ve Görünüm Çeşitliliği:** 21 kabuk mimarisi, 3 Dock bölme düzeni (`3 Ayrı Ada` / `Tek Gövde` / `Tam Genişlik`), 8 Ada silueti (yazısız `Gizli Ufuk` çizgi ada ve titreşimsiz üst kenar hover köprüsü dahil), 17 WCAG AA+/AAA tema, 6 ikon görünümü ve 6 masaüstü widget teması.

### 89 Yerel GPU Widget, 10 Lüks Dock Medya Stili & 10 Saatçilik Masaüstü Saati
- **Her Zaman Görünür Dock Medya (10 Stil):** Dock medya widget'ı boşta/duraklatılmış hâlde de görünür kalır; canlı GSMTC albüm kapağı, doğrudan `⏮ ⏯ ⏭` alt kontrolleri ve 2 sütunlu sağ tık menüsüyle 10 stil sunar (`Stüdyo Kapsül`, `Vinil Disk`, `Tam Kontrollü`, `Canlı Dalga`, `Braun Kaset`, `Minimal Rozet`, `Kristal CD Kutusu`, `B&O Kadran`, `Analog VU Metre`, `Sahne Camı`).
- **12 Özel `WidgetDetail` Paneli & Masaüstü Atölyesi:** Dock widget tıklamaları doğrudan kendi panelini açar; 23 Masaüstü widget'ının her biri 3–5 stil destekler ve saat widget'ı 10 saatçilik stili içerir (`Editoryal`, `Braun AW10`, `Türkçe Kelime Saati`, `Mekanik Flip`, `Yörünge Kronograf`, `İsviçre Garı SBB`, `Mekanik Kronograf`, `Nixie Vakum Tüpü`, `LED Matris`, `Güneş Ufku`).
- **Etkileşim & Çakışmasız Yerleşim:** Etkileşimli Takvim & Ajanda, gerçek SQLite Pano Kasası, sıfır-kaydırmalı yeni widget yerleşimi ve gerçek monitör çalışma alanı DIP hizalaması.

### Dinamik Ada 3 Seçenekli Sürükle-Bırak & Görev Çubuğu Güvenliği
- **Canlı COM `IDropTarget` + `WM_DROPFILES`:** Ada'ya dosya/klasör sürüklendiğinde 3 akıllı yuva (**Süper Rafa Ekle**, **QR ile Telefona Gönder / LAN AirDrop**, **Hızlı Dönüştür / ZIP**) açılır; görsellerde tek tık `PNG/JPG/WebP/ICO/ZIP` dönüşümü ve orijinali koruyan yerel dönüştürücü bulunur.
- **3 Katmanlı Güvenlik & `Win+D` Koruması:** Yönetici izni (`UAC`) gerektirmeden (`asInvoker`) çalışır; `explorer.exe` enjeksiyonu yoktur. Dock çift tık `ShowDesktop` ve `SHELLDLL_DefView` sahipliğiyle `Win+D` sonrası bile masaüstü widget'ları görünür kalır; süreç içi + `--watchdog-pid` + `--restore-taskbar` / `--safe-mode` kurtarma korunur.

### Gerçek Windows 11 Ölçümleri (`RTX 3070 Ti · 2560×1440`)
- **Standart Kabuk (8 sn kararlı ölçüm):** **`17.13 MB` Görev Yöneticisi Özel RAM** (`60.18 MB` toplam WS; `43.51 MB` paylaşımlı OS/NVIDIA DLL), **`%0.0293` boşta CPU** (`v8.4.9`'dan 1.8× düşük), `575` tutamaç, **`0` `msedgewebview2.exe`**.
- **89 Canlı Widget (`66 Dock + 23 Masaüstü`):** **`27.23 MB` Özel RAM** (`+10.10 MB` = `~116 KB`/widget, `74.24 MB` toplam WS), **`%0.1465` canlı telemetri CPU**, `597` tutamaç (`+22`), `266.25 ms` ilk kare.
- **İsteğe Bağlı Stüdyo & Paket Boyutu:** Kapalı Stüdyo **`0.00 MB`**, `aurora.exe` **`8.94 MiB`**, tek dosya `zstd -19` kurulum **`4.48 MiB`**.

## v8.4.9
> Summary: Olay güdümlü CoreAudio `eCapture` (`eConsole` + `eCommunications`) anlık mikrofon senkronu, boşta %0 CPU tüketen `RegNotifyChangeKeyValue` gizlilik izleyicisi (`PrivacyWatcher`), giriş cihazı seçimi/seviye kontrolü ve 6 durumlu Dock/Crown mikrofon arayüzü eklendi.

### Windows Senkron Mikrofon & Sıfır-CPU Gizlilik İzleyicisi
- **Çift Rollü CoreAudio `eCapture` Callback'leri ([audio.rs](aurora-rs/crates/aurora-win32/src/audio.rs), [models.rs](aurora-rs/crates/aurora-core/src/models.rs)):** `MicVolumeNotifyCallback` (`IAudioEndpointVolumeCallback`) hem `eConsole` hem `eCommunications` varsayılan giriş cihazlarına ID bazlı tekilleştirilerek bağlanır; `OnDefaultDeviceChanged` artık `eCommunications` rolünü de yakalar, `AURORA_AUDIO_CTX_GUID` ile Aurora kaynaklı değişikliklerde çift OSD engellenir ve Bluetooth HFP / A2DP stereo koruması sürdürülür. Ayrıca `set_mic_volume`, `set_default_input_device`, `rebind_audio_callbacks` ve aktif `eCommunications` oturum denetimi eklendi.
- **Sıfır-CPU `RegNotifyChangeKeyValue` Gizlilik İzleyicisi ([privacy_and_metrics.rs](aurora-rs/crates/aurora-win32/src/privacy_and_metrics.rs)):** Eski 1.5s/3s periyodik `query_privacy_snapshot()` polling'i kaldırılarak `HKCU\...\ConsentStore\{microphone,webcam}` anahtarlarını `WaitForMultipleObjects` (`INFINITE` boşta bekleme, aktif kullanımda 8000 ms hayalet-çökme koruması, 60 ms debounce) ile izleyen `PrivacyWatcher` eklendi; `HKCU`/`HKLM` `Value == "Deny"` kontrolüyle `mic_privacy_blocked` durumu raporlanır.
- **Olay Döngüsü, Köprü & Arayüz Senkronu ([main.rs](aurora-rs/crates/aurora-app/src/main.rs), [bridge.rs](aurora-rs/crates/aurora-app/src/bridge.rs), [dock.html](aurora-rs/crates/aurora-app/ui/dock.html), [crown.html](aurora-rs/crates/aurora-app/ui/crown.html)):** `AudioNotifyEvent::MicChanged`, `PrivacyWatcher` BT HFP otomatik bağlama/bırakma geçişi, `setMicVolume`/`setAudioInputDevice`/`openMicPrivacySettings` komutları, Dock `mic-privacy` widget'ında 6 gerçek Windows durumu (`Engelli`, `BT`, `Yok`, `Kapalı`, `Kamera`/`Canlı`, `Mik`) + titreşimsiz yerinde güncelleme, Hızlı Kontroller ana ses kartına taşınmış mikrofon sürgüsü/giriş seçici çipleri ve Dinamik Ada'da dinamik **`Sustur`** / **`Aç`** / **`Engelli`** butonları eklendi.

## v8.4.8
> Summary: Eski görev çubuğu ve `Win+B`/UIA hilesi tamamen kaldırılarak görünmez gerçek `Shell_TrayWnd` `WM_COPYDATA` proxy motoru, ~16–39 ms doğrudan `PostMessageW` hibrit `#32768` + `native_opened` geçişi, 120 sn sıcak önbellek ve 280 ms sessiz açılış kapısı eklendi.

### Gerçek Shell_TrayWnd Proxy & Anında Sistem Tepsisi Menüleri
- **Görünmez `WM_COPYDATA` Proxy & Doğrudan Callback Motoru ([tray_proxy.rs](aurora-rs/crates/aurora-win32/src/tray_proxy.rs), [tray_menu.rs](aurora-rs/crates/aurora-win32/src/tray_menu.rs), [appbar.rs](aurora-rs/crates/aurora-win32/src/appbar.rs), [privacy_and_metrics.rs](aurora-rs/crates/aurora-win32/src/privacy_and_metrics.rs)):** `Win+B` / `OverflowXamlIsland` UIA taraması tamamen silinerek `SHELLTRAYDATA` (`0x34753423`) yakalayan görünmez 0×0 `WS_EX_TOPMOST` `Shell_TrayWnd` proxy (`TrayNotifyWnd` dahil) ve kendi PID'ini atlayan `find_explorer_tray_wnd()` eklendi; canlı `HICON`/tooltip verileri birleştirilir, tüm `WM_COPYDATA` iletileri Explorer'a güvenli iletilir ve FortiClient gibi `#32768` menüler **~16–39 ms** içinde, özel iletişim kutuları (`#32770` vb.) ise doğrudan `native_opened` geçişiyle açılır.
- **Akışlı IPC, 120 sn Önbellek & Yaşam Döngüsü ([bridge.rs](aurora-rs/crates/aurora-app/src/bridge.rs), [main.rs](aurora-rs/crates/aurora-app/src/main.rs)):** `start_tray_proxy` / `stop_tray_proxy`, `TaskbarRecreated` sonrası `ensure_tray_proxy_topmost` + `broadcast_taskbar_created`, `query_tray_app_menu_streaming` akışlı yanıtı, `120 sn` TTL (tooltip ve PID doğrulamalı, boş `fallback` ve `native_opened` önbelleğe alınmayan), `pending_tray_probes` eşzamanlı koruma sayacı, `activate_tray_icon_direct` öncelikli tıklama ve `TRAY_MENU_PROBE` (`elapsed_ms`, `diag`) günlüğü bağlandı.
- **Sıfır Spinner Deneyimi & `native_opened` Geçişi ([dock.html](aurora-rs/crates/aurora-app/ui/dock.html), [crown.html](aurora-rs/crates/aurora-app/ui/crown.html)):** İstemci tarafında `120 sn` `trayCtxClientCache` ile `0 ms` anında açılış, soğuk açılışlarda `280 ms` sessiz açılış kapısı + ince 2 px üst ilerleme çizgisi, mevcut öğeleri silmeyen `↻` yenileme, her zaman erişilebilir **`Doğal Menü`** / **`Yeniden Dene`** düğmeleri ve `source: "native_opened"` geldiğinde odak çalmadan temiz kapanış eklendi.

## v8.4.7
> Summary: Dock ve Crown sistem tepsisi uygulamaları için yerel sağ tık bağlam menüleri (`#dockTrayCtxPop` / `#crownTrayCtxPop`), canlı Win32 `#32768`/UIA menü yakalama ve çalıştırma motoru ile Jump List yedeği ve hızlı eylemler eklendi.

### Yerel Sistem Tepsisi Sağ Tık Menüleri
- **Win11 Tepsi Keşfi, `#32768`/UIA Yakalama & Çalıştırma ([tray_menu.rs](aurora-rs/crates/aurora-win32/src/tray_menu.rs), [privacy_and_metrics.rs](aurora-rs/crates/aurora-win32/src/privacy_and_metrics.rs), [models.rs](aurora-rs/crates/aurora-core/src/models.rs)):** `NotifyIconSettings` kayıtları KnownFolder `{GUID}` yol açılımı, `IconSnapshot` PNG doğrulaması ve `IsPromoted`/`UID` alanlarıyla zenginleştirildi; belgelenmiş Win32 + `IUIAutomation` API'leriyle (`Mutex`, `ProbeGuard`, RAII imleç/görünürlük/taşma temizliği) `#32768` (`MN_GETHMENU`, `MN_SELECTITEM` + `VK_RETURN`/`VK_RIGHT`) ve UIA menü okuma/çalıştırma eklendi.
- **Asenkron STA COM Köprü & Odak/Görev Çubuğu Koruması ([bridge.rs](aurora-rs/crates/aurora-app/src/bridge.rs), [main.rs](aurora-rs/crates/aurora-app/src/main.rs)):** `requestTrayAppMenu`, `executeTrayMenuItem` (`tm-*` ve yedek `tjl-*` Jump List öğeleri), `openNativeTrayMenu`, `quitTrayAppByKey`, `revealTrayAppLocation`, `runTrayAppAsAdmin`, `togglePinTrayApp` ve `toggleMuteTrayApp` aksiyonları `spawn_com_task` üzerinde bloklamasız çalışır; `2.5 sn` TTL önbellek ve `is_tray_probe_active()` + `250 ms` koruma penceresi ile görev çubuğu bastırma ve otomatik kapanma çakışmaları önlenir.
- **Glassmorphic `#dockTrayCtxPop` & `#crownTrayCtxPop` Arayüzü ([dock.html](aurora-rs/crates/aurora-app/ui/dock.html), [crown.html](aurora-rs/crates/aurora-app/ui/crown.html)):** Dock ve Crown tepsi listeleri sayı rozeti, durum noktası, **`⋯`** düğmesi ve tamamen `escHtml()`/`data-*` delegasyonlu (tırnaklı etiketlere güvenli) sağ tık menüsüyle yenilendi; kart içi alt menü geçişi, klavye gezintisi, çift onaylı kapatma, Açık/Koyu ve tüm kabuk stilleriyle tam uyum sağlandı.

## v8.4.6
> Summary: Alt Dock uygulama simgeleri ve pencere önizleme kartları için yerel Windows Jump List (`CustomDestinations` & `AutomaticDestinations` — Görevler, Sabitlenenler, Sık/Son Kullanılanlar) motoru ve tam Windows tarzı sağ tık uygulama menüsü (`#dockAppCtxPop`) eklendi.

### Yerel Windows Jump List & Dock Uygulama Menüsü
- **AUMID, KnownFolder & CRC-64 AppID Motoru ([jump_lists.rs](aurora-rs/crates/aurora-win32/src/jump_lists.rs), [models.rs](aurora-rs/crates/aurora-core/src/models.rs)):** Aktif pencere `PKEY_AppUserModel_ID`, MSIX/UWP `GetApplicationUserModelId`, Başlat Menüsü/Görev Çubuğu `.lnk` kısayolları ve KnownFolder GUID dönüşümlü `.exe` yollarından Windows AppID CRC-64 karması (`compute_windows_appid_hash`) hesaplanır; `.customDestinations-ms` (Edge *Yeni pencere*, *Yeni InPrivate penceresi*, Terminal profilleri, özel kategoriler) ve OLE bileşik `.automaticDestinations-ms` (`Sabitlenenler`, `Sık Kullanılanlar`, `Son Kullanılanlar`) `IShellLinkW` + `IPropertyStore` + `SHLoadIndirectString` ile yerelleştirilmiş adlar ve 24 px PNG ikonlarla okunur.
- **Asenkron Yükleme & Sunucu Taraflı Güvenli Yürütme ([bridge.rs](aurora-rs/crates/aurora-app/src/bridge.rs), [main.rs](aurora-rs/crates/aurora-app/src/main.rs)):** `requestAppJumpList` arka plan `aurora-bg-slow` worker'ında çalıştırılıp sonucu `appJumpList` olarak isteyen Dock yüzeyine döner; `runJumpListItem` yalnızca sunucudaki `active_jump_list_items` önbelleğinden `itemId` doğrulamasıyla öğeleri yürütür, `runAppAsAdmin` (`ShellExecuteW` `"runas"`), `revealAppLocation` ve `launchAppNewWindow` aksiyonları tehlikeli şemaları ve sandbox yollarını engeller.
- **Windows 11 Tarzı `#dockAppCtxPop` Menüsü ([dock.html](aurora-rs/crates/aurora-app/ui/dock.html)):** Dock simgelerine sağ tıklandığında veya Radial Hub başlığındaki **`⋯`** düğmesine basıldığında tüm 21 mimari, Açık/Koyu tema ve Alt/Sol/Sağ Dock ile uyumlu menü açılır; üstte Jump List öğeleri, altta ise yeni pencere açma, yönetici olarak çalıştırma, dosya konumunu açma, sabitleme, bildirim susturma ve pencere kapatma eylemleri sunulur.

## v8.4.5
> Summary: Alt Dock için yeni Klavye Düzeni (`keyboard-layout`) micro-widget'ı ve TSF + Win32 tabanlı anlık klavye değiştirme motoru eklendi (Türkçe Q/F, İngilizce US/UK ve tüm yüklü Windows klavyeleri için 4 görünüm varyantı, tekerlek geçişi ve açılır seçici).

### Klavye Düzeni Dock Widget'ı & TSF/Win32 Motoru
- **TSF + Win32 Anlık Değiştirme Motoru ([privacy_and_metrics.rs](aurora-rs/crates/aurora-win32/src/privacy_and_metrics.rs)):** `describe_keyboard_hkl`, `list_keyboard_layouts`, `get_active_keyboard_layout`, `cycle_keyboard_layout_delta` ve `select_keyboard_layout_by_hkl` ile 64-bit HKL uyumlu Türkçe Q (`TRQ`), Türkçe F (`TRF`), English (`ENG`: US/UK/Intl/Dvorak) ve tüm yüklü diller çözülür; `ITfInputProcessorProfileMgr::ActivateProfile` (`TF_IPPMF_FORSESSION`), `ActivateKeyboardLayout` ve odak/üst pencereye `WM_INPUTLANGCHANGEREQUEST` gönderilerek oturum ve ön plan penceresi anında güncellenir.
- **Şema & Köprü Desteği ([models.rs](aurora-rs/crates/aurora-core/src/models.rs), [widgets_store.rs](aurora-rs/crates/aurora-storage/src/widgets_store.rs), [bridge.rs](aurora-rs/crates/aurora-app/src/bridge.rs), [main.rs](aurora-rs/crates/aurora-app/src/main.rs)):** `KeyboardLayoutInfo` ve 16. Dock widget türü `"keyboard-layout"` eklendi; `cycleKeyboard`, `selectKeyboardLayout` ve `refreshKeyboardLayouts` köprü aksiyonları ile `450 ms` geçiş koruma penceresi bağlandı.
- **4 Varyantlı Dock UI, Açılır Seçici & Stüdyo ([dock.html](aurora-rs/crates/aurora-app/ui/dock.html), [crown.html](aurora-rs/crates/aurora-app/ui/crown.html)):** `Kapsül` (`pill`), `İkili Geçiş` (`split`), `Stüdyo 2-Satır` (`studio`) ve `Kompakt` (`compact`) görünümleri, sol/sağ dikey Dock uyumu, fare tekerleği geçişi, tüm yüklü klavyeleri gösteren `#dockKeyboardPop` açılır menüsü ve Ayarlar Stüdyosu girişi eklendi.

## v8.4.4
> Summary: Uyku/Modern Standby uyanışı, oturum kilit açma, DWM kompozisyon sıfırlaması ve DPI değişimi sonrasında üst Dinamik Ada (Crown), Dock ve Widget yüzeylerinin etrafında kalabilen beyaz opak arka plan hatası giderildi.

### Uyku Sonrası Şeffaflık & Kompozitör Kurtarma İyileştirmeleri
- **DWM Cam Çerçeve & GDI Boyama Sertleştirmesi ([webview_host.rs](aurora-rs/crates/aurora-app/src/webview_host.rs)):** `create_shared_webview_env` başlangıcında `WEBVIEW2_DEFAULT_BACKGROUND_COLOR=00000000` tanımlandı; konak pencere `WS_CLIPCHILDREN` ile oluşturuldu, `WM_PAINT` içinde `BLACK_BRUSH` ile alfa-temiz boyama sağlandı ve yeniden kullanılabilir `apply_dwm_transparency` yardımcısı ile DWM sıfırlama/DPI/uyanış sonrası tam cam çerçevesi yeniden uygulanır hale getirildi.
- **Modern Standby & Oturum Kilit Açma Algılaması ([webview_host.rs](aurora-rs/crates/aurora-app/src/webview_host.rs)):** `WTSRegisterSessionNotification` (`WM_WTSSESSION_CHANGE`: kilit açma/konsol bağlantısı), `RegisterPowerSettingNotification` (`GUID_CONSOLE_DISPLAY_STATE` / `GUID_SESSION_DISPLAY_STATUS` ekran uyanışı) ve `WM_DWMCOMPOSITIONCHANGED` / `WM_THEMECHANGED` olayları yakalanarak Modern Standby ve kilit ekranı dönüşlerinde anlık kurtarma tetiklenir.
- **WebView2 Kompozitör & Aşamalı Yeniden Senkronizasyon ([webview_host.rs](aurora-rs/crates/aurora-app/src/webview_host.rs), [main.rs](aurora-rs/crates/aurora-app/src/main.rs), [crown.html](aurora-rs/crates/aurora-app/ui/crown.html), [dock.html](aurora-rs/crates/aurora-app/ui/dock.html)):** `repair_transparency_and_compositor` ile `SetDefaultBackgroundColor` alfa yenilemesi, controller görünürlük/sınır tazelemesi ve `SetWindowRgn` senkronizasyonu eklenip uyanış/kilit açma sonrası 650 ms ve 2200 ms aşamalı onarım geçişleri planlandı; `syncLayout` sırasında Crown ve Dock hit-rect tekilleştirme önbellekleri sıfırlanır.

## v8.4.3
> Summary: Uygulama içi otomatik güncelleyicide GitHub'ın yeni `release-assets.githubusercontent.com` CDN yönlendirmelerinin reddedilmesine yol açan URL izin listesi düzeltildi ve GitHub Releases API yedeği için `assets[*].digest` SHA-256 çıkarımı eklendi.

### Otomatik Güncelleyici İyileştirmeleri
- **GitHub Release Asset CDN Desteği ([updater.rs](aurora-rs/crates/aurora-storage/src/updater.rs)):** `is_allowed_release_url` içine `OFFICIAL_GITHUB_RELEASE_ASSETS_PREFIX` (`https://release-assets.githubusercontent.com/`) ve `OFFICIAL_GITHUB_RELEASES_CDN_PREFIX` (`https://github-releases.githubusercontent.com/`) eklendi; böylece `release-manifest.json` ve kurulum `.exe` yönlendirmeleri engellenmeden indirilir.
- **API Yedek SHA-256 Digest Desteği ([updater.rs](aurora-rs/crates/aurora-storage/src/updater.rs)):** `extract_github_asset_sha256` ve `parse_manifest_or_github_api` ile GitHub Releases API `/releases/latest` yanıtındaki `assets[*].digest` (`sha256:...`) alanı doğrulanıp büyük harf 64-hex SHA-256 özeti olarak otomatik kullanılmaya başlandı.

## v8.4.2
> Summary: Tam ekran video ve oyunlarda Dock/Crown'ın ekranda kalmasına yol açan AppBar gizleme/work-area sıfırlama regresyonu giderildi; tam ekran pencerelerini küçültmeyen `refit` koruması, 2 adımlı Chromium geçişleri için anlık uyandırma ve stil/katman tabanlı tam ekran algılama sertleştirmesi eklendi.

### Tam Ekran & AppBar Düzeltmeleri
- **`ABN_FULLSCREENAPP` WorkArea Koruma ([appbar.rs](aurora-rs/crates/aurora-win32/src/appbar.rs)):** Görünmez AppBar slot penceresine `SWP_HIDEWINDOW` uygulanması kaldırılarak Explorer'ın tam ekran sırasında `rcWork` alanını sıfırlayıp ardından `ABM_SETPOS` + `refit` ile videoyu küçültmesi önlendi; slot görünürlük kendi-iyileştirmesi (`ensure_and_position_slot`) ve ana döngüye anlık `post_wake_ui` bildirimi eklendi.
- **Tam Ekran Pencere Korumalı Refit & Süpürme Duraklatma ([appbar.rs](aurora-rs/crates/aurora-win32/src/appbar.rs), [main.rs](aurora-rs/crates/aurora-app/src/main.rs)):** `should_refit_maximized_window` ile başlık/çerçeve içermeyen tam ekran pencereler ve aktif tam ekran monitörleri (`skip_monitors`) `refit_mismatched_maximized_windows_once` dışında bırakıldı; `last_tb_guard` periyodik AppBar senkronizasyonu aktif tam ekran boyunca duraklatılıp çıkışta ertelenmiş olarak çalıştırılır (`deferred_appbar_resync_after_fs`).
- **2 Adımlı Chromium Geçişi & Z-Order Sertleştirmesi ([hooks_and_overlays.rs](aurora-rs/crates/aurora-win32/src/hooks_and_overlays.rs), [windows_catalog.rs](aurora-rs/crates/aurora-win32/src/windows_catalog.rs), [lib.rs](aurora-rs/crates/aurora-win32/src/lib.rs)):** `should_emit_fg_location_change` ile en/boyu ≥ 120 px sıçrayan boyut değişimlerinde 120 ms throttle atlanarak Opera GX/Chrome/Edge tam ekran geçişleri anında algılanır; 0-alfa `WS_EX_LAYERED` hayalet pencereler, boş `DWMWA_EXTENDED_FRAME_BOUNDS` geri dönüşü ve sahip olunan küçük tarayıcı katmanları (`GW_OWNER`) tam ekran tespitini artık engelleyemez.

## v8.4.1
> Summary: Birleşik OmniSearch için sıfır-gecikme yazma performansı (ön-indeksli Türkçe arama, rAF render birleştirme, `toImageDataUri` önbelleği, IME koruması), sabit `#omnibar` geometrisi, idempotent Win32 odak yönetimi, 30 sn TTL önbellekli yerel dosya indeksi + ayrı `aurora-bg-search` arama worker'ı ve çalışma zamanı Güvenli Mod iyileştirmeleri.

### Performans & OmniSearch İyileştirmeleri
- **Sıfır-Gecikme Yazma & Akıllı Önbellekleme ([omni.js](aurora-rs/crates/aurora-app/ui/shared/omni.js), [common.js](aurora-rs/crates/aurora-app/ui/shared/common.js)):** `AuroraCommon.normTr` ASCII hızlı yolu ve `toImageDataUri` 512 girdili önbelleği eklendi; kurulu uygulamalar, ayarlar/araçlar, komutlar, temalar ve profiller tek seferde ön-indekslenip ikon çözümlemesi yalnızca ekrana sığan sonuçlara ertelendi. `requestAnimationFrame` birleştirme, sekme/alt bilgi DOM koruması, IME `compositionstart/end` desteği, alakasız `refresh()` atlama ve klavye/fare seçim kararlılığı (`ArrowLeft`/`ArrowRight` imleç koruması) ile yazma sırasındaki takılmalar giderildi.
- **Sabit Geometri & İdempotent Win32 Odak ([tokens.css](aurora-rs/crates/aurora-app/ui/shared/tokens.css), [crown.html](aurora-rs/crates/aurora-app/ui/crown.html), [dock.html](aurora-rs/crates/aurora-app/ui/dock.html), [webview_host.rs](aurora-rs/crates/aurora-app/src/webview_host.rs)):** `#omnibar` yüksekliği sabitlenerek yazarken dikey zıplama ve `SetWindowRgn` fırtınası durduruldu; `.omni-scroll-body` üzerindeki pahalı `mask-image` kaldırıldı. `focus_and_activate` ve `focus_for_inline_input` ön plan sahipliğini kontrol ederek aktif yazma sırasında odak/pencere çağrılarını tekrarlamaz; sessiz kapatma (`close({ silent: true })`) ile Dock/Crown odak yarışları çözüldü.
- **30 sn TTL Yerel Dosya İndeksi & Coalescing Arama Worker'ı ([productivity.rs](aurora-rs/crates/aurora-win32/src/productivity.rs), [bridge.rs](aurora-rs/crates/aurora-app/src/bridge.rs), [main.rs](aurora-rs/crates/aurora-app/src/main.rs)):** `search_local_files` ağır klasörleri (`node_modules`, `.git`, `target`, `.venv`, `appdata` vb.) atlayıp `Desktop`/`Documents`/`Downloads`/`Pictures` için 30 saniyelik TTL indeks ve önek-öncelikli sıralama kullanır; `BgSender::search` ile ayrılan `aurora-bg-search` iş parçacığı kuyruktaki eski sorguları atlayarak yalnızca en güncel sorguyu çalıştırır.
- **Güvenli Mod & Hava Durumu Dayanıklılığı ([main.rs](aurora-rs/crates/aurora-app/src/main.rs), [prefs.rs](aurora-rs/crates/aurora-storage/src/prefs.rs)):** Güvenli Mod (`diag_safe_mode`) yalnızca çalışma zamanında etkilidir, `aurora-setup` yükseltmede `boot_sentinel.json` sayacını sıfırlar ve `weather_city` UTF-8 mojibake değerleri otomatik onarılır.

## v8.4.0
> Summary: 6-crate Saf Rust mimarisine sadeleştirme, paylaşımlı UI temeli (`tokens.css`/`common.js`/`omni.js` + `AuroraOmni`), 14 küratörlü WCAG AA+/AAA tema, 21 kabuk mimarisi (6 temel + 5 UX mimarisi + 10 deneysel/yenilikçi tasarım), 19 masaüstü & 15 Dock widget'ı (dikey Dock desteği, çoklu monitör seçici, etkileşimli takvim, widget başına geri sayım, Open-Meteo şehir arama, canlı `GetIfTable2` ağ Mbps, dürüst AI kota) ve çalışma zamanı Güvenli Mod koruması dahil kapsamlı güvenlik/kararlılık sertleştirmesi.

### Mimari & Performans
- **6-Crate Sadeleştirme ([Cargo.toml](aurora-rs/Cargo.toml), [main.rs](aurora-rs/crates/aurora-app/src/main.rs)):** Kullanılmayan `aurora-surfaces`, `aurora-ui` crate'leri ve `taffy` bağımlılığı kaldırılarak workspace **6 crate** (`aurora-core`, `aurora-storage`, `aurora-render`, `aurora-win32`, `aurora-app`, `aurora-setup`) üzerine sadeleştirildi; `aurora-setup` ve `aurora-app` derlemelerinde GNU `.rsrc` manifest uyarıları temizlendi.
- **Paylaşımlı UI Temeli & Birleşik OmniSearch ([tokens.css](aurora-rs/crates/aurora-app/ui/shared/tokens.css), [common.js](aurora-rs/crates/aurora-app/ui/shared/common.js), [omni.js](aurora-rs/crates/aurora-app/ui/shared/omni.js)):** Crown, Dock ve Masaüstü Widget yüzeyleri ortak CSS token'ları ve `AuroraCommon` yardımcılarına taşındı; `AuroraOmni` özyinelemeli-iniş (`eval`-siz) matematik/birim/dünya saati/komut motoru Crown ve Dock arasında tekleştirildi.
- **IPC & Canlı Ağ Telemetrisi ([bridge.rs](aurora-rs/crates/aurora-app/src/bridge.rs), [privacy_and_metrics.rs](aurora-rs/crates/aurora-win32/src/privacy_and_metrics.rs)):** Revizyon bazlı `iconCacheDelta` IPC optimizasyonu korundu ve genişletildi; `GetIfTable2` canlı ağ Mbps ölçümünde NDIS filtre/sanal katman çift sayımı engellendi.

### Güvenlik & Kararlılık
- **WebView2 Kilidi & Otomatik Kurtarma ([webview_host.rs](aurora-rs/crates/aurora-app/src/webview_host.rs), [main.rs](aurora-rs/crates/aurora-app/src/main.rs)):** Tüm yüzeylere katı `Content-Security-Policy` eklendi; `NavigationStarting` ve `NewWindowRequested` ile `https://aurora.local/` dışı gezintiler engellendi; `ProcessFailed` olayında hız sınırlı otomatik yüzey kurtarma eklendi.
- **XSS-to-RCE Kapanışı & Gizlilik ([bridge.rs](aurora-rs/crates/aurora-app/src/bridge.rs), [hooks_and_overlays.rs](aurora-rs/crates/aurora-win32/src/hooks_and_overlays.rs), [updater.rs](aurora-rs/crates/aurora-storage/src/updater.rs), [ai_quota.rs](aurora-rs/crates/aurora-win32/src/ai_quota.rs)):** `runOmniCommand` genel başlatıcı yolundan ayrıldı; `sanitize_backup_bundle` içe aktarılan yedekleri temizler; `aurora-storage::updater` Authenticode ve URL/yönlendirme doğrulamasını geçici dosya aşamasında yapar; AI API anahtarları **DPAPI** ile şifrelenir; `ExcludeClipboardContentFromMonitorProcessing`/`CanIncludeInClipboardHistory` işaretli pano sırları kaydedilmez.
- **Donanım, Explorer & Güvenli Mod Dayanıklılığı ([brightness.rs](aurora-rs/crates/aurora-win32/src/brightness.rs), [appbar.rs](aurora-rs/crates/aurora-win32/src/appbar.rs), [main.rs](aurora-rs/crates/aurora-app/src/main.rs), [prefs.rs](aurora-rs/crates/aurora-storage/src/prefs.rs)):** `BrightnessController` RAII `Arc` yapısına alındı; `explorer.exe` yeniden başlatıldığında `TaskbarCreated` üzerinden AppBar yuvaları ve görev çubuğu gizlemesi otomatik yeniden bağlanır; Güvenli Mod (`diag_safe_mode`) artık yalnızca çalışma zamanında etkilidir (`shell_settings.json` içinde `hideNativeTaskbarWhileActive=false` zehirlenmesine yol açmaz), `aurora-setup` kurulum/güncellemede `boot_sentinel.json` dosyasını sıfırlar ve `weather_city` UTF-8 mojibake değerleri otomatik onarılır.

### Tasarım, UX & Widget Yenilikleri
- **14 WCAG AA+/AAA Tema & 21 Kabuk Mimarisi ([tokens.rs](aurora-rs/crates/aurora-core/src/tokens.rs), [models.rs](aurora-rs/crates/aurora-core/src/models.rs), [crown.html](aurora-rs/crates/aurora-app/ui/crown.html), [dock.html](aurora-rs/crates/aurora-app/ui/dock.html), [widgets.html](aurora-rs/crates/aurora-app/ui/widgets.html)):** Tema kataloğu 14 yüksek kaliteli WCAG AA+/AAA temaya damıtıldı (eski kimlikler `canonical_theme_id` üzerinden geriye dönük korunur) ve `pick_readable_ink` kontrast seçimi eklendi; **21 kabuk mimarisi** — 6 temel (`Tahoe Cam`, `Fluent Mica`, `Linear Stüdyo`, `Arc Bölünmüş`, `Braun Atölye`, `Zen Hayalet`), 5 UX mimarisi (`Üçlü Ada`, `Kürsü Raf` — tam sığan 36 px kaide iyileştirmesiyle, `Yarımada Sekme`, `Mekanik Tuş` — yüksek kontrastlı opak taban & ESC tuş iyileştirmesiyle, `Komut Rayı`) ve 10 deneysel/yenilikçi tasarım (`Manyetik Boncuklar`, `Origami Prizma`, `Vinil Pikap`, `Ufuk Şeridi`, `Aurora Hale`, `Bento Tuğlalar`, `Leica Kadran`, `Kinetik Dalga`, `Yüzen Kartlar`, `Neon Monoray`) — ile 8 Ada stili Açık/Koyu temalar ve Yatay/Dikey Dock modlarıyla uyumlu hale getirildi, emekli mimariler otomatik göç edilir.
- **19 Masaüstü & 15 Dock Widget'ı ([widgets.html](aurora-rs/crates/aurora-app/ui/widgets.html), [dock.html](aurora-rs/crates/aurora-app/ui/dock.html), [crown.html](aurora-rs/crates/aurora-app/ui/crown.html)):** Çoklu monitör masaüstü widget monitör seçicisi (`widgetsMonitorId`), etkileşimli aylık takvim, widget başına geri sayım, Open-Meteo şehir arama, 3 katmanlı dürüst AI kota göstergesi ve dikey (`Sol`/`Sağ`) Dock widget yerleşim desteği eklendi.

## v8.3.5
> Summary: Dock üzerinde Microsoft Teams ve desteklenen uygulamalar için canlı durum (presence) rozetleri eklendi; Çevrimiçi, Dışarıda, Meşgul, Toplantıda, Çağrıda, Sunum Yapıyor, Rahatsız Etmeyin, Hemen Dönecek, Ofis Dışında ve Çevrimdışı durumları sıfır-boşta-yük önbellekli PID motoruyla Dock simgesinde ve hover bilgisinde anlık gösterilir.

### Yenilikler
- **Çok Kaynaklı Canlı Durum (Presence) Motoru ([notifications.rs](aurora-rs/crates/aurora-win32/src/notifications.rs), [actions.rs](aurora-rs/crates/aurora-app/src/actions.rs)):**
  - Yeni Teams (`MSTeams_*.log`: `UserDataCrossCloudModule`, `TaskbarModule: ShowBadge`, `cross_cloud::meetingstore`), Klasik Teams (`logs.txt`: `StatusIndicatorStateService`), Windows `wpndatabase.db` durum glifleri ve Windows mikrofon/kamera gizlilik sensörleri (`PrivacySnapshot`) birleştirilerek 10 durum (`Available`, `InMeeting`, `InCall`, `Presenting`, `DoNotDisturb`, `Busy`, `BeRightBack`, `Away`, `OutOfOffice`, `Offline`) Türkçe ve İngilizce olarak ayrıştırılır.
  - Süreç canlılık doğrulaması (`is_pid_running_expected`) önbellekli PID + `OpenProcess`/`GetExitCodeProcess` hızlı yoluyla ~3 µs maliyetle çalışır; boşta disk okuma ve süreç taraması yapmaz, Teams kapandığında rozeti otomatik temizler.
- **Modern Dock Durum Mücevheri, Canlı Hover Hapı & Ayarlar Anahtarı ([dock.html](aurora-rs/crates/aurora-app/ui/dock.html), [crown.html](aurora-rs/crates/aurora-app/ui/crown.html), [bridge.rs](aurora-rs/crates/aurora-app/src/bridge.rs), [models.rs](aurora-rs/crates/aurora-core/src/models.rs), [main.rs](aurora-rs/crates/aurora-app/src/main.rs)):**
  - Dock simgesinin sağ alt köşesine katmanlı gradyan ve ince kenarlıklı `.presence-badge` mücevheri eklendi (`Toplantıda`/`Çağrıda`/`Sunum Yapıyor` durumlarında `prefers-reduced-motion` uyumlu GPU nabız halkası; açık/koyu/Yüksek Kontrast temaları, `compact`/`cozy` yoğunlukları ve çoklu pencere `.count-pill` çakışmasız yerleşim desteği).
  - Simge üzerine gelindiğinde `#dockHoverTip` içinde uygulama adının yanında renkli durum noktası içeren canlı durum hapı (`.tip-presence`) gösterilir ve durum değiştikçe DOM yeniden oluşturulmadan yerinde güncellenir.
  - **Görev Çubuğu Ayarları** bölümüne `Uygulama İkonunda Canlı Durum Rozeti (Teams)` (`dockPresenceBadges`) kalıcı aç/kapa anahtarı eklendi.

## v8.3.4
> Summary: Üstte Tut (`toggle_always_on_top` / widget `pinnedTop`) Z-sırası ve UI durum senkronizasyonu düzeltildi; Dock'tan tıklandığında bazı pencerelerin ön tarafa gelmemesine yol açan asenkron yarışlar, Windows 11 Foreground Lock direnci ve örtülme algılama hataları giderildi.

### Hata Düzeltmeleri
- **Üstte Tut Kararlılığı & UIPI/Widget Koruması ([windows_catalog.rs](aurora-rs/crates/aurora-win32/src/windows_catalog.rs), [bridge.rs](aurora-rs/crates/aurora-app/src/bridge.rs), [webview_host.rs](aurora-rs/crates/aurora-app/src/webview_host.rs), [main.rs](aurora-rs/crates/aurora-app/src/main.rs)):**
  - `toggle_always_on_top` sağlıklı pencerelerde senkron `ShowWindow(SW_RESTORE)` + `SetWindowPos`, modal alt pencere desteği ve gerçek `WS_EX_TOPMOST` doğrulaması (`TopMostToggleResult { is_top_most, changed, blocked_by_uipi }`) ile güncellendi; yönetici (UIPI) pencerelerinde kullanıcıya doğru bilgilendirme tostu gösterilir.
  - `open_windows` ve `dock_groups` durumundaki `is_top_most` bayrağı anlık senkronize edildi; üstte sabitlenen pencereler veya masaüstü widget'ları yükseldiğinde Dock ve Crown `reassert_topmost_noactivate()` ile en üst katmanda tutuldu ve düzenleme modu dışındaki sabit widget'ların odak çalmaması sağlandı.
- **Kesintisiz Ön Tarafa Getirme & Örtülme Algılama ([hooks_and_overlays.rs](aurora-rs/crates/aurora-win32/src/hooks_and_overlays.rs), [windows_catalog.rs](aurora-rs/crates/aurora-win32/src/windows_catalog.rs)):**
  - `force_foreground_window` sağlıklı pencerelerde asenkron yarışa yol açan `ShowWindowAsync` / `SWP_ASYNCWINDOWPOS` yerine senkron geri yükleme ve Z-yükseltme uygulayacak, `WS_EX_TOPMOST` pencereleri `HWND_NOTOPMOST` ile bozmayacak ve Windows 11 Foreground Lock direndiğinde menü çubuğunu açmayan atomik `SendInput` (`VK_MENU` + `0xE8`) ile kilidi aşacak şekilde iyileştirildi.
  - `is_window_occluded_by_normal_window` Z-tarama limiti `64`'ten `512` pencereye çıkarıldı, aynı `PID`'li kardeş pencereler artık gerçek örtücü sayılır ve 2. tıkta yanlışlıkla küçültmeye neden olan `was_last_raised_unchanged` mantığı kaldırıldı.

## v8.3.3
> Summary: Windows Ayarları (`ms-settings:`) Dock simgesinde içeriği boş olduğu halde `1` rozeti gösterilmesine yol açan ilgisiz Windows/eski Mail rozet eşleşmesi ve çok eski zombi ön-oturum rozetleri tamamen engellendi.

### Hata Düzeltmeleri
- **Hayalet Bildirim Rozeti & Genel Kelime Koruması ([actions.rs](aurora-rs/crates/aurora-app/src/actions.rs), [notifications.rs](aurora-rs/crates/aurora-win32/src/notifications.rs)):**
  - `canonical_app_key` içinde `ms-settings:` / `"Windows Ayarları"` / `"Windows Settings"` anahtarları `"settings"` altında birleştirildi ve URI şemalarının `.exe` adı gibi ayrıştırılması önlendi.
  - `GENERIC_MATCH_NOISE` filtresi (`"windows"`, `"microsoft"`, `"system"`, `"sistem"`, `"program"`, `"application"`, `"uygulama"` vb.) aday eşleştirme havuzuna da uygulanarak ilgisiz `Windows.*` veya eski Mail (`windowslive.mail`) rozetlerinin Ayarlar simgesine düşmesi engellendi.
  - `read_wpn_snapshot` içinde 30 günden eski önceki oturumlara (`boot_id < current_boot_id`) ait terk edilmiş `ExpiryTime=0` zombi rozet kayıtları otomatik yok sayılır (yakın zamandaki gerçek okunmamış rozetler korunur).

## v8.3.2
> Summary: Tekil Win tuşunda eski Windows Başlat/Arama menüsünün bazen açılmasına yol açan yarış durumu atomik maskelemeyle giderildi; Bluetooth mouse takılmaları için WH_MOUSE_LL lock-free hızlı yolu ve hedefli BT taraması eklendi; Yeni Microsoft Teams canlı Dock bildirim rozeti güncellemeleri ve masaüstü widget sürüklemesinde kırpılma düzeltildi.

### Hata Düzeltmeleri & Performans
- **Win Tuşunda Eski Başlat / Arama Menüsü Maskelemesi ([hardware_osd.rs](aurora-rs/crates/aurora-win32/src/hardware_osd.rs)):**
  - Yalnızca tek `KEYUP` maskesi yerine atomik 3 olaylı `SendInput` dizisi (`0xE8` `KEYDOWN` + `KEYUP` + `VK_LWIN`/`VK_RWIN` `KEYUP`) ve `LWin`/`RWin` bitmask takibi (`WinKeyTracker`) eklendi; `SendInput` başarılı olduğunda fiziksel bırakma olayı bastırılırken başarısızlıkta `CallNextHookEx` fallback'i ile tuş takılması riski ortadan kaldırıldı (`Win+E/D/L/V/Shift+S` %100 korunur).
- **Bluetooth Mouse Takılmalarının Giderilmesi ([hooks_and_overlays.rs](aurora-rs/crates/aurora-win32/src/hooks_and_overlays.rs), [bluetooth.rs](aurora-rs/crates/aurora-win32/src/bluetooth.rs), [main.rs](aurora-rs/crates/aurora-app/src/main.rs)):**
  - `WH_MOUSE_LL` (`low_level_mouse_proc`) içine lock-free `ALT_DRAG_ACTIVE` / `ALT_SWALLOWED_BTN` hızlı çıkış yolu, `THREAD_PRIORITY_HIGHEST` iş parçacığı önceliği, özellikler kapalıyken dinamik hook/unhook ve `EVENT_OBJECT_LOCATIONCHANGE` ön-kısması eklendi.
  - PnP Bluetooth taraması tüm aygıtlar yerine `BTHENUM` / `BTHHFENUM` / `BTHLE` / `BTHLEDevice` enumerator filtresine geçirildi, BLE HID mouse/klavye alt düğümleri (`0x1812` vb.) atlandı ve arka plan BT pil tarama aralığı `120 sn`'ye çıkarıldı.
- **Microsoft Teams Canlı Dock Bildirim Rozetleri ([notifications.rs](aurora-rs/crates/aurora-win32/src/notifications.rs), [actions.rs](aurora-rs/crates/aurora-app/src/actions.rs), [dock.html](aurora-rs/crates/aurora-app/ui/dock.html)):**
  - Yeni Teams'in (`ms-teams.exe`) dahili bildirim kipinde `wpndatabase.db`'yi `0` bırakabildiği durumlarda `MSTeams_*.log` içindeki canlı `TaskbarModule: ShowBadge` geçişleri (`TeamsLogWatcher`) otomatik izlenmeye alındı; `ms-teams` alias/başlık eşleşmesi ve `dock.html` yerinde DOM rozet/pip/SmartTidy yaması tamamlandı.
- **Masaüstü Widget Taşımada Görüntü Kaybolması ([webview_host.rs](aurora-rs/crates/aurora-app/src/webview_host.rs), [widgets.html](aurora-rs/crates/aurora-app/ui/widgets.html)):**
  - Sürükleme başlarken masaüstü katmanında `fullCanvas: true` ile Win32 `SetWindowRgn` kırpması geçici olarak kaldırılır; bırakma, `Escape`, iptal veya odak kaybında sıkı tık-geçiş bölgesi anında geri yüklenir.

## v8.3.1
> Summary: Dock Hızlı Kontroller içindeki Uygulama Ses Mikseri ve açılır pencere alanlarının sıkışıp gizlenmesine yol açan CSS flex-shrink ezilmesi ile alt Dock pencere yüksekliği sınırı düzeltildi.

### Hata Düzeltmeleri
- **Dock & Crown Açılır Pencere Yerleşimi ([dock.html](aurora-rs/crates/aurora-app/ui/dock.html), [crown.html](aurora-rs/crates/aurora-app/ui/crown.html), [main.rs](aurora-rs/crates/aurora-app/src/main.rs)):**
  - `.qc-mixer-box` altındaki artık CSS bloğu temizlendi; `.dock-pop > *`, `.flyout-panel > *` ve `.settings-pane > *` kurallarına `flex-shrink: 0` eklenerek iç listelerin dikeyde ezilmesi engellendi.
  - `Uygulama Ses Mikseri` satırları kendi kaydırılabilir `.qc-mixer-list` alanına alındı; `.cn-list`, `.cal-todo-list`, `.fstack-list` ve OmniSearch kapsayıcıları korundu.
  - `compute_dock_bounds` alt Dock overlay pencere yüksekliği `660 px` (ekranın `3/4` sınırı) ve Sol/Sağ genişliği `560 px` seviyesine çıkarılarak uzun açılır menülerin üstten kırpılması giderildi.

## v8.3.0
> Summary: Tüm uygulamalar için 4 katmanlı evrensel Dock bildirim sayısı rozeti (`wpndatabase.db` canlı `badge`, pencere başlığı sayacı, oturum içi `toast` takibi ve `HSHELL_FLASH`), Windows 11 birleşik Bluetooth kulaklık HFP koruması ve üst bildirimlerde Dinamik Ada hover koruması eklendi.

### Yenilikler & Hata Düzeltmeleri
- **Evrensel Dock Bildirim Sayısı Rozetleri ([notifications.rs](aurora-rs/crates/aurora-win32/src/notifications.rs), [actions.rs](aurora-rs/crates/aurora-app/src/actions.rs), [bridge.rs](aurora-rs/crates/aurora-app/src/bridge.rs), [main.rs](aurora-rs/crates/aurora-app/src/main.rs), [dock.html](aurora-rs/crates/aurora-app/ui/dock.html)):**
  - Yalnızca WhatsApp veya Teams ile sınırlı kalmadan tüm uygulamalar için 4 katmanlı bildirim rozeti motoru eklendi: Windows `wpndatabase.db` canlı `Type='badge'` sayıları, pencere başlığı okunmamış sayaçları (`(3) Teams`, `(12) Discord`, `• Slack`), canlı oturum `Type='toast'` sayacı ve `RegisterShellHookWindow` (`HSHELL_FLASH`) dikkat bildirimleri tek en iyi Dock grubuna eşlenir; katmanlar arası çift sayım yapılmaz (`max`).
  - Dock simgelerinde mercan-kırmızı `tabular-nums` rozet, `99+` / nokta varyantları, SmartTidy kategori başlığı toplam rozetleri ve yeni bildirimde tek seferlik yay animasyonu eklendi.
- **Bluetooth Kulaklık HFP / A2DP Kopma Koruması ([bluetooth.rs](aurora-rs/crates/aurora-win32/src/bluetooth.rs), [audio.rs](aurora-rs/crates/aurora-win32/src/audio.rs), [main.rs](aurora-rs/crates/aurora-app/src/main.rs)):**
  - Windows 11'de adında `"Hands-Free"` ibaresi bulunmayan birleşik Bluetooth kulaklıklar da artık `PKEY_Device_ContainerId` üzerinden canlı PnP Bluetooth konteynerleriyle (`BTHENUM\`, `BTHHFENUM\`, `BTHLE`, `BTH\`) eşleştirilerek HFP mikrofon aktivasyonundan korunur; gereksiz `rebind_volume_callback()` COM yenilemeleri ve açılış/uyku dönüşü oturum taramaları önlendi.
- **Üst Bildirim Hover Koruması ([crown.html](aurora-rs/crates/aurora-app/ui/crown.html)):**
  - Yukarıdan gelen bildirim veya toast aktifken imleç bildirimin üzerine gittiğinde Dinamik Ada'nın istenmeden açılması engellendi; bildirim üzerinde kapanma zamanlayıcısı duraklatılır ve gövdeye tıklanınca ilgili uygulama bildirimi açılır.
- **Bildirim Susturma, Kalıcı Geçmiş, Çalışma Alanı Profilleri & Güvenlik Sertleştirmesi (`v8.3.0+`):**
  - **Bildirim Geçmişi & Uygulama Susturma ([aurora_db.rs](aurora-rs/crates/aurora-storage/src/aurora_db.rs), [models.rs](aurora-rs/crates/aurora-core/src/models.rs)):** `NotificationHistory` tablosu 250 kayıt sınırı + Türkçe arama/filtre/uygulama bazlı silme ile bağlandı; `mutedNotificationApps` ile uygulama bazlı bildirim susturma eklendi.
  - **Kalıcı Çalışma Alanı Profilleri & Genişletilmiş Yedekleme ([aurora_db.rs](aurora-rs/crates/aurora-storage/src/aurora_db.rs), [aux_state.rs](aurora-rs/crates/aurora-storage/src/aux_state.rs)):** `WorkspaceProfiles` kaydetme/yükleme (`dockMode`, `widgetsEnabled` dahil) ve `AuroraBackupBundle` kapsamının profiller, yapılacaklar, geri sayım, AI kota ayarları, süper raf, arama sıklığı ve şema sürümüyle genişletilmesi tamamlandı.
  - **Depolama, Hesaplama & Güncelleyici Güvenliği ([updater.rs](aurora-rs/crates/aurora-storage/src/updater.rs), [calc.rs](aurora-rs/crates/aurora-core/src/calc.rs), [aurora_db.rs](aurora-rs/crates/aurora-storage/src/aurora_db.rs), [clipboard_db.rs](aurora-rs/crates/aurora-storage/src/clipboard_db.rs)):** Güncelleyicide zorunlu `https://` + sıkı SemVer sürüm doğrulaması + 64 karakterlik SHA-256 kontrolü + `.tmp` atomik yeniden adlandırma; havuzlanmış SQLite bağlantıları ve bozuk DB kurtarmada `-wal`/`-shm` temizliği; `LIKE` joker karakter kaçışı; 14 günlük otomatik log budama; OmniSearch'te binlik virgül (`1,000`), negatif mod (`10 % -3`) ve DST uyumlu dünya saatleri düzeltildi.
  - **Kurulum Sihirbazı & CI İyileştirmeleri ([aurora-setup](aurora-rs/crates/aurora-setup/src/main.rs), [release.yml](.github/workflows/release.yml)):** `RegCloseKey` sızıntı düzeltmesi, sessiz/güncelleme modunda mevcut otomatik başlatma ve masaüstü kısayolu tercihlerinin korunması, `WM_NCHITTEST` başlık sürükleme + `Esc`/`Enter` klavye desteği ve CI'da `Cargo.toml` sürüm doğrulaması ile PR/push Clippy + test koruması eklendi.

## v8.2.1
> Summary: Bluetooth kulaklıklarda müzik duraklatılınca kopmaya yol açabilen 3 saniyelik arka plan CoreAudio mikrofon/oturum yoklaması tamamen kaldırıldı; olay tabanlı `IMMNotificationClient` + Bluetooth Hands-Free (HFP) koruması ve 30 saniyelik WinRT GSMTC oturum tazeleme eşiği eklendi.

### Hata Düzeltmeleri & Performans
- **Bluetooth HFP / A2DP Kopma Koruması ([audio.rs](aurora-rs/crates/aurora-win32/src/audio.rs)):** Arka plan taramalarında varsayılan kayıt aygıtı Bluetooth `Hands-Free / AG Audio / HFP` ise `IAudioEndpointVolume::Activate` çağrısı artık atlanır; böylece Windows Bluetooth Audio Gateway servisinin müzik duraklatıldığında profil değiştirip kulaklığı düşürmesi tetiklenmez.
- **Olay Tabanlı `IMMNotificationClient` & 3s Yoklamanın Kaldırılması ([main.rs](aurora-rs/crates/aurora-app/src/main.rs), [bridge.rs](aurora-rs/crates/aurora-app/src/bridge.rs)):** Ses aygıtı eklendiğinde, çıkarıldığında veya varsayılan çıkış değiştiğinde anında `IMMNotificationClient` olaylarıyla tepki verilir; Hızlı Kontroller açılışında / çıkış değişiminde anlık yenilenir (`RefreshAudioSnapshot`) ve arka plandaki 3 saniyelik sürekli `CoreAudioController` taraması kaldırıldı. Bluetooth pil taraması `20s`, boşta WinRT GSMTC yönetici tazeleme aralığı `30s` ([media.rs](aurora-rs/crates/aurora-win32/src/media.rs)) olarak güncellendi.

## v8.2.0
> Summary: Saat-hizalı boşta çekirdek bekleme ve periyodik çalışma seti kırpma ile düşük CPU/RAM yükü, fark-filtreli sistem tepsisi ve adaptif gizlilik yoklaması, üretim kodunda sıfır `.unwrap()`, `nordic-frost` / `rose-velvet` benzersiz tema adları, Türkçe mojibake otomatik onarımı ve satır içi JS kaçış güvenliği.

### İyileştirmeler
- **24 Saatlik Boşta CPU & Bellek Optimizasyonu (`main.rs`):** Boşta ana döngü bekleyişi saniye çizgisine hizalanarak (`200–1015 ms`) uyandırma sayısı azaltıldı; arka plan tepsi (`TrayApps`) taraması `20s` + imza fark filtrelemesine, gizlilik sensörü yoklaması boşta `3s` aralığına, görev çubuğu ve pencere tarama yedekleri `2.5s`/`3.2s` aralığına çekildi ve 30 dakikada bir boşta bellek kırpması (`trim_process_working_set`) eklendi.
- **Sıfır Üretim `.unwrap()` & Tema / Veri Onarımı (`popups.rs`, `tokens.rs`, `widgets_store.rs`):** Son üretim `.unwrap()` kaldırıldı (`NaiveDate::MIN` fallback); 26 temanın tamamında benzersiz adlar (`Arktik Gece`, `Bordo Kadife`) sağlandı; `widgets_layout.json` yüklemesinde çift kodlanmış Türkçe karakterler (`Yeni YÄ±l` → `Yeni Yıl`) otomatik onarılır hale getirildi.
- **Arayüz CSS & JS Güvenlik Cilası (`dock.html`, `widgets.html`, `crown.html`):** Tanımsız `--font-ui` değişkeni `--font` olarak düzeltildi; `widgets.html` üzerinde dinamik kimlik ve ses cihazı seçimlerinde `escJsAttr` + tam `escHtml` kaçışı uygulandı.

## v8.1.0
> Summary: Çakışmasız adaptif Dock motoru (`fitDockZones`), tepsi rozet/ok ayrımı, gerçek çerçevesiz `clean` widget görünümü, 8 özgün Dock stili, 8 Dinamik Ada stili + Ayarlar Tasarım Galerisi, Daily Brief / Multi-Ring Battery / Cockpit Telemetry / Atmospheric Weather amiral gemisi widget'ları ve `atelier-showcase` şablonu.

### Öne Çıkanlar
- **Çakışmasız Dock Motoru, Tepsi Rozet Ayrımı & Gerçek `clean` Widget'lar (`dock.html`):** `fitDockZones()` ve `ResizeObserver` ile tüm ekran genişliklerinde (`data-crowd="1|2|3"` + sol/orta/sağ bölge sınırı) sıfır bölge çakışması; `.tray-btn` ile `.dock-tray-chevron` yan yana konumlandırılarak sayaç rozetinin üst üste binmesi giderildi; `dw-st-clean` seçicisi Dark ve Light modlarda 8 Dock tasarımının tamamında gerçek kenarlıksız/arka plansız render sağlar; ayrıca `quick-tools` ve 1 tıkla Dock Tasarım seçicisi eklendi.
- **8 Özgün Dock Stili & 8 Dinamik Ada Stili + Tasarım Galerisi (`dock.html`, `crown.html`, `models.rs`):** `Tahoe Glass`, `Arc Split`, `Linear Studio`, `Nothing Hardware`, `Vision Orb`, `Braun Atelier`, `Zen Ghost`, `Cockpit HUD` Dock tasarımları ile `Sıvı Hap`, `Mac Çentik`, `İkili Kapsül (Twin Split)`, `Ufuk Çizgisi`, `Nothing Glyph`, `Yörünge Halka`, `Stüdyo Şerit`, `Gizli Ufuk (Stealth Horizon)` Dinamik Ada stilleri (gizlilik koruması aktifken bile özgün siluetini koruyacak şekilde) ve görsel **Ayarlar Tasarım Galerisi** sunuldu.
- **Amiral Gemisi Masaüstü Widget'ları & `atelier-showcase` (`widgets.html`, `widgets_store.rs`, `bridge.rs`):** Yeni **Günlük Özet (`daily-brief`)** widget'ı, **Çok Halkalı Pil (`multi-ring`)**, **Kokpit Telemetri (`cockpit`)** (çift radyal CPU/RAM kadranı + sparkline + ağ/disk çubukları), **Atmosferik Hava Durumu (`atmospheric`)**, güncellenmiş `world-clock` / `swiss-chrono` / `turntable` görünümleri, 6 malzeme yüzeyi ve yeni **`atelier-showcase`** masaüstü şablonu eklendi.

## v8.0.0
> Summary: Flagship tasarım dili ve 26 WCAG AA+/AAA tema, yüzey başına revizyon bazlı `iconCacheDelta` IPC ile %90+ daha küçük görev çubuğu yükleri, otomatik `wpn_snap` anlık görüntü temizliği, akıllı OmniSearch (AST hesaplama, birim/döviz, dünya saatleri ve sistem komutları) ve sıfır-hata üretim kararlılığı.

### Öne Çıkanlar
- **Flagship Tasarım & 26 WCAG AA+/AAA Tema (`tokens.rs`, `crown.html`, `widgets.html`):** 6 yeni amiral gemisi tema (`oled-carbon`, `kyoto-paper`, `nordic-frost`, `rose-velvet`, `emerald-studio`, `alabaster-mist`) ile 26 temalık gruplu Stüdyo seçici, geliştirilmiş açık-mod kontrastı, yeni `world-clock` & `forecast-strip` masaüstü widget'ları, 5 hazır widget şablonu (`applyWidgetPreset`) ve 5 Dock gösterge stili (`dot`, `bar`, `glow`, `pill`, `frame`).
- **%90+ Daha Hızlı Delta İkon IPC & Akıllı Boşta Kısma (`bridge.rs`, `main.rs`, `dock.html`, `crown.html`, `widgets.html`):** Yüzey başına FNV-1a revizyonlu `iconCacheDelta` önbelleği sayesinde tekrarlanan durum iletilerinde temel-64 ikon verisi yeniden gönderilmez; boşta CPU/RAM/ağ ve medya değişiklikleri fark eşiklemesiyle süzülür.
- **Akıllı OmniSearch & Hızlı Aksiyonlar (`calc.rs`, `dock.html`):** Güvenli AST matematik değerlendirici, birim ve canlı döviz dönüştürücü, dünya saatleri (`saat tokyo/london/newyork`), `g/yt/gh` web kısayolları ve `> lock|sleep|odak|tema|zamanlayici` sistem komutları eklendi.
- **Sıfır-Hata Sertleştirme & `wpn_snap` Temizliği (`aurora-win32`, `aurora-storage`, `aurora-core`, `webview_host.rs`):** Üretim kodundaki tüm `.unwrap()`/`panic!()` çağrıları kaldırıldı; ölü PID'lere ait `wpn_rs_*.db*` anlık görüntüleri başlangıçta ve çıkışta otomatik temizlenir; çoklu monitör Shift+Drag Snap Zone / OCR / Eyedropper / GIF yerleşimi, uyku/uyanma (`PowerResumed`) yeniden senkronizasyonu ve WinRT medya küçük resim önbelleği güçlendirildi.

## v7.3.0
> Summary: Tam çerçevesiz Stüdyo Cam görev çubuğu ve masaüstü widget mimarisi, gerçek WinRT GSMTC medya zaman çizelgesi (0:00 —●—— 2:21) + canlı sürüklenebilir sarıcı (`mediaSeek`), iki satırlı istifli dock widget'ları ve başparmak topuzlu ince ses/parlaklık kaydırıcıları.

### Öne Çıkanlar
- **Gerçek WinRT Medya Zaman Çubuğu & Sarıcı (`media.rs`, `bridge.rs`):** Windows Global System Media Transport Controls (`GetTimelineProperties` & `TryChangePlaybackPositionAsync`) ile gerçek parça süresi, anlık konum ve sürükle/tıkla sarıcı desteği eklendi.
- **Referans Seviyesi Stüdyo Cam Müzik Çubuğu (`dock.html`, `widgets.html`):** Albüm kapağı, 2 satırlı başlık/sanatçı, canlı zaman çizelgesi, buzlu cam kontroller (`|< [||] >|` + sessiz) ve `%vol` göstergesi tek kusursuz çerçevesiz şeritte birleşti; masaüstü `studio-strip` + diğer medya arketipleri ve Dinamik Ada Canlı Sahne de gerçek zaman çubuğuna kavuştu.
- **Çerçevesiz Dock & 2 Satırlı Stüdyo Widget'ları (`models.rs`, `widgets_store.rs`):** Dock widget'ları varsayılan `clean` (çerçevesiz), `studio` hava durumu/pil/CPU-RAM ve topuzlu ince ses/parlaklık çubuklarıyla güncellendi; tek seferlik şema geçişiyle mevcut kullanıcı tercihleri korunur.

## v7.2.3
> Summary: Çoklu pencere önizleme kartları (3D Yelpaze, Win11 Kartlar, Dairesel Küre, Yay Çemberi) seçim düzeltmesi, Alt+Tab odak bütünlüğü, tüm açılır menülerde tek tık dış kapanma ve eski v2.x / v3.x+ sürümlerinden doğrudan v7.2.3'e tek tık otomatik yükseltme.

### İyileştirmeler
- **Windows Kısa Yol (8.3) Test & CI Yayın Düzeltmesi:** `windowsapps_sandbox_detector_and_backslash_path_healer_work` testi `RUNNER~1` gibi Windows 8.3 geçici klasör kısaltmalarını `canonicalize` ile çözerek GitHub Actions CI yayın hattını yeşil hale getirir ve `v7.2.3` kurulumunu doğrudan `releases/latest` üzerinden yayınlar.

## v7.2.2
> Summary: Çoklu pencere önizleme kartları (3D Yelpaze, Win11 Kartlar, Dairesel Küre, Yay Çemberi), Klasör Yığını ve Hızlı Aksiyon Çemberi seçim düzeltmesi + GitHub Releases CI otomasyon uyumluluğu; eski v2.x ve v3.x+ kurulumları doğrudan v7.2.2'ye tek tıkla yükseltebilir.

### İyileştirmeler
- **GitHub Releases CI & Test Dayanıklılığı:** Başsız Windows Server CI ortamlarında masaüstü Store AppX / DPAPI varsayımlarına takılan testler koruma altına alındı; Clippy ve test adımları bağımsız tanılanabilir adımlara ayrıldı ve `v7.2.2` doğrudan GitHub Releases üzerinden tüm eski sürümlere açıldı.

## v7.2.1
> Summary: Çoklu pencere önizleme kartlarından (3D Yelpaze, Win11 Kartlar, Dairesel Küre, Yay Çemberi), Klasör Yığını ve Hızlı Aksiyon Çemberi'nden seçim yapıldığında pencere/öğe açılmamasını önleyen pointerdown dış-kapanma seçici düzeltmesi.

### Hata Düzeltmesi
- **Çoklu Pencere & Klasör Seçim Düzeltmesi ([dock.html](aurora-rs/crates/aurora-app/ui/dock.html)):** Dock dış-tıklama kapatma dinleyicisi (`pointerdown`) yanlış sınıf isimleri (`.radial-hub`, `.folder-stack-card`, `.quick-wheel-pop`) yerine gerçek öğe kimlikleri ve kart seçicileri (`#radialHub`, `#folderStackCard`, `#quickWheelPop`, `.fan3d-card`, `.win-card`, `.arc-node`, `.orb-node`, `.hub-shell-card`) ile güncellendi; kart içi tıklamalara `event.stopPropagation()` eklendi. Artık Opera vb. çoklu pencere önizlemesinden seçilen pencere ilk tıklamada anında öne gelir.

## v7.2.0
> Summary: Alt+Tab & tam ekran odak bütünlüğü, tüm Dock/Crown açılır menüleri için tek tıkla boşluğa basınca kapanma, v2.x (.NET) ve v3.x+ kurulumlarından sorunsuz tek tık otomatik yükseltme, GitHub Releases API yedekli güncelleyici ve dinamik PE sürüm bilgisi.

### Öne Çıkan Yenilikler
- **Alt+Tab Odak Bütünlüğü & Tam Ekran Koruması:** `Alt` (`VK_MENU`) basılıyken Windows 11 kabuk bastırma ve Explorer gizleme çağrıları duraklatılır; `hide_tray_window` içindeki senkron `ShowWindow` blokajı kaldırıldı, `analyze_fullscreen_and_dodge` içinden `XamlExplorerHostIslandWindow`/`MultitaskingViewFrame` dışlandı ve Aurora içi odaklar kapandığında klavye odağı son aktif kullanıcı penceresine (`last_external_hwnd`) geri verilir.
- **Tüm Açılır Menüler İçin Tek Tık Dış Kapanma:** Alt Tepsi, Hızlı Kontroller, Takvim/Bildirim, Widget Seçici, Dairesel Küre, Klasör Yığını ve üst Canlı Sahne için evrensel dış tıklama izleme (`setDockPopoverState`, `setCrownStageState`, `want_watch_clicks`) + Dock içi boş alan `pointerdown` kapatması eklendi.
- **Eski Sürümlerden (`v2.x` & `v3.x+`) Kesintisiz Otomatik Yükseltme:** `aurora-setup` artık eski `v2.x` güncelleyicisinin gönderdiği `--update --wait-pid=<PID>` parametrelerini tam olarak işleyip atomik kurulum ve yeniden başlatma yapar; `aurora-storage::updater` GitHub Releases API JSON yedeği içerir ve tüm PE sürüm kaynakları dinamik olarak `Cargo.toml` sürümüne bağlandı.

## v7.1.0
> Summary: Gerçek Windows 11 sistem tepsisi keşfi (NotifyIconSettings + 32 uygulama + akıllı pencere/AUMID açılışı) ve alt Dock üzerinden üst Dinamik Ada'yı açmadan yukarı doğru açılan OmniSearch.

### Öne Çıkan Yenilikler
- **Gerçek Windows 11 Sistem Tepsisi Keşfi:** Canlı `HKCU\Control Panel\NotifyIconSettings` kayıt defteri + çalışan süreç anlık görüntüsü eşleştirilerek `GlobalProtect`, `MuMuPlayer`, `RustWTM`, `WhatsApp`, `Spotify`, `Teams`, `Docker Desktop` dahil 32 arka plan tepsi uygulaması gerçek ikonlarıyla gösterilir ve önce açık pencereye odaklanır, yoksa AUMID/EXE üzerinden başlatılır.
- **Alt Dock Üzerinde Açılan OmniSearch:** Başlat / Ara düğmesine tıklandığında arama penceresi üst Dinamik Ada'yı tetiklemeden doğrudan alt Dock'un hemen üzerinde açılır.

## v7.0.0
> Summary: 10 özgün kabuk tasarım mimarisi, 6 Dinamik Ada stili + 3 boşta davranışı + 4 sekmeli Canlı Sahne, sadeleştirilmiş yerel Windows / Aurora Yansıtma bildirim seçici, 20 WCAG AA+ tema ve duvar kağıdı vurgu rengi.

### Öne Çıkan Yenilikler
- **10 Kabuk Tasarım Mimarisi:** `Tahoe Cam`, `Nothing Donanım`, `Linear Stüdyo`, `Vision Küre`, `Arc Bölünmüş`, `Braun Atölye`, `Swiss Editoryal`, `Cockpit HUD`, `Fluent Mica` ve `Zen Hayalet` birbirinden bağımsız geometri, ızgara ve yerleşim kurallarıyla çalışır.
- **Yeni Nesil Dinamik Ada & 4 Sekmeli Canlı Sahne:** 6 görsel ada stili (`Sıvı Hap`, `Mac Çentik`, `Ufuk Çizgisi`, `Nothing Kapsül`, `Cam Şerit`, `Yörünge Halka`) + 3 boşta modu (`Sıvı Kapsül`, `Ufuk Çizgisi`, `Akış`) ve `Canlı Sahne · Hızlı Kontrol · Araçlar · Telemetri` sekmeleri; gereksiz ada ses kontrolü kaldırılıp çift Windows bildirimi engellendi.
- **20 WCAG AA+ Tema + Duvar Kağıdı Otomatik Vurgu:** Duvar kağıdından çıkarılan baskın renkler WCAG AA kontrastına göre dengelenir.

## v6.0.0
> Summary: Tam ekran video/oyun algılama iyileştirmeleri, 5 yüzey stiliyle geliştirilmiş masaüstü widget motoru ve yeni nesil görsel kalite güncellemesi.

### Öne Çıkan Yenilikler
- **Tam Ekran Medya Koruması & Widget Stilleri:** Video tam ekran yapıldığında Dock/Crown otomatik gizlenir; saat, müzik, AI kota, pil ve sistem widget'ları 5 yüzey kaplaması ve 3 boyut seçeneğiyle genişletildi.

## v5.0.0
> Summary: Java/Swing/Electron/UWP pencere odaklama & simge durumuna küçültme güvenilirliği, tam ekran gizleme doğruluk düzeltmeleri ve endüstriyel tasarım dili yenilemesi.

### Öne Çıkan Yenilikler
- **Endüstriyel Pencere Aktivasyonu (`focus_window`):** Java/Swing, Electron ve çoklu monitör pencerelerinde Z-sırası ve öne getirme güvenilirliği güçlendirildi; Dock üzerinden açık pencereye tekrar tıklandığında simge durumuna küçültme/geri getirme dengelendi.

## v4.2.0
> Summary: Sabit zıplamayan uygulama sıralaması + elle sürükle-bırak sabitleme, 4 bölgeli 14 Pro Dock widget'ı, uygulama bazlı canlı ses rozeti & Alt+Tekerlek ve 6 dilimli Hızlı Aksiyon Çemberi.

## v4.0.0
> Summary: Aurora OS Studio & Masaüstü Widget Motoru — Windows 11 tanıdık alt görev çubuğu ve sağ alt Hızlı Kontroller/Takvim, 4 seçilebilir çoklu pencere dallanma stili, 12 WCAG AA+ tema + otomatik gündüz/gece geçişi, pencerelerin arkasında çalışan 10 özelleştirilebilir masaüstü widget'ı (Saat, Vinil Müzik, Bluetooth/Laptop Pil Halkaları, Windows DPAPI şifreli ChatGPT/Gemini/Claude AI Kota Takibi), sakin üst Dinamik Ada ve Apple/Linear kenar çubuklu ayarlar.

### Öne Çıkan Yenilikler
- **Windows 11 Tanıdık Alt Çubuk + Sağ Alt Hızlı Kontroller & Takvim:**
  - Solda net `✦` Başlat & Ara + klasörler, ortada sabitli/açık uygulamalar, sağda gizli simgeler, `Wi-Fi · Ses · Pil %` (fare tekerleğiyle ses ayarı + tıklayınca sağ alt Hızlı Kontroller), `Saat · Tarih · 🔔` (tıklayınca sağ alt Bildirimler & Takvim/Ajanda) ve boş çubuğa sağ tık menüsü.
- **4 Seçilebilir Çoklu Pencere Dallanma Stili & 3 İkon Hover Efekti:**
  - `Dairesel Dallanan Küre (Dendritic)`, `3D Yelpaze Kartlar`, `Win11 Modern Kartlar` ve `Yay Çemberi (Prism Arc)` + `Hafif Yükselme / Dalga / Işıltı` ikon efektleri.
- **10 Özelleştirilebilir Masaüstü Widget Motoru (`HWND_BOTTOM`, Tek Paylaşımlı WebView2):**
  - Pencerelerin arkasında yaşar, boş masaüstünde `%100` tıklama geçirgendir (`SetWindowRgn`), tam ekran oyun/videoda animasyonları `%0` CPU için durdurur, kapalıyken `0 MB` yüzey RAM'i harcar.
  - 10 widget: **Saat Stüdyosu** (5 stil), **Müzik Çalar** (Vinil/Cam/Şerit), **Bluetooth & Laptop Pil Halkaları**, **AI Kota Takibi** (ChatGPT/Gemini/Claude — Windows DPAPI şifreli API canlı sorgusu + yerel CLI log tarayıcı + abonelik sayacı), **Hava Durumu**, **Sistem Telemetri**, **Takvim & Ajanda**, **Yapışkan Cam Not**, **Pomodoro Odak**, **Hızlı Başlatıcı** + 16px manyetik ızgaralı Düzenleme Modu.
- **12 WCAG AA+ Tema + 3 Deneyim Şablonu + Kenar Çubuklu Ayarlar:**
  - 5 yeni tema (`Nordic Frost`, `Warm Latte`, `Midnight Emerald`, `Sunset Kyoto`, `True OLED`), 3 köşe yuvarlaklığı (`Keskin / Modern / Kapsül`), otomatik gündüz/gece teması ve Apple/Linear tarzı 6 bölümlü sade Türkçe ayarlar.

## v3.0.0
> Summary: Saf Rust Win32 çekirdek motoru + tek paylaşımlı ultra-hafif WebView2 renderer (sıfır .NET 10, sıfır harici DLL, 3.39 MB tek dosya kurulum), Dairesel Dallanan Pencere Küresi, canlı laptop + bağlı Bluetooth pil göstergesi, olay-tabanlı sıfır-sorgulu pano, endüstriyel kilitlenmez girdi/odak mimarisi ve boşta 53 MB WorkingSet / %0.05 CPU yükü.

### Öne Çıkan Yenilikler
- **Saf Rust Win32 Motoru + Tek Paylaşımlı WebView2 (`--process-per-site`):**
  - `.NET 10` çalışma zamanı ve 220+ harici DLL tamamen kaldırıldı; tek statik `aurora.exe` + `0.7 MB` Watchdog.
  - Tüm monitörlerde yalnızca **1 paylaşımlı Chromium renderer**, `COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW` ve kontrollü bellek kırpma ile gerçek ölçülen boşta yük: **53.0 MB toplam WorkingSet RAM** (`aurora.exe` `8.0 MB`), **%0.052 CPU**, **40 ms Crown / 72 ms Dock soğuk başlatma**.
  - **Sıfır Pil/SSD İsrafı:** Pano izleme Windows `WM_CLIPBOARDUPDATE` olayına taşındı (sıfır periyodik `OpenClipboard` çakışması); Windows bildirim veritabanı (`wpndatabase.db`) yalnızca dosya değişiklik damgası değiştiğinde okunuyor.
- **Endüstriyel Kilitlenmez Girdi, Odak ve Tıklama Geçirgenliği:**
  - `AttachThreadInput` tamamen kaldırıldı; bloklamasız `WH_KEYBOARD_LL` / `WH_MOUSE_LL`, Türkçe Q `AltGr` ve `Alt+Tab` korumalı `Alt+Sürükle`, `WS_EX_TRANSPARENT` + fiziksel tuş emniyetli Snap Zones, `ResizeObserver` senkronlu piksel-kesin `SetWindowRgn`, Windows Foreground Lock'a dayanıklı tek-tık dış-kapanma ve kademeli kendi kendini onaran soğuk başlatma bekçisi.
- **Yeni Dairesel Dallanan Pencere Küresi & Canlı Pil/Bluetooth:**
  - Çoklu pencere grupları için sıfır-kaymalı, organik kavisli dallı dairesel cam küreler + DWM canlı önizlemenin hemen altında tek ince kontrol şeridi (`Sol · Sağ · 50/50 · Üstte · + · ×`).
  - Üst Damla, Üst Çubuk ve Kontrol Güvertesinde anlık (`WM_POWERBROADCAST`) dinamik doluluklu laptop pil göstergesi; Bluetooth tarafında `DEVPKEY_Device_ContainerId` + `DEVPKEY_Device_IsConnected` filtresiyle yalnızca o an aktif bağlı cihazlar ve gerçek pil yüzdeleri.
- **3.39 MB Saf Rust Atomik Kurulum Paketi (`aurora-setup`):**
  - `92.4 MB` .NET kurulumu yerine zstd-19 sıkıştırmalı **`3.39 MB`** sıfır-UAC kurulum sihirbazı; çalışan eski sürümün üzerine dosya kilidine takılmadan 12 denemeli atomik yükseltme yapar ve `%LOCALAPPDATA%\ProjectAurora\data\` içindeki tüm v2.x verilerini %100 korur.
  - `Alt+Shift+R` başka bir sürücü tarafından tutuluyorsa GIF kaydedici için otomatik `Ctrl+Alt+Shift+R` yedek kısayolu kaydedilir (`5/5` kısayol aktif).

## v2.5.1
> Summary: Sabit Bar ↔ Akıllı Kaçınma geçişinde pencerelerin periyodik büyüyüp küçülmesini tamamen bitiren gerçek Win32 AppBar (`SHAppBarMessage`) altyapısı + sadece renk değil silüet, kart, sekme, simge çerçevesi ve gösterge mimarisiyle tamamen ayrışan 6 modern 2026 görsel stili.

### Öne Çıkan Yenilikler
- **Sıfır Titreme / Sıfır Yeniden Boyutlandırma Döngüsü (Native Win32 AppBar):** Sabit Bar modunda Windows Explorer ile çakışan periyodik `SPI_SETWORKAREA` zamanlayıcısı tamamen kaldırıldı; yerine her monitör için görünmez, tıklamayı geçiren gerçek Win32 AppBar (`SHAppBarMessage ABM_NEW / ABM_QUERYPOS / ABM_SETPOS / ABM_REMOVE`) kaydı eklendi. Sabit açıldığında tüm açık pencereler tek seferde barın hemen üstüne kusursuz hizalanır; sabit kapatıldığında ise tek seferde %100 tam ekrana açılır ve bir daha asla büyüyüp küçülmez (`DWMWA_EXTENDED_FRAME_BOUNDS` ile Electron/Chromium/WhatsApp pencereleri dahil). `explorer.exe` yeniden başlarsa `TaskbarCreated` mesajıyla otomatik toparlar.
- **Gerçekten Farklı 6 Modern Görsel Stil (Renk Değişimi Değil, Tam Mimari Fark):**
  - **Liquid Glass 26:** Kavisli optik cam üst kırılma yansıması, akıcı üst damla ve parlak kapsül gösterge.
  - **Bento Silk:** Sıfır neon parlamalı, sıcak taş tepsi üzerinde yükseltilmiş mat beyaz porselen bento kartlar, porselen sekme çubuğu ve net nokta göstergesi.
  - **Linear Swiss:** Mat karbon yüzey, alt çizgili İsviçre sekme çubuğu (`border-bottom`), başlık ayraçlı düz kartlar, sol şeritli aktif anahtarlar ve jilet 2px simge alt çizgisi.
  - **Mono Matrix:** Görünür nokta matris doku, kesikli donanım çerçeveleri, %50 tam dairesel simge soketleri, 3'lü LED matris aktif göstergesi ve büyük harfli mono tipografi.
  - **Spatial Vision:** Havada süzülen çift cam kenarlıklı tam kapsül üst ada ve Dock, %50 dairesel ışık halkalı simge baloncukları ve buzlu beyaz uzamsal odak sekmeleri.
  - **Cyber HUD:** Açılı trapez (`clip-path`) üst çentik, köşe nişangah çerçeveleri, teknik blueprint ızgarası, üst lazer rayı ve köşeli taktik simge bölmeleri.
- **Tema Bazlı Renk Özelleştirme Korundu:** Tüm 6 görsel stilin kendi renkleri (Vurgu 1/2, Yüzey 1/2, Metin, Opaklık) Stüdyo içinden canlı olarak özelleştirilmeye devam eder.

## v2.5.0
> Summary: Tek tıkla Sabit Bar (52 px uçtan uca ince görev çubuğu, 0 px duvar kağıdı sızıntısı) ↔ Yüzen Intellihide geçişi + 6 farklı 2026 mimari tema (Liquid Glass 26, Bento Silk, Linear Precision, Mono Matrix, Spatial Vision, Cyber Prism) ve her tema için ayrı kaydedilen canlı renk özelleştirici.

### Öne Çıkan Yenilikler
- **Sabit Bar ↔ Akıllı Kaçınma (Tek Tık Pin Geçişi):** Dock üzerindeki Sabit (Pin) butonuna basıldığında Dock uçtan uca kenara sıfır oturan ince bir görev çubuğuna (`Kompakt 44 px / Standart 52 px / Geniş 60 px`) dönüşür — duvar kağıdı sızıntısı ve kesik masaüstü ikonları tamamen ortadan kalkar, Antigravity/WhatsApp mesaj kutuları asla kapanmaz. Pin kaldırıldığında doğrudan Akıllı Kaçınma (yüzen Kristal Pill) moduna geçer, çalışma alanı %100'e geri açılır ve en alt kenar tetiklemesi daraltılarak yazı kutularına tıklarken yanlışlıkla açılma engellenir.
- **Sabit Bar Düzen Seçeneği:** Stüdyo'dan tek tıkla `Merkez Odaklı` veya `3 Bölgeli (Sol: Ara · Orta: Uygulamalar · Sağ: Araçlar)` düzen seçilebilir.
- **2026 Çok-Mimarili Tasarım Sistemi (6 Farklı Tema Mimarisi):** Yalnızca renk değişimi değil; her biri farklı geometri, yüzey dokusu, kenarlık, üst ada silüeti ve aktif uygulama göstergesine sahip 6 modern tema: **Liquid Glass 26**, **Bento Silk (Açık)**, **Linear Precision**, **Mono Matrix** *(yeni — dot-matrix + monospace telemetri + sinyal LED)*, **Spatial Vision** ve **Cyber Prism**.
- **Her Tema İçin Canlı Renk Özelleştirici:** Stüdyo sekmesinde her temanın **Vurgu 1, Vurgu 2, Yüzey 1, Yüzey 2, Metin** renkleri ve **Yüzey Opaklığı (%55–%100)** canlı olarak değiştirilebilir, 8 hazır modern palet uygulanabilir, WCAG AA okunabilirlik oranı anlık izlenebilir ve her temanın özel renkleri ayrı ayrı kaydedilir.

## v2.4.1
> Summary: Tıklanabilir canlı bildirimler (WhatsApp, Antigravity, Teams, Ekran Alıntısı derin bağlantı) + açılış sonrası Explorer yarışını engelleyen, yoğunluğa duyarlı (Kompakt/Standart/Rahat) ve kendi kendini iyileştiren Dock Çalışma Alanı (`Alan Ayır`) koruması.

### Öne Çıkan Yenilikler
- **Tıklanabilir Canlı Bildirimler (Native Deep-Link):** Üstte beliren bildirim kartına (`Aç ↗`), Zil açılır penceresine veya Telemetri bildirim satırına tıkladığınızda ilgili uygulama ve doğrudan o sohbet/konuşma açılır (`whatsapp:`, `antigravity-ide:`, `ms-screensketch:`, `msteams:` protokolleri + Store/MSIX uygulamaları için COM `IApplicationActivationManager` AUMID + açık pencere odaklama).
- **Kendi Kendini İyileştiren Dock Çalışma Alanı (`Alan Ayır: Açık`):** Açılışta Windows Explorer'ın `ABM_SETSTATE` sonrası çalışma alanını sıfırlama yarış koşulu giderildi; gecikmeli doğrulama, ekran değişikliği ve pasif 0-CPU kalp atışı koruması eklendi. Artık tüm monitörlerde (100% ve 125%+ DPI dahil) Dock yoğunluğuna (`Kompakt 64 px`, `Standart 72 px`, `Rahat 82 px`) ve `Alt+Sağ Tık` ölçeğine göre birebir temiz boşluk ayrılır; Antigravity, WhatsApp ve Discord yazı kutuları asla kapanmaz.
- **Sürüm Yükseltme Uyumluluğu:** `v2.3.2` ve öncesi ayarlardan yükselten kullanıcılar için `Alan Ayır` varsayılan olarak otomatik etkin gelir; `Otomatik Gizle` modunda alan %100'e geri açılır.

## v2.4.0
> Summary: Tıklanabilir canlı bildirimler (WhatsApp sohbetine, Antigravity konuşmasına, Teams ve Ekran Alıntısı'na doğrudan derin bağlantı) ve tam ekran pencerelerin yazı kutularını asla kapatmayan otomatik Dock Çalışma Alanı (Alan Ayır) rezervasyonu.

### Öne Çıkan Yenilikler
- **Tıklanabilir Canlı Bildirimler (Native Deep-Link):** Üstte beliren bildirim kartına (`Aç ↗`), Zil açılır penceresindeki veya Telemetri listesindeki herhangi bir bildirime tıkladığınızda ilgili uygulama ve doğrudan o mesaj/konuşma açılır (`ms-screensketch:`, `antigravity-ide:`, `whatsapp:`, `msteams:` protokolleri + WhatsApp/Store uygulamaları için COM `IApplicationActivationManager` AUMID + açık pencere odaklama).
- **Dock Çalışma Alanı Ayırma (`Alan Ayır: Açık`):** Aurora artık alt/sol/sağ Dock için Windows `WorkArea` alanında DPI ve ölçeğe tam uyumlu bir boşluk ayırır; Antigravity, WhatsApp, Discord, Opera ve VS Code gibi tam ekran pencereler Dock'un hemen üstünde/yanında biter, yazı yazma kutuları asla kapanmaz! Tam ekran oyun/videolar yine %100 ekranı kaplar; isterseniz *Stüdyo → Alan Ayır* ile tek tıkla açıp kapatabilirsiniz.
- **Akıllı Kaçınma & Mevcut Pencereler:** Açık haldeki tam ekran pencereler bile anında yeni alana hizalanır; `Otomatik Gizle` modunda alan otomatik olarak %100'e geri açılır.

## v2.3.2
> Summary: Windows 11 eski ses/parlaklık çubuğu ve çift çıkan sağ-alt bildirim kutularının anlık (<1 ms) bastırılması + USB/Bluetooth kulaklık ses tekeri için canlı CoreAudio geri çağrımı.

### Öne Çıkan Yenilikler
- **Eski Windows Ses & Parlaklık Çubuğu Tamamen Bastırıldı:** Klavye, Lenovo Fn ve Logitech G HUB/medya tekeri enjekte ses tuşları doğrudan yakalanır; USB/Bluetooth kulaklık tekerinden gelen donanım değişimleri ise canlı CoreAudio `IAudioEndpointVolumeCallback` (< 2 ms) ve `EVENT_OBJECT_UNCLOAKED` (`0x8018`) kancasıyla Windows 11'in alt-orta ses kutusunu göstermeden anında Aurora Üst Damla'ya yönlendirir.
- **Çift Çıkan Windows Sağ-Alt Bildirimleri Bastırıldı:** Aurora'nın Bildirim Köprüsü açıkken Windows 11'in `ShellExperienceHost`/`ShellHost` (`Yeni bildirim` / `New notification`) sağ-alt bildirim penceresi uncloak anında (< 1 ms) gizlenir; `wpndatabase.db` ve İşlem Merkezi bozulmadan tüm bildirimler yalnızca Aurora Üst Damla'da görünür.
- **Anlık Üst Hap Ses Senkronizasyonu:** Ses değiştirildiğinde Üst Damla'daki `%` göstergesi ile canlı OSD çubuğu gecikmesiz aynı karede güncellenir.

## v2.3.1
> Summary: Tüm güncel özellikleri kapsayan 6 adımlı interaktif Özellik Turu (canlı tema/Dock seçici, DDC/CI, Bluetooth Pil, Gizlilik LED, 3 Bölgeli Drop + QR AirDrop, GIF/OCR, Telemetri ve kısayol haritası).

### Öne Çıkan Yenilikler
- **6 Adımlı İnteraktif Özellik Turu (`Hızlı Tur`):** Üstte tıklanabilir 6 bölüm sekmesi, ilerleme çubuğu, klavye (`← / → / ESC`) gezintisi ve her adımda ilgili sekme veya OmniSearch'e tek tıkla geçiş düğmesi.
- **Canlı Kurulum Adımı (Adım 1):** Tema ailesi, Dock konumu (`Alt / Sol / Sağ`) ve Dock davranışı tur açıkken canlı önizlenerek değiştirilebilir.
- **Eksiksiz Özellik Rehberi (Adım 2–6):** Canlı Donanım OSD, Harici Monitör DDC/CI (EDID), Bluetooth Pil yüzdeleri, Kamera/Mikrofon Gizlilik LED'i, sıfır kaymalı Fitts Yasası Dock, `Alt+Sürükle`, `Shift+Sürükle` Snap Zones, 3 Bölgeli Drop + Yerel QR AirDrop, SQLite Pano Kasası & Oto-Yapıştır, 10 FPS Bayer GIF Kaydedici, Çevrimdışı OCR, Renk Damlalığı, Telemetri SVG Eğrileri, OmniSearch kısayol haritası ve SHA-256 GitHub otomatik güncelleme tek rehberde toplandı.

## v2.3.0
> Summary: Tek merkezi uyku destekli hit-test motoru ve tek-renderer düşük bellekli WebView2 ile uzun süreli CPU/RAM optimizasyonu, tam modüler kod mimarisi, 8 Açık Tema yüzeyi piksel doğrulaması ve yeni vitrin dokümantasyonu.

### Öne Çıkan Yenilikler
- **Uzun Süreli CPU & Bellek Optimizasyonu:** 6 ayrı 16 ms yüzey zamanlayıcısı tek merkezi imleç-delta `SurfaceHitTestCoordinator` yapısında birleştirildi; imleç hareketsizken sıfır Win32 yüküyle otomatik 100 ms uyku moduna geçer, ilk piksel hareketinde anında 60 Hz'e uyanır.
- **Düşük Bellekli WebView2 Motoru:** Tek paylaşımlı Chromium renderer (`--renderer-process-limit=1`), kapalı BFCache/SpareRenderer ve açılış ikon çözümlemesi sonrası otomatik bellek kırpma + 6 sn arka plan tepsi önbelleği.
- **8/8 Açık Tema Yüzeyi Tam Doğrulandı:** Kontrol Merkezi, Telemetri, Süper Raf, Stüdyo, Omnibar, Sistem Tepsisi, Yatay Kristal Dock ve Dikey Dock'un tamamı `Aurora Glass (Açık)` temasında piksel piksel doğrulandı.
- **Temiz Modüler Mimari:** `Program.cs` 5 alan modülüne (`Coordinator/`), `AuroraSurfaceTemplates.cs` ise 6 okunabilir şablon parçasına (`Host/Templates/`) ayrıldı.
- **Akıllı Release Notları & Vitrin:** Otomatik güncelleme bildirimleri artık doğrudan bu dosyadaki özet notu kullanır; yeni cam squircle ikonu ve Koyu/Açık tema galerisiyle `README.md` yenilendi.

## v2.2.2
> Summary: Özel 7 boyutlu (16–256 px) Aurora cam squircle uygulama ikonu, kurulum sihirbazı logosu, Masaüstü/Başlat kısayol ikonları ve anlık Shell ikon önbelleği yenileme.

- `Aurora.App.exe`, `Aurora-Kurulum-v*-x64.exe`, Masaüstü & Başlat kısayolları ve Windows Yüklü Uygulamalar kaydı yeni çok boyutlu `aurora.ico` ile güncellendi.

## v2.2.1
> Summary: Gerçek EDID+DXVA2 DDC/CI harici monitör parlaklığı, Bluetooth cihaz kategori ikonları, GIF kayıt çerçevesi + Bayer dithering, Gizlilik LED hayalet koruması ve çift-tık süreç kapatma.

- Windows `dxva2.dll` `hPhysicalMonitor = 0` uyumluluk düzeltmesi, gerçek EDID monitör isimleri, son-değer-kazanır I2C yazma birleştirme ve Açık Tema WCAG AA+ kontrast iyileştirmeleri.
