use std::fmt::Write as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiSecurity {
    Wpa,
    Wep,
    Open,
}

impl WifiSecurity {
    pub const ALL: [Self; 3] = [Self::Wpa, Self::Wep, Self::Open];

    pub fn label(self) -> &'static str {
        match self {
            Self::Wpa => "WPA/WPA2",
            Self::Wep => "WEP",
            Self::Open => "Sifresiz",
        }
    }

    fn qr_token(self) -> &'static str {
        match self {
            Self::Wpa => "WPA",
            Self::Wep => "WEP",
            Self::Open => "nopass",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentKind {
    Text,
    Url,
    Email,
    Phone,
    Sms,
    Wifi,
    VCard,
    Geo,
    WhatsApp,
    Event,
}

impl ContentKind {
    pub const ALL: [Self; 10] = [
        Self::Text,
        Self::Url,
        Self::Email,
        Self::Phone,
        Self::Sms,
        Self::Wifi,
        Self::VCard,
        Self::Geo,
        Self::WhatsApp,
        Self::Event,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "Metin",
            Self::Url => "URL",
            Self::Email => "E-posta",
            Self::Phone => "Telefon",
            Self::Sms => "SMS",
            Self::Wifi => "Wi-Fi",
            Self::VCard => "vCard",
            Self::Geo => "Konum",
            Self::WhatsApp => "WhatsApp",
            Self::Event => "Etkinlik",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ContentFields {
    pub text: String,
    pub url: String,
    pub email_to: String,
    pub email_subject: String,
    pub email_body: String,
    pub phone: String,
    pub sms_number: String,
    pub sms_message: String,
    pub wifi_ssid: String,
    pub wifi_password: String,
    pub wifi_hidden: bool,
    pub wifi_security: WifiSecurity,
    pub vcard_first_name: String,
    pub vcard_last_name: String,
    pub vcard_company: String,
    pub vcard_title: String,
    pub vcard_mobile: String,
    pub vcard_email: String,
    pub vcard_website: String,
    pub vcard_address: String,
    pub geo_latitude: String,
    pub geo_longitude: String,
    pub geo_label: String,
    pub whatsapp_phone: String,
    pub whatsapp_message: String,
    pub event_title: String,
    pub event_location: String,
    pub event_start: String,
    pub event_end: String,
    pub event_description: String,
}

impl Default for ContentFields {
    fn default() -> Self {
        Self {
            text: "Rust ile gelistirilmis QR Studio Pro ornek metni".to_owned(),
            url: "https://example.com/kampanya".to_owned(),
            email_to: "iletisim@example.com".to_owned(),
            email_subject: "Toplanti notlari".to_owned(),
            email_body: "Merhaba,\nQR kodu taradiginda bu taslak mesaj hazir gelir.".to_owned(),
            phone: "+90 555 123 45 67".to_owned(),
            sms_number: "+90 555 765 43 21".to_owned(),
            sms_message: "Merhaba, QR kod uzerinden ulasiyorum.".to_owned(),
            wifi_ssid: "Ofis-WiFi".to_owned(),
            wifi_password: "GizliSifre123".to_owned(),
            wifi_hidden: false,
            wifi_security: WifiSecurity::Wpa,
            vcard_first_name: "Serdar".to_owned(),
            vcard_last_name: "Yilmaz".to_owned(),
            vcard_company: "QR Studio Labs".to_owned(),
            vcard_title: "Kurucu".to_owned(),
            vcard_mobile: "+90 555 100 20 30".to_owned(),
            vcard_email: "serdar@example.com".to_owned(),
            vcard_website: "https://example.com".to_owned(),
            vcard_address: "Istanbul, Turkiye".to_owned(),
            geo_latitude: "41.015137".to_owned(),
            geo_longitude: "28.979530".to_owned(),
            geo_label: "Galata".to_owned(),
            whatsapp_phone: "+90 555 777 88 99".to_owned(),
            whatsapp_message: "Merhaba, QR Studio Pro uzerinden yaziyorum.".to_owned(),
            event_title: "Urun lansmani".to_owned(),
            event_location: "Maslak, Istanbul".to_owned(),
            event_start: "2026-05-15 09:30".to_owned(),
            event_end: "2026-05-15 11:00".to_owned(),
            event_description: "Yeni urun tanitimi ve demo oturumu".to_owned(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct BatchEntry {
    pub name: String,
    pub payload: String,
}

pub fn build_payload(kind: ContentKind, fields: &ContentFields) -> Result<String, String> {
    match kind {
        ContentKind::Text => {
            if fields.text.trim().is_empty() {
                Err("Metin alani bos birakilamaz.".to_owned())
            } else {
                Ok(fields.text.clone())
            }
        }
        ContentKind::Url => {
            if fields.url.trim().is_empty() {
                Err("URL alani bos birakilamaz.".to_owned())
            } else {
                Ok(fields.url.trim().to_owned())
            }
        }
        ContentKind::Email => build_mailto_payload(fields),
        ContentKind::Phone => {
            if fields.phone.trim().is_empty() {
                Err("Telefon numarasi gerekli.".to_owned())
            } else {
                Ok(format!("tel:{}", fields.phone.trim()))
            }
        }
        ContentKind::Sms => {
            if fields.sms_number.trim().is_empty() {
                Err("SMS numarasi gerekli.".to_owned())
            } else {
                Ok(format!(
                    "SMSTO:{}:{}",
                    fields.sms_number.trim(),
                    fields.sms_message.trim()
                ))
            }
        }
        ContentKind::Wifi => build_wifi_payload(fields),
        ContentKind::VCard => build_vcard_payload(fields),
        ContentKind::Geo => build_geo_payload(fields),
        ContentKind::WhatsApp => build_whatsapp_payload(fields),
        ContentKind::Event => build_event_payload(fields),
    }
}

pub fn suggested_file_stem(kind: ContentKind, fields: &ContentFields) -> String {
    let fallback = kind.label().to_lowercase();
    let raw = build_payload(kind, fields).unwrap_or(fallback);
    sanitize_file_stem(&raw)
}

pub fn sanitize_file_stem(value: &str) -> String {
    let mut stem = value
        .chars()
        .filter_map(|ch| match ch {
            ch if ch.is_alphanumeric() => Some(ch.to_ascii_lowercase()),
            ' ' | '-' | '_' => Some('-'),
            _ => None,
        })
        .collect::<String>();

    stem = stem.trim_matches('-').to_owned();
    if stem.is_empty() {
        "qr-kod".to_owned()
    } else if stem.chars().count() > 40 {
        stem.chars().take(40).collect::<String>()
    } else {
        stem
    }
}

pub fn parse_batch_entries(input: &str) -> Result<Vec<BatchEntry>, String> {
    let mut entries = Vec::new();

    for (index, raw_line) in input.lines().enumerate() {
        let line_no = index + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let (name_part, payload_part) = if let Some((name, payload)) = raw_line.split_once('|') {
            (name.trim(), payload.trim())
        } else if let Some((name, payload)) = raw_line.split_once('\t') {
            (name.trim(), payload.trim())
        } else {
            ("", trimmed)
        };

        if payload_part.is_empty() {
            return Err(format!("{line_no}. satirda QR icerigi bos."));
        }

        let generated_name = format!("qr-{:03}", entries.len() + 1);
        let name = if name_part.is_empty() {
            generated_name
        } else {
            let sanitized = sanitize_file_stem(name_part);
            if sanitized.is_empty() {
                format!("qr-{:03}", entries.len() + 1)
            } else {
                sanitized
            }
        };

        entries.push(BatchEntry {
            name,
            payload: payload_part.to_owned(),
        });
    }

    if entries.is_empty() {
        Err("Batch listesi bos. Her satira bir icerik gir.".to_owned())
    } else {
        Ok(entries)
    }
}

pub fn sample_batch_input() -> &'static str {
    "# isim|icerik
kampanya-istanbul|https://example.com/istanbul
kampanya-ankara|https://example.com/ankara
vitrin-poster|Rust ile yapilmis gelismis QR Studio Pro"
}

fn build_mailto_payload(fields: &ContentFields) -> Result<String, String> {
    if fields.email_to.trim().is_empty() {
        return Err("E-posta alicisi gerekli.".to_owned());
    }

    let mut payload = format!("mailto:{}", fields.email_to.trim());
    let mut params = Vec::new();

    if !fields.email_subject.trim().is_empty() {
        params.push(format!(
            "subject={}",
            percent_encode(fields.email_subject.trim())
        ));
    }

    if !fields.email_body.trim().is_empty() {
        params.push(format!("body={}", percent_encode(fields.email_body.trim())));
    }

    if !params.is_empty() {
        payload.push('?');
        payload.push_str(&params.join("&"));
    }

    Ok(payload)
}

fn build_wifi_payload(fields: &ContentFields) -> Result<String, String> {
    if fields.wifi_ssid.trim().is_empty() {
        return Err("Wi-Fi ag adi gerekli.".to_owned());
    }

    if fields.wifi_security != WifiSecurity::Open && fields.wifi_password.trim().is_empty() {
        return Err("Secilen guvenlik tipi icin parola gerekli.".to_owned());
    }

    let mut payload = format!(
        "WIFI:T:{};S:{};",
        fields.wifi_security.qr_token(),
        escape_wifi(fields.wifi_ssid.trim())
    );

    if fields.wifi_security != WifiSecurity::Open {
        payload.push_str(&format!("P:{};", escape_wifi(fields.wifi_password.trim())));
    }

    if fields.wifi_hidden {
        payload.push_str("H:true;");
    }

    payload.push(';');
    Ok(payload)
}

fn build_vcard_payload(fields: &ContentFields) -> Result<String, String> {
    let first_name = fields.vcard_first_name.trim();
    let last_name = fields.vcard_last_name.trim();

    if first_name.is_empty() && last_name.is_empty() {
        return Err("vCard icin en az ad ya da soyad gerekli.".to_owned());
    }

    let full_name = format!("{first_name} {last_name}").trim().to_owned();
    let mut payload = String::from("BEGIN:VCARD\r\nVERSION:3.0\r\n");
    write!(
        payload,
        "N:{};{};;;\r\n",
        escape_vcard(last_name),
        escape_vcard(first_name)
    )
    .map_err(|err| err.to_string())?;
    write!(payload, "FN:{}\r\n", escape_vcard(&full_name)).map_err(|err| err.to_string())?;

    if !fields.vcard_company.trim().is_empty() {
        write!(
            payload,
            "ORG:{}\r\n",
            escape_vcard(fields.vcard_company.trim())
        )
        .map_err(|err| err.to_string())?;
    }
    if !fields.vcard_title.trim().is_empty() {
        write!(
            payload,
            "TITLE:{}\r\n",
            escape_vcard(fields.vcard_title.trim())
        )
        .map_err(|err| err.to_string())?;
    }
    if !fields.vcard_mobile.trim().is_empty() {
        write!(payload, "TEL;TYPE=CELL:{}\r\n", fields.vcard_mobile.trim())
            .map_err(|err| err.to_string())?;
    }
    if !fields.vcard_email.trim().is_empty() {
        write!(payload, "EMAIL:{}\r\n", fields.vcard_email.trim())
            .map_err(|err| err.to_string())?;
    }
    if !fields.vcard_website.trim().is_empty() {
        write!(payload, "URL:{}\r\n", fields.vcard_website.trim())
            .map_err(|err| err.to_string())?;
    }
    if !fields.vcard_address.trim().is_empty() {
        write!(
            payload,
            "ADR:;;{};;;;\r\n",
            escape_vcard(fields.vcard_address.trim())
        )
        .map_err(|err| err.to_string())?;
    }

    payload.push_str("END:VCARD");
    Ok(payload)
}

fn build_geo_payload(fields: &ContentFields) -> Result<String, String> {
    let lat = parse_coordinate(&fields.geo_latitude, "Enlem")?;
    let lng = parse_coordinate(&fields.geo_longitude, "Boylam")?;

    if !(-90.0..=90.0).contains(&lat) {
        return Err("Enlem -90 ile 90 arasinda olmali.".to_owned());
    }
    if !(-180.0..=180.0).contains(&lng) {
        return Err("Boylam -180 ile 180 arasinda olmali.".to_owned());
    }

    if fields.geo_label.trim().is_empty() {
        Ok(format!("geo:{lat},{lng}"))
    } else {
        Ok(format!(
            "geo:{lat},{lng}?q={lat},{lng}({})",
            percent_encode(fields.geo_label.trim())
        ))
    }
}

fn build_whatsapp_payload(fields: &ContentFields) -> Result<String, String> {
    if fields.whatsapp_phone.trim().is_empty() {
        return Err("WhatsApp numarasi gerekli.".to_owned());
    }

    let digits = normalize_phone_digits(fields.whatsapp_phone.trim());
    if digits.is_empty() {
        return Err("WhatsApp numarasi rakam icermeli.".to_owned());
    }

    if fields.whatsapp_message.trim().is_empty() {
        Ok(format!("https://wa.me/{digits}"))
    } else {
        Ok(format!(
            "https://wa.me/{digits}?text={}",
            percent_encode(fields.whatsapp_message.trim())
        ))
    }
}

fn build_event_payload(fields: &ContentFields) -> Result<String, String> {
    if fields.event_title.trim().is_empty() {
        return Err("Etkinlik basligi gerekli.".to_owned());
    }

    let start = normalize_event_datetime(fields.event_start.trim())?;
    let end = if fields.event_end.trim().is_empty() {
        None
    } else {
        Some(normalize_event_datetime(fields.event_end.trim())?)
    };

    let mut payload = String::from(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//QR Studio Pro//TR\r\nBEGIN:VEVENT\r\n",
    );
    write!(
        payload,
        "SUMMARY:{}\r\n",
        escape_ical(fields.event_title.trim())
    )
    .map_err(|err| err.to_string())?;
    write!(payload, "DTSTART:{}\r\n", start).map_err(|err| err.to_string())?;

    if let Some(end) = end {
        write!(payload, "DTEND:{}\r\n", end).map_err(|err| err.to_string())?;
    }
    if !fields.event_location.trim().is_empty() {
        write!(
            payload,
            "LOCATION:{}\r\n",
            escape_ical(fields.event_location.trim())
        )
        .map_err(|err| err.to_string())?;
    }
    if !fields.event_description.trim().is_empty() {
        write!(
            payload,
            "DESCRIPTION:{}\r\n",
            escape_ical(fields.event_description.trim())
        )
        .map_err(|err| err.to_string())?;
    }

    payload.push_str("END:VEVENT\r\nEND:VCALENDAR");
    Ok(payload)
}

fn parse_coordinate(value: &str, label: &str) -> Result<f64, String> {
    value
        .trim()
        .parse::<f64>()
        .map_err(|_| format!("{label} sayisal bir deger olmali."))
}

fn normalize_phone_digits(value: &str) -> String {
    value.chars().filter(|ch| ch.is_ascii_digit()).collect()
}

fn normalize_event_datetime(value: &str) -> Result<String, String> {
    if value.is_empty() {
        return Err("Etkinlik baslangic zamani gerekli.".to_owned());
    }

    let mut compact = value.trim().to_uppercase();
    compact = compact.replace('-', "");
    compact = compact.replace(':', "");
    compact = compact.replace(' ', "T");

    let looks_valid =
        matches!(compact.len(), 8 | 13 | 15 | 16) && compact.chars().nth(8) != Some(':');
    if !looks_valid {
        return Err(
            "Etkinlik tarihi `2026-05-15 09:30` ya da `20260515T093000` formatinda olmali."
                .to_owned(),
        );
    }

    if compact.len() == 13 && compact.chars().nth(8) == Some('T') {
        compact.push_str("00");
    }

    Ok(compact)
}

fn percent_encode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char)
            }
            b' ' => encoded.push_str("%20"),
            _ => {
                encoded.push('%');
                encoded.push_str(&format!("{byte:02X}"));
            }
        }
    }
    encoded
}

fn escape_wifi(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' | ';' | ',' | ':' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            _ => escaped.push(ch),
        }
    }
    escaped
}

fn escape_vcard(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace('\n', "\\n")
}

fn escape_ical(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace('\n', "\\n")
}
