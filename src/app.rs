use crate::content::{self, BatchEntry, ContentFields, ContentKind, WifiSecurity};
use crate::qr::{
    self, ErrorCorrection, GradientMode, LoadedLogo, ModuleShape, QrDiagnostics, QrStyle,
};
use eframe::egui::{self, Color32, RichText, TextureHandle, TextureOptions};
use rfd::FileDialog;

pub struct QrStudioApp {
    workspace: WorkspaceTab,
    content_kind: ContentKind,
    fields: ContentFields,
    style: QrStyle,
    logo: Option<LoadedLogo>,
    logo_revision: u64,
    texture: Option<TextureHandle>,
    preview_error: Option<String>,
    preview_key: Option<PreviewKey>,
    diagnostics: Option<QrDiagnostics>,
    status: Option<StatusMessage>,
    recent_exports: Vec<String>,
    batch_input: String,
    batch_format: BatchFormat,
    batch_selected: usize,
}

impl QrStudioApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_theme(&cc.egui_ctx);

        Self {
            workspace: WorkspaceTab::Studio,
            content_kind: ContentKind::Text,
            fields: ContentFields::default(),
            style: QrStyle::default(),
            logo: None,
            logo_revision: 0,
            texture: None,
            preview_error: None,
            preview_key: None,
            diagnostics: None,
            status: None,
            recent_exports: Vec::new(),
            batch_input: content::sample_batch_input().to_owned(),
            batch_format: BatchFormat::Both,
            batch_selected: 0,
        }
    }

    fn sync_batch_selection(&mut self) {
        if let Ok(entries) = self.parsed_batch_entries() {
            if entries.is_empty() {
                self.batch_selected = 0;
            } else if self.batch_selected >= entries.len() {
                self.batch_selected = entries.len() - 1;
            }
        } else {
            self.batch_selected = 0;
        }
    }

    fn refresh_preview(&mut self, ctx: &egui::Context) {
        let payload = match self.current_preview_payload() {
            Ok(payload) => payload,
            Err(err) => {
                self.texture = None;
                self.preview_key = None;
                self.preview_error = Some(err);
                self.diagnostics = None;
                return;
            }
        };

        let next_key = PreviewKey {
            payload: payload.clone(),
            style: self.style.clone(),
            logo_revision: self.logo_revision,
        };

        if self.preview_key.as_ref() == Some(&next_key) {
            self.preview_error = None;
            return;
        }

        match qr::build_preview(&payload, &self.style, self.logo.as_ref()) {
            Ok(image) => {
                if let Some(texture) = &mut self.texture {
                    texture.set(image, TextureOptions::NEAREST);
                } else {
                    self.texture =
                        Some(ctx.load_texture("qr-preview", image, TextureOptions::NEAREST));
                }

                self.preview_key = Some(next_key);
                self.preview_error = None;
                self.diagnostics = qr::analyze(&payload, &self.style, self.logo.as_ref()).ok();
            }
            Err(err) => {
                self.texture = None;
                self.preview_key = None;
                self.preview_error = Some(err);
                self.diagnostics = None;
            }
        }
    }

    fn current_preview_payload(&self) -> Result<String, String> {
        match self.workspace {
            WorkspaceTab::Studio => content::build_payload(self.content_kind, &self.fields),
            WorkspaceTab::Batch => self.selected_batch_entry().map(|entry| entry.payload),
        }
    }

    fn current_file_stem(&self) -> String {
        match self.workspace {
            WorkspaceTab::Studio => content::suggested_file_stem(self.content_kind, &self.fields),
            WorkspaceTab::Batch => self
                .selected_batch_entry()
                .map(|entry| entry.name)
                .unwrap_or_else(|_| "qr-kod".to_owned()),
        }
    }

    fn parsed_batch_entries(&self) -> Result<Vec<BatchEntry>, String> {
        content::parse_batch_entries(&self.batch_input)
    }

    fn selected_batch_entry(&self) -> Result<BatchEntry, String> {
        let entries = self.parsed_batch_entries()?;
        let index = self.batch_selected.min(entries.len().saturating_sub(1));
        entries
            .get(index)
            .cloned()
            .ok_or_else(|| "Batch listesinde secili bir kayit yok.".to_owned())
    }

    fn save_current_png(&mut self) {
        let payload = match self.current_preview_payload() {
            Ok(payload) => payload,
            Err(err) => {
                self.status = Some(StatusMessage::error(err));
                return;
            }
        };

        let suggested_name = format!("{}.png", self.current_file_stem());
        let picked = FileDialog::new()
            .add_filter("PNG image", &["png"])
            .set_title("PNG olarak kaydet")
            .set_file_name(&suggested_name)
            .save_file();

        if let Some(path) = picked {
            match qr::save_png(&payload, &self.style, self.logo.as_ref(), &path) {
                Ok(saved_to) => {
                    self.push_recent_export(format!("PNG kaydedildi: {}", saved_to.display()));
                    self.status = Some(StatusMessage::success(format!(
                        "PNG kaydedildi: {}",
                        saved_to.display()
                    )));
                }
                Err(err) => self.status = Some(StatusMessage::error(err)),
            }
        }
    }

    fn save_current_svg(&mut self) {
        let payload = match self.current_preview_payload() {
            Ok(payload) => payload,
            Err(err) => {
                self.status = Some(StatusMessage::error(err));
                return;
            }
        };

        let suggested_name = format!("{}.svg", self.current_file_stem());
        let picked = FileDialog::new()
            .add_filter("SVG vector", &["svg"])
            .set_title("SVG olarak kaydet")
            .set_file_name(&suggested_name)
            .save_file();

        if let Some(path) = picked {
            match qr::save_svg(&payload, &self.style, self.logo.as_ref(), &path) {
                Ok(saved_to) => {
                    self.push_recent_export(format!("SVG kaydedildi: {}", saved_to.display()));
                    self.status = Some(StatusMessage::success(format!(
                        "SVG kaydedildi: {}",
                        saved_to.display()
                    )));
                }
                Err(err) => self.status = Some(StatusMessage::error(err)),
            }
        }
    }

    fn export_batch(&mut self) {
        let entries = match self.parsed_batch_entries() {
            Ok(entries) => entries,
            Err(err) => {
                self.status = Some(StatusMessage::error(err));
                return;
            }
        };

        let Some(folder) = FileDialog::new()
            .set_title("Batch export klasoru sec")
            .pick_folder()
        else {
            return;
        };

        for entry in &entries {
            let base = folder.join(&entry.name);
            match self.batch_format {
                BatchFormat::Png => {
                    if let Err(err) =
                        qr::save_png(&entry.payload, &self.style, self.logo.as_ref(), &base)
                    {
                        self.status = Some(StatusMessage::error(err));
                        return;
                    }
                }
                BatchFormat::Svg => {
                    if let Err(err) =
                        qr::save_svg(&entry.payload, &self.style, self.logo.as_ref(), &base)
                    {
                        self.status = Some(StatusMessage::error(err));
                        return;
                    }
                }
                BatchFormat::Both => {
                    if let Err(err) =
                        qr::save_png(&entry.payload, &self.style, self.logo.as_ref(), &base)
                    {
                        self.status = Some(StatusMessage::error(err));
                        return;
                    }
                    if let Err(err) =
                        qr::save_svg(&entry.payload, &self.style, self.logo.as_ref(), &base)
                    {
                        self.status = Some(StatusMessage::error(err));
                        return;
                    }
                }
            }
        }

        self.push_recent_export(format!(
            "{} adet QR batch export edildi: {}",
            entries.len(),
            folder.display()
        ));
        self.status = Some(StatusMessage::success(format!(
            "{} adet QR disa aktarildi: {}",
            entries.len(),
            folder.display()
        )));
    }

    fn load_logo(&mut self) {
        let picked = FileDialog::new()
            .add_filter("Image", &["png", "jpg", "jpeg", "webp", "bmp", "ico"])
            .set_title("Logo sec")
            .pick_file();

        if let Some(path) = picked {
            match qr::load_logo(&path) {
                Ok(logo) => {
                    self.logo = Some(logo);
                    self.logo_revision = self.logo_revision.saturating_add(1);
                    self.status = Some(StatusMessage::success("Logo yuklendi."));
                }
                Err(err) => self.status = Some(StatusMessage::error(err)),
            }
        }
    }

    fn clear_logo(&mut self) {
        self.logo = None;
        self.logo_revision = self.logo_revision.saturating_add(1);
        self.status = Some(StatusMessage::info("Merkez logo kaldirildi."));
    }

    fn import_batch_file(&mut self) {
        let picked = FileDialog::new()
            .add_filter("Text", &["txt", "csv"])
            .set_title("Batch listesi sec")
            .pick_file();

        if let Some(path) = picked {
            match std::fs::read_to_string(&path) {
                Ok(content) => {
                    self.batch_input = content;
                    self.batch_selected = 0;
                    self.status = Some(StatusMessage::success(format!(
                        "Batch listesi yuklendi: {}",
                        path.display()
                    )));
                }
                Err(err) => self.status = Some(StatusMessage::error(err.to_string())),
            }
        }
    }

    fn reset_style(&mut self) {
        self.style = QrStyle::default();
        self.status = Some(StatusMessage::info(
            "Gorsel ayarlar varsayilan Pro duzenine dondu.",
        ));
    }

    fn apply_style_preset(&mut self, preset: StylePreset) {
        match preset {
            StylePreset::Signature => {
                self.style.dark_color = Color32::from_rgb(24, 38, 73);
                self.style.gradient_color = Color32::from_rgb(44, 104, 184);
                self.style.light_color = Color32::from_rgb(252, 248, 241);
                self.style.gradient_mode = GradientMode::Solid;
                self.style.module_shape = ModuleShape::Rounded;
                self.style.finder_accent_enabled = true;
                self.style.finder_color = Color32::from_rgb(209, 88, 55);
                self.style.transparent_background = false;
            }
            StylePreset::Midnight => {
                self.style.dark_color = Color32::from_rgb(18, 28, 61);
                self.style.gradient_color = Color32::from_rgb(17, 185, 190);
                self.style.light_color = Color32::from_rgb(241, 249, 255);
                self.style.gradient_mode = GradientMode::Diagonal;
                self.style.module_shape = ModuleShape::Rounded;
                self.style.finder_accent_enabled = true;
                self.style.finder_color = Color32::from_rgb(13, 118, 166);
                self.style.transparent_background = false;
            }
            StylePreset::Sunset => {
                self.style.dark_color = Color32::from_rgb(130, 44, 29);
                self.style.gradient_color = Color32::from_rgb(233, 138, 37);
                self.style.light_color = Color32::from_rgb(255, 245, 232);
                self.style.gradient_mode = GradientMode::Horizontal;
                self.style.module_shape = ModuleShape::Rounded;
                self.style.finder_accent_enabled = true;
                self.style.finder_color = Color32::from_rgb(94, 35, 25);
                self.style.transparent_background = false;
            }
            StylePreset::Glass => {
                self.style.dark_color = Color32::from_rgb(23, 38, 53);
                self.style.gradient_color = Color32::from_rgb(63, 110, 126);
                self.style.light_color = Color32::from_rgb(255, 255, 255);
                self.style.gradient_mode = GradientMode::Vertical;
                self.style.module_shape = ModuleShape::Dot;
                self.style.finder_accent_enabled = true;
                self.style.finder_color = Color32::from_rgb(23, 38, 53);
                self.style.transparent_background = true;
            }
            StylePreset::Mono => {
                self.style.dark_color = Color32::from_rgb(23, 23, 23);
                self.style.gradient_color = Color32::from_rgb(23, 23, 23);
                self.style.light_color = Color32::from_rgb(255, 255, 255);
                self.style.gradient_mode = GradientMode::Solid;
                self.style.module_shape = ModuleShape::Square;
                self.style.finder_accent_enabled = false;
                self.style.finder_color = Color32::from_rgb(23, 23, 23);
                self.style.transparent_background = false;
            }
        }

        self.status = Some(StatusMessage::info(format!(
            "`{}` preset'i uygulandi.",
            preset.label()
        )));
    }

    fn push_recent_export(&mut self, item: String) {
        self.recent_exports.insert(0, item);
        self.recent_exports.truncate(6);
    }

    fn show_header(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.heading(
                RichText::new("QR Studio Pro")
                    .size(30.0)
                    .color(Color32::from_rgb(27, 47, 92)),
            );
            ui.label(
                RichText::new(
                    "Logo, gradient, tanilama ve batch export ile profesyonel QR uretim masasi.",
                )
                .color(Color32::from_rgb(94, 106, 125)),
            );
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for tab in WorkspaceTab::ALL {
                ui.selectable_value(&mut self.workspace, tab, tab.label());
            }
        });
        ui.add_space(4.0);
    }

    fn show_studio_controls(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.label(RichText::new("Icerik tasarlayici").strong());
            self.show_content_form(ui);
        });

        ui.add_space(10.0);
        ui.group(|ui| {
            ui.label(RichText::new("Gorsel motor").strong());
            self.show_style_controls(ui);
        });

        ui.add_space(10.0);
        ui.group(|ui| {
            ui.label(RichText::new("Merkez logo").strong());
            self.show_logo_controls(ui);
        });

        ui.add_space(10.0);
        ui.group(|ui| {
            ui.label(RichText::new("Hazir presetler").strong());
            self.show_style_presets(ui);
        });

        ui.add_space(10.0);
        self.show_status(ui);
    }

    fn show_batch_controls(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.label(RichText::new("Batch Lab").strong());
            ui.label(
                RichText::new(
                    "Her satira bir QR koy. `isim|icerik` veya sadece `icerik` formatini kullan.",
                )
                .color(Color32::from_rgb(94, 106, 125)),
            );
            ui.horizontal_wrapped(|ui| {
                if ui.button("Ornek doldur").clicked() {
                    self.batch_input = content::sample_batch_input().to_owned();
                    self.batch_selected = 0;
                    self.status = Some(StatusMessage::info(
                        "Batch alani ornek icerikle dolduruldu.",
                    ));
                }
                if ui.button("Dosyadan yukle").clicked() {
                    self.import_batch_file();
                }
                if ui.button("Temizle").clicked() {
                    self.batch_input.clear();
                    self.batch_selected = 0;
                }
            });
            ui.add(
                egui::TextEdit::multiline(&mut self.batch_input)
                    .desired_rows(14)
                    .hint_text("kampanya-1|https://example.com"),
            );

            match self.parsed_batch_entries() {
                Ok(entries) => {
                    ui.label(
                        RichText::new(format!("Hazir kayit: {}", entries.len()))
                            .color(Color32::from_rgb(35, 110, 72)),
                    );
                }
                Err(err) => {
                    ui.colored_label(Color32::from_rgb(165, 74, 52), err);
                }
            }

            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                for format in BatchFormat::ALL {
                    ui.selectable_value(&mut self.batch_format, format, format.label());
                }
            });

            if ui.button("Batch olarak disa aktar").clicked() {
                self.export_batch();
            }
        });

        ui.add_space(10.0);
        ui.group(|ui| {
            ui.label(RichText::new("Ayni stil ile uret").strong());
            self.show_style_controls(ui);
        });

        ui.add_space(10.0);
        ui.group(|ui| {
            ui.label(RichText::new("Merkez logo").strong());
            self.show_logo_controls(ui);
        });

        ui.add_space(10.0);
        ui.group(|ui| {
            ui.label(RichText::new("Hazir presetler").strong());
            self.show_style_presets(ui);
        });

        ui.add_space(10.0);
        self.show_status(ui);
    }

    fn show_content_form(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for kind in ContentKind::ALL {
                ui.selectable_value(&mut self.content_kind, kind, kind.label());
            }
        });
        ui.add_space(10.0);

        match self.content_kind {
            ContentKind::Text => {
                ui.label("Metin");
                ui.add(
                    egui::TextEdit::multiline(&mut self.fields.text)
                        .desired_rows(6)
                        .hint_text("Kisa ya da uzun metin gir"),
                );
            }
            ContentKind::Url => {
                ui.label("Adres");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.url).hint_text("https://ornek.com"),
                );
            }
            ContentKind::Email => {
                ui.label("Alici");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.email_to)
                        .hint_text("ornek@alanadi.com"),
                );
                ui.label("Konu");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.email_subject)
                        .hint_text("Toplanti notlari"),
                );
                ui.label("Mesaj");
                ui.add(
                    egui::TextEdit::multiline(&mut self.fields.email_body)
                        .desired_rows(4)
                        .hint_text("Alici acinca hazir gelecek mesaj"),
                );
            }
            ContentKind::Phone => {
                ui.label("Telefon numarasi");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.phone)
                        .hint_text("+90 5xx xxx xx xx"),
                );
            }
            ContentKind::Sms => {
                ui.label("SMS numarasi");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.sms_number)
                        .hint_text("+90 5xx xxx xx xx"),
                );
                ui.label("Hazir mesaj");
                ui.add(
                    egui::TextEdit::multiline(&mut self.fields.sms_message)
                        .desired_rows(4)
                        .hint_text("Tarayan kisinin mesaj kutusuna dusecek metin"),
                );
            }
            ContentKind::Wifi => {
                ui.label("Ag adi (SSID)");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.wifi_ssid).hint_text("Ofis-WiFi"),
                );
                ui.label("Guvenlik");
                egui::ComboBox::from_id_salt("wifi-security")
                    .selected_text(self.fields.wifi_security.label())
                    .show_ui(ui, |ui| {
                        for option in WifiSecurity::ALL {
                            ui.selectable_value(
                                &mut self.fields.wifi_security,
                                option,
                                option.label(),
                            );
                        }
                    });
                ui.label("Parola");
                ui.add_enabled(
                    self.fields.wifi_security != WifiSecurity::Open,
                    egui::TextEdit::singleline(&mut self.fields.wifi_password)
                        .password(true)
                        .hint_text("Sifre"),
                );
                ui.checkbox(&mut self.fields.wifi_hidden, "Gizli ag");
            }
            ContentKind::VCard => {
                ui.label("Ad");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.vcard_first_name)
                        .hint_text("Serdar"),
                );
                ui.label("Soyad");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.vcard_last_name)
                        .hint_text("Yilmaz"),
                );
                ui.label("Sirket");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.vcard_company)
                        .hint_text("QR Studio Labs"),
                );
                ui.label("Unvan");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.vcard_title).hint_text("Kurucu"),
                );
                ui.label("Mobil");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.vcard_mobile)
                        .hint_text("+90 555 100 20 30"),
                );
                ui.label("E-posta");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.vcard_email)
                        .hint_text("serdar@example.com"),
                );
                ui.label("Web sitesi");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.vcard_website)
                        .hint_text("https://example.com"),
                );
                ui.label("Adres");
                ui.add(
                    egui::TextEdit::multiline(&mut self.fields.vcard_address)
                        .desired_rows(3)
                        .hint_text("Istanbul, Turkiye"),
                );
            }
            ContentKind::Geo => {
                ui.label("Enlem");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.geo_latitude)
                        .hint_text("41.015137"),
                );
                ui.label("Boylam");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.geo_longitude)
                        .hint_text("28.979530"),
                );
                ui.label("Etiket");
                ui.add(egui::TextEdit::singleline(&mut self.fields.geo_label).hint_text("Galata"));
            }
            ContentKind::WhatsApp => {
                ui.label("Telefon numarasi");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.whatsapp_phone)
                        .hint_text("+90 555 777 88 99"),
                );
                ui.label("Mesaj");
                ui.add(
                    egui::TextEdit::multiline(&mut self.fields.whatsapp_message)
                        .desired_rows(4)
                        .hint_text("Hazir WhatsApp mesaji"),
                );
            }
            ContentKind::Event => {
                ui.label("Etkinlik basligi");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.event_title)
                        .hint_text("Urun lansmani"),
                );
                ui.label("Konum");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.event_location)
                        .hint_text("Maslak, Istanbul"),
                );
                ui.label("Baslangic");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.event_start)
                        .hint_text("2026-05-15 09:30"),
                );
                ui.label("Bitis");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fields.event_end)
                        .hint_text("2026-05-15 11:00"),
                );
                ui.label("Aciklama");
                ui.add(
                    egui::TextEdit::multiline(&mut self.fields.event_description)
                        .desired_rows(4)
                        .hint_text("Etkinlik detaylari"),
                );
                ui.label(
                    RichText::new("Tarih formati: 2026-05-15 09:30 veya 20260515T093000")
                        .color(Color32::from_rgb(94, 106, 125)),
                );
            }
        }
    }

    fn show_style_controls(&mut self, ui: &mut egui::Ui) {
        ui.add(
            egui::Slider::new(&mut self.style.module_size, 6..=48)
                .text("Modul boyutu")
                .suffix(" px"),
        );
        ui.add(
            egui::Slider::new(&mut self.style.quiet_zone, 0..=10)
                .text("Kenar boslugu")
                .suffix(" modul"),
        );

        ui.label("Hata duzeltme");
        egui::ComboBox::from_id_salt("error-correction")
            .selected_text(self.style.correction.label())
            .show_ui(ui, |ui| {
                for level in ErrorCorrection::ALL {
                    ui.selectable_value(&mut self.style.correction, level, level.label());
                }
            });

        ui.label("Modul sekli");
        egui::ComboBox::from_id_salt("module-shape")
            .selected_text(self.style.module_shape.label())
            .show_ui(ui, |ui| {
                for shape in ModuleShape::ALL {
                    ui.selectable_value(&mut self.style.module_shape, shape, shape.label());
                }
            });

        ui.label("Gradient modu");
        egui::ComboBox::from_id_salt("gradient-mode")
            .selected_text(self.style.gradient_mode.label())
            .show_ui(ui, |ui| {
                for mode in GradientMode::ALL {
                    ui.selectable_value(&mut self.style.gradient_mode, mode, mode.label());
                }
            });

        ui.horizontal(|ui| {
            ui.label("Ana renk");
            ui.color_edit_button_srgba(&mut self.style.dark_color);
        });

        if self.style.gradient_mode != GradientMode::Solid {
            ui.horizontal(|ui| {
                ui.label("Ikinci renk");
                ui.color_edit_button_srgba(&mut self.style.gradient_color);
            });
        }

        ui.checkbox(&mut self.style.transparent_background, "Seffaf arka plan");
        ui.horizontal(|ui| {
            ui.label("Zemin");
            ui.add_enabled_ui(!self.style.transparent_background, |ui| {
                ui.color_edit_button_srgba(&mut self.style.light_color);
            });
        });

        ui.checkbox(
            &mut self.style.finder_accent_enabled,
            "Finder alanlarini vurgu rengiyle ciz",
        );
        ui.horizontal(|ui| {
            ui.label("Finder rengi");
            ui.add_enabled_ui(self.style.finder_accent_enabled, |ui| {
                ui.color_edit_button_srgba(&mut self.style.finder_color);
            });
        });

        ui.add_space(6.0);
        if ui.button("Varsayilana don").clicked() {
            self.reset_style();
        }
    }

    fn show_logo_controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("Logo yukle").clicked() {
                self.load_logo();
            }
            if self.logo.is_some() && ui.button("Logoyu kaldir").clicked() {
                self.clear_logo();
            }
        });

        if let Some(logo) = &self.logo {
            let name = logo
                .path
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("logo");
            ui.label(
                RichText::new(format!("{} | {}x{} px", name, logo.width, logo.height))
                    .color(Color32::from_rgb(94, 106, 125)),
            );
            ui.add(
                egui::Slider::new(&mut self.style.logo_scale_percent, 10..=32)
                    .text("Logo alani")
                    .suffix("%"),
            );
            ui.add(
                egui::Slider::new(&mut self.style.logo_padding, 0..=4)
                    .text("Koruma boslugu")
                    .suffix(" modul"),
            );
            ui.checkbox(
                &mut self.style.logo_background,
                "Logo arkasina koruyucu zemin koy",
            );
        } else {
            ui.label(
                RichText::new("PNG/JPG/WEBP/BMP/ICO logo yukleyebilirsin.")
                    .color(Color32::from_rgb(94, 106, 125)),
            );
        }
    }

    fn show_style_presets(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for preset in StylePreset::ALL {
                if ui.button(preset.label()).clicked() {
                    self.apply_style_preset(preset);
                }
            }
        });
        ui.label(
            RichText::new(
                "Presetler renk, gradient, modul sekli ve finder vurgu stilini birlikte degistirir.",
            )
            .color(Color32::from_rgb(94, 106, 125)),
        );
    }

    fn show_status(&self, ui: &mut egui::Ui) {
        if let Some(status) = &self.status {
            let color = match status.kind {
                StatusKind::Success => Color32::from_rgb(35, 110, 72),
                StatusKind::Error => Color32::from_rgb(150, 42, 42),
                StatusKind::Info => Color32::from_rgb(42, 88, 150),
            };

            ui.colored_label(color, &status.message);
        }
    }

    fn show_right_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.group(|ui| {
            ui.label(RichText::new("Tarama diagnostigi").strong());
            self.show_diagnostics(ui);
        });

        ui.add_space(10.0);
        ui.group(|ui| {
            ui.label(RichText::new("Hizli aksiyonlar").strong());
            self.show_current_actions(ui, ctx);
        });

        ui.add_space(10.0);
        ui.group(|ui| {
            ui.label(RichText::new("Son ciktilar").strong());
            self.show_recent_exports(ui);
        });
    }

    fn show_diagnostics(&self, ui: &mut egui::Ui) {
        if let Some(report) = &self.diagnostics {
            ui.colored_label(
                score_color(report.scan_score),
                format!(
                    "Tarama skoru: {} / 100 ({})",
                    report.scan_score,
                    score_label(report.scan_score)
                ),
            );
            ui.add_space(6.0);
            egui::Grid::new("diagnostics-grid")
                .num_columns(2)
                .spacing(egui::vec2(12.0, 6.0))
                .show(ui, |ui| {
                    ui.label("QR versiyonu");
                    ui.label(report.version.to_string());
                    ui.end_row();

                    ui.label("Matris");
                    ui.label(format!("{} x {}", report.matrix_width, report.matrix_width));
                    ui.end_row();

                    ui.label("Toplam modul");
                    ui.label(report.total_modules.to_string());
                    ui.end_row();

                    ui.label("Cikti boyutu");
                    ui.label(format!("{} px", report.output_pixels));
                    ui.end_row();

                    ui.label("Veri boyutu");
                    ui.label(format!("{} bayt", report.content_bytes));
                    ui.end_row();

                    ui.label("Kontrast");
                    ui.label(format!("{:.2}:1", report.contrast_ratio));
                    ui.end_row();

                    ui.label("Guvenli logo");
                    ui.label(format!("%{}", report.recommended_logo_percent));
                    ui.end_row();
                });

            ui.add_space(8.0);
            if report.warnings.is_empty() {
                ui.colored_label(
                    Color32::from_rgb(35, 110, 72),
                    "Bu kombinasyon tarama acisindan guclu gorunuyor.",
                );
            } else {
                for warning in &report.warnings {
                    ui.label(format!("* {warning}"));
                }
            }
        } else if let Some(err) = &self.preview_error {
            ui.colored_label(Color32::from_rgb(165, 74, 52), err);
        } else {
            ui.label("Diagnostik bilgileri burada gorunecek.");
        }
    }

    fn show_current_actions(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let payload = self.current_preview_payload();

        if let Ok(payload) = payload {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Veriyi kopyala").clicked() {
                    ctx.copy_text(payload.clone());
                    self.status = Some(StatusMessage::info("Kodlanacak veri panoya kopyalandi."));
                }
                if ui.button("PNG kaydet").clicked() {
                    self.save_current_png();
                }
                if ui.button("SVG kaydet").clicked() {
                    self.save_current_svg();
                }
            });
        } else {
            ui.label("Kaydetme aksiyonlari icin gecerli bir icerik gerekli.");
        }
    }

    fn show_recent_exports(&self, ui: &mut egui::Ui) {
        if self.recent_exports.is_empty() {
            ui.label("Henuz cikti alinmadi.");
        } else {
            for item in &self.recent_exports {
                ui.label(format!("* {item}"));
            }
        }
    }

    fn show_preview_card(&self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.set_min_size(egui::vec2(420.0, 420.0));
            ui.vertical_centered(|ui| {
                ui.add_space(18.0);
                if let Some(texture) = &self.texture {
                    let available = ui.available_width().min(ui.available_height());
                    let side = available.clamp(280.0, 560.0);
                    ui.add(egui::Image::new(texture).fit_to_exact_size(egui::vec2(side, side)));
                } else if let Some(err) = &self.preview_error {
                    ui.colored_label(Color32::from_rgb(165, 74, 52), err);
                } else {
                    ui.label("QR onizlemesi burada gorunecek.");
                }
                ui.add_space(18.0);
            });
        });
    }

    fn show_payload_preview(&self, ui: &mut egui::Ui) {
        match self.current_preview_payload() {
            Ok(payload) => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Kodlanacak veri").strong());
                    ui.label(
                        RichText::new(format!("{} karakter", payload.chars().count()))
                            .color(Color32::from_rgb(97, 107, 122)),
                    );
                });
                let mut display = payload;
                ui.add(
                    egui::TextEdit::multiline(&mut display)
                        .desired_rows(6)
                        .interactive(false),
                );
            }
            Err(err) => {
                ui.colored_label(Color32::from_rgb(165, 74, 52), err);
            }
        }
    }

    fn show_studio_center(&self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(18.0);
            ui.heading(RichText::new("Canli onizleme").color(Color32::from_rgb(27, 47, 92)));
            ui.label(
                RichText::new("Tasarim, logo veya veri degistiginde QR aninda yeniden uretilir.")
                    .color(Color32::from_rgb(94, 106, 125)),
            );
            ui.add_space(16.0);
            self.show_preview_card(ui);
            ui.add_space(16.0);
            ui.group(|ui| {
                self.show_payload_preview(ui);
            });
        });
    }

    fn show_batch_center(&mut self, ui: &mut egui::Ui) {
        let entries = self.parsed_batch_entries().unwrap_or_default();

        ui.columns(2, |columns| {
            columns[0].vertical_centered(|ui| {
                ui.add_space(18.0);
                ui.heading(RichText::new("Secili batch QR").color(Color32::from_rgb(27, 47, 92)));
                ui.label(
                    RichText::new("Liste sagdan secilir; solda ayni stil ve logo ile onizlenir.")
                        .color(Color32::from_rgb(94, 106, 125)),
                );
                ui.add_space(16.0);
                self.show_preview_card(ui);
                ui.add_space(16.0);
                ui.group(|ui| {
                    self.show_payload_preview(ui);
                });
            });

            columns[1].vertical(|ui| {
                ui.add_space(18.0);
                ui.label(RichText::new("Kayit listesi").strong());
                ui.label(
                    RichText::new(format!("Toplam: {}", entries.len()))
                        .color(Color32::from_rgb(94, 106, 125)),
                );
                ui.add_space(8.0);

                egui::ScrollArea::vertical()
                    .max_height(640.0)
                    .show(ui, |ui| {
                        for (index, entry) in entries.iter().enumerate() {
                            let summary = truncate_text(&entry.payload, 58);
                            let selected = self.batch_selected == index;
                            if ui
                                .selectable_label(selected, format!("{} | {}", entry.name, summary))
                                .clicked()
                            {
                                self.batch_selected = index;
                            }
                        }
                    });
            });
        });
    }
}

impl eframe::App for QrStudioApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.sync_batch_selection();
        self.refresh_preview(ctx);

        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            self.show_header(ui);
        });

        egui::SidePanel::left("controls")
            .default_width(430.0)
            .min_width(360.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.workspace {
                    WorkspaceTab::Studio => self.show_studio_controls(ui),
                    WorkspaceTab::Batch => self.show_batch_controls(ui),
                });
            });

        egui::SidePanel::right("details")
            .default_width(310.0)
            .min_width(260.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.show_right_panel(ui, ctx);
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| match self.workspace {
            WorkspaceTab::Studio => self.show_studio_center(ui),
            WorkspaceTab::Batch => self.show_batch_center(ui),
        });
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkspaceTab {
    Studio,
    Batch,
}

impl WorkspaceTab {
    const ALL: [Self; 2] = [Self::Studio, Self::Batch];

    fn label(self) -> &'static str {
        match self {
            Self::Studio => "Studio",
            Self::Batch => "Batch Lab",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BatchFormat {
    Png,
    Svg,
    Both,
}

impl BatchFormat {
    const ALL: [Self; 3] = [Self::Png, Self::Svg, Self::Both];

    fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Svg => "SVG",
            Self::Both => "Her ikisi",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StylePreset {
    Signature,
    Midnight,
    Sunset,
    Glass,
    Mono,
}

impl StylePreset {
    const ALL: [Self; 5] = [
        Self::Signature,
        Self::Midnight,
        Self::Sunset,
        Self::Glass,
        Self::Mono,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Signature => "Signature",
            Self::Midnight => "Midnight",
            Self::Sunset => "Sunset",
            Self::Glass => "Glass",
            Self::Mono => "Mono",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PreviewKey {
    payload: String,
    style: QrStyle,
    logo_revision: u64,
}

#[derive(Debug, Clone)]
struct StatusMessage {
    kind: StatusKind,
    message: String,
}

impl StatusMessage {
    fn success(message: impl Into<String>) -> Self {
        Self {
            kind: StatusKind::Success,
            message: message.into(),
        }
    }

    fn error(message: impl Into<String>) -> Self {
        Self {
            kind: StatusKind::Error,
            message: message.into(),
        }
    }

    fn info(message: impl Into<String>) -> Self {
        Self {
            kind: StatusKind::Info,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum StatusKind {
    Success,
    Error,
    Info,
}

fn truncate_text(value: &str, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        value.to_owned()
    } else {
        let mut shortened = value.chars().take(max_chars).collect::<String>();
        shortened.push_str("...");
        shortened
    }
}

fn score_color(score: u8) -> Color32 {
    match score {
        85..=100 => Color32::from_rgb(35, 110, 72),
        65..=84 => Color32::from_rgb(181, 122, 16),
        _ => Color32::from_rgb(150, 42, 42),
    }
}

fn score_label(score: u8) -> &'static str {
    match score {
        85..=100 => "Guclu",
        65..=84 => "Dikkatli",
        _ => "Riskli",
    }
}

fn apply_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = Color32::from_rgb(247, 241, 232);
    visuals.window_fill = Color32::from_rgb(255, 252, 247);
    visuals.extreme_bg_color = Color32::from_rgb(239, 233, 223);
    visuals.faint_bg_color = Color32::from_rgb(244, 238, 229);
    visuals.widgets.active.bg_fill = Color32::from_rgb(27, 47, 92);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(47, 73, 125);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(232, 226, 214);
    visuals.selection.bg_fill = Color32::from_rgb(27, 47, 92);
    visuals.override_text_color = Some(Color32::from_rgb(38, 43, 57));
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(14.0, 10.0);
    style.spacing.interact_size.y = 32.0;
    ctx.set_style(style);
}
