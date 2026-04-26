use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use eframe::egui::{Color32, ColorImage};
use image::imageops::{self, FilterType};
use image::{ImageFormat, Rgba, RgbaImage};
use qrcode::types::Color;
use qrcode::{EcLevel, QrCode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCorrection {
    Low,
    Medium,
    Quartile,
    High,
}

impl ErrorCorrection {
    pub const ALL: [Self; 4] = [Self::Low, Self::Medium, Self::Quartile, Self::High];

    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "L - Hizli",
            Self::Medium => "M - Dengeli",
            Self::Quartile => "Q - Guclu",
            Self::High => "H - Maksimum",
        }
    }

    fn as_qr_level(self) -> EcLevel {
        match self {
            Self::Low => EcLevel::L,
            Self::Medium => EcLevel::M,
            Self::Quartile => EcLevel::Q,
            Self::High => EcLevel::H,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleShape {
    Square,
    Rounded,
    Dot,
}

impl ModuleShape {
    pub const ALL: [Self; 3] = [Self::Square, Self::Rounded, Self::Dot];

    pub fn label(self) -> &'static str {
        match self {
            Self::Square => "Kare",
            Self::Rounded => "Yuvarlatilmis",
            Self::Dot => "Nokta",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GradientMode {
    Solid,
    Horizontal,
    Vertical,
    Diagonal,
}

impl GradientMode {
    pub const ALL: [Self; 4] = [
        Self::Solid,
        Self::Horizontal,
        Self::Vertical,
        Self::Diagonal,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Solid => "Duz",
            Self::Horizontal => "Yatay",
            Self::Vertical => "Dikey",
            Self::Diagonal => "Capraz",
        }
    }
}

#[derive(Debug, Clone)]
pub struct LoadedLogo {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    pixels: Vec<u8>,
    source_bytes: Vec<u8>,
    mime_type: String,
}

impl LoadedLogo {
    fn from_path(path: &Path) -> Result<Self, String> {
        let source_bytes = fs::read(path).map_err(|err| err.to_string())?;
        let format = image::guess_format(&source_bytes).ok();
        let decoded = image::load_from_memory(&source_bytes).map_err(|err| err.to_string())?;
        let rgba = decoded.to_rgba8();

        Ok(Self {
            path: path.to_path_buf(),
            width: rgba.width(),
            height: rgba.height(),
            pixels: rgba.into_vec(),
            source_bytes,
            mime_type: mime_type_from_format(format).to_owned(),
        })
    }

    fn as_image(&self) -> Result<RgbaImage, String> {
        RgbaImage::from_vec(self.width, self.height, self.pixels.clone())
            .ok_or_else(|| "Logo gorseli okunamadi.".to_owned())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrStyle {
    pub module_size: u32,
    pub quiet_zone: u32,
    pub dark_color: Color32,
    pub gradient_color: Color32,
    pub light_color: Color32,
    pub transparent_background: bool,
    pub correction: ErrorCorrection,
    pub module_shape: ModuleShape,
    pub gradient_mode: GradientMode,
    pub finder_accent_enabled: bool,
    pub finder_color: Color32,
    pub logo_scale_percent: u32,
    pub logo_padding: u32,
    pub logo_background: bool,
}

impl Default for QrStyle {
    fn default() -> Self {
        Self {
            module_size: 16,
            quiet_zone: 4,
            dark_color: Color32::from_rgb(24, 38, 73),
            gradient_color: Color32::from_rgb(44, 104, 184),
            light_color: Color32::from_rgb(252, 248, 241),
            transparent_background: false,
            correction: ErrorCorrection::High,
            module_shape: ModuleShape::Rounded,
            gradient_mode: GradientMode::Solid,
            finder_accent_enabled: true,
            finder_color: Color32::from_rgb(209, 88, 55),
            logo_scale_percent: 18,
            logo_padding: 1,
            logo_background: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct QrDiagnostics {
    pub version: u32,
    pub matrix_width: usize,
    pub total_modules: u32,
    pub output_pixels: u32,
    pub content_bytes: usize,
    pub contrast_ratio: f32,
    pub scan_score: u8,
    pub recommended_logo_percent: u32,
    pub warnings: Vec<String>,
}

pub fn load_logo(path: &Path) -> Result<LoadedLogo, String> {
    LoadedLogo::from_path(path)
}

pub fn build_preview(
    payload: &str,
    style: &QrStyle,
    logo: Option<&LoadedLogo>,
) -> Result<ColorImage, String> {
    let matrix = encode_matrix(payload, style.correction)?;
    let preview_image = render_image(&matrix, style, style.module_size.clamp(8, 14), logo)?;

    Ok(ColorImage::from_rgba_unmultiplied(
        [
            preview_image.width() as usize,
            preview_image.height() as usize,
        ],
        preview_image.as_raw(),
    ))
}

pub fn analyze(
    payload: &str,
    style: &QrStyle,
    logo: Option<&LoadedLogo>,
) -> Result<QrDiagnostics, String> {
    let matrix = encode_matrix(payload, style.correction)?;
    Ok(build_diagnostics(payload, &matrix, style, logo))
}

pub fn save_png(
    payload: &str,
    style: &QrStyle,
    logo: Option<&LoadedLogo>,
    path: &Path,
) -> Result<PathBuf, String> {
    let final_path = ensure_extension(path.to_path_buf(), "png");
    let matrix = encode_matrix(payload, style.correction)?;
    let image = render_image(&matrix, style, style.module_size.max(1), logo)?;

    if let Some(parent) = final_path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }

    image.save(&final_path).map_err(|err| err.to_string())?;
    Ok(final_path)
}

pub fn save_svg(
    payload: &str,
    style: &QrStyle,
    logo: Option<&LoadedLogo>,
    path: &Path,
) -> Result<PathBuf, String> {
    let final_path = ensure_extension(path.to_path_buf(), "svg");
    let matrix = encode_matrix(payload, style.correction)?;
    let svg = render_svg(&matrix, style, logo)?;

    if let Some(parent) = final_path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }

    fs::write(&final_path, svg).map_err(|err| err.to_string())?;
    Ok(final_path)
}

pub fn ensure_extension(mut path: PathBuf, extension: &str) -> PathBuf {
    let has_extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.eq_ignore_ascii_case(extension))
        .unwrap_or(false);

    if !has_extension {
        path.set_extension(extension);
    }

    path
}

fn render_image(
    matrix: &QrMatrix,
    style: &QrStyle,
    module_size: u32,
    logo: Option<&LoadedLogo>,
) -> Result<RgbaImage, String> {
    let total_modules = matrix.width as u32 + style.quiet_zone * 2;
    let side = total_modules * module_size.max(1);
    let mut image = RgbaImage::from_pixel(side, side, Rgba(background_rgba(style)));

    for y in 0..matrix.width {
        for x in 0..matrix.width {
            if !matrix.is_dark(x, y) {
                continue;
            }

            let start_x = (x as u32 + style.quiet_zone) * module_size;
            let start_y = (y as u32 + style.quiet_zone) * module_size;
            let is_finder = is_finder_module(x, y, matrix.width);
            let color = module_rgba(x, y, matrix.width, style, is_finder);
            paint_module(
                &mut image,
                start_x,
                start_y,
                module_size,
                color,
                style.module_shape,
            );
        }
    }

    if let Some(logo) = logo {
        paint_logo(&mut image, style, module_size, logo)?;
    }

    Ok(image)
}

fn render_svg(
    matrix: &QrMatrix,
    style: &QrStyle,
    logo: Option<&LoadedLogo>,
) -> Result<String, String> {
    let module = style.module_size.max(1);
    let quiet = style.quiet_zone as usize;
    let total_modules = matrix.width + quiet * 2;
    let side = total_modules as u32 * module;
    let mut svg = String::with_capacity(matrix.width * matrix.width * 48);

    write!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {side} {side}" width="{side}" height="{side}" shape-rendering="geometricPrecision">"#
    )
    .map_err(|err| err.to_string())?;

    if style.gradient_mode != GradientMode::Solid {
        svg.push_str("<defs>");
        svg.push_str(&svg_gradient_definition(style));
        svg.push_str("</defs>");
    }

    if !style.transparent_background {
        let (fill, opacity) = svg_color_and_opacity(style.light_color);
        write!(
            svg,
            r#"<rect width="{side}" height="{side}" fill="{fill}" fill-opacity="{opacity:.3}"/>"#
        )
        .map_err(|err| err.to_string())?;
    }

    let module_fill = if style.gradient_mode == GradientMode::Solid {
        hex_color(style.dark_color)
    } else {
        "url(#qrGradient)".to_owned()
    };
    let accent_fill = hex_color(style.finder_color);
    let rounded_radius = (module as f32 * 0.28).max(1.0);
    let dot_radius = module as f32 * 0.38;

    for y in 0..matrix.width {
        for x in 0..matrix.width {
            if !matrix.is_dark(x, y) {
                continue;
            }

            let px = (x + quiet) as u32 * module;
            let py = (y + quiet) as u32 * module;
            let is_finder = is_finder_module(x, y, matrix.width);
            let fill = if style.finder_accent_enabled && is_finder {
                &accent_fill
            } else {
                &module_fill
            };

            match style.module_shape {
                ModuleShape::Square => {
                    write!(
                        svg,
                        r#"<rect x="{px}" y="{py}" width="{module}" height="{module}" fill="{fill}"/>"#
                    )
                    .map_err(|err| err.to_string())?;
                }
                ModuleShape::Rounded => {
                    write!(
                        svg,
                        r#"<rect x="{px}" y="{py}" width="{module}" height="{module}" rx="{rounded_radius:.2}" ry="{rounded_radius:.2}" fill="{fill}"/>"#
                    )
                    .map_err(|err| err.to_string())?;
                }
                ModuleShape::Dot => {
                    let cx = px as f32 + module as f32 / 2.0;
                    let cy = py as f32 + module as f32 / 2.0;
                    write!(
                        svg,
                        r#"<circle cx="{cx:.2}" cy="{cy:.2}" r="{dot_radius:.2}" fill="{fill}"/>"#
                    )
                    .map_err(|err| err.to_string())?;
                }
            }
        }
    }

    if let Some(logo) = logo {
        if let Some(layout) = compute_logo_layout(side, module, style, logo.width, logo.height) {
            if style.logo_background {
                let background = logo_background_color(style);
                let (fill, opacity) = svg_color_and_opacity(background);
                write!(
                    svg,
                    r#"<rect x="{x}" y="{y}" width="{size}" height="{size}" rx="{radius}" ry="{radius}" fill="{fill}" fill-opacity="{opacity:.3}"/>"#,
                    x = layout.box_x,
                    y = layout.box_y,
                    size = layout.box_side,
                    radius = layout.corner_radius
                )
                .map_err(|err| err.to_string())?;
            }

            let encoded_logo = BASE64.encode(&logo.source_bytes);
            write!(
                svg,
                r#"<image x="{x}" y="{y}" width="{w}" height="{h}" preserveAspectRatio="xMidYMid meet" href="data:{mime};base64,{data}"/>"#,
                x = layout.image_x,
                y = layout.image_y,
                w = layout.image_width,
                h = layout.image_height,
                mime = logo.mime_type,
                data = encoded_logo
            )
            .map_err(|err| err.to_string())?;
        }
    }

    svg.push_str("</svg>\n");
    Ok(svg)
}

fn build_diagnostics(
    payload: &str,
    matrix: &QrMatrix,
    style: &QrStyle,
    logo: Option<&LoadedLogo>,
) -> QrDiagnostics {
    let version = ((matrix.width as u32).saturating_sub(17)) / 4;
    let total_modules = matrix.width as u32 + style.quiet_zone * 2;
    let output_pixels = total_modules * style.module_size.max(1);
    let background = if style.transparent_background {
        Color32::WHITE
    } else {
        style.light_color
    };

    let mut contrast_ratio = contrast(style.dark_color, background);
    contrast_ratio = contrast_ratio.min(contrast(style.gradient_color, background));
    if style.finder_accent_enabled {
        contrast_ratio = contrast_ratio.min(contrast(style.finder_color, background));
    }

    let mut score = 100_i32;
    let recommended_logo_percent = recommended_logo_percent(style.correction);
    let mut warnings = Vec::new();

    if style.quiet_zone < 4 {
        score -= ((4 - style.quiet_zone) * 5) as i32;
        warnings.push("Kenar boslugu 4 modulun altinda; bazi tarayicilar zorlanabilir.".to_owned());
    }

    if style.module_size < 8 {
        score -= 8;
        warnings.push(
            "Disa aktarma boyutu kucuk; baski ya da uzak mesafe taramada zorlanabilir.".to_owned(),
        );
    }

    if contrast_ratio < 4.5 {
        score -= if contrast_ratio < 3.0 { 24 } else { 12 };
        warnings.push(
            "Renk kontrasti dusuk; tarama performansi icin koyu-acik farkini artirmayi dusun."
                .to_owned(),
        );
    }

    if style.transparent_background {
        score -= 6;
        warnings.push(
            "Seffaf arka plan secili; QR farkli zeminlerde beklenenden dusuk okunabilir."
                .to_owned(),
        );
    }

    if let Some(_logo) = logo {
        if style.logo_scale_percent > recommended_logo_percent {
            score -= 20;
            warnings.push(format!(
                "Logo alani %{recommended_logo_percent} ustunde; bu hata duzeltme seviyesi icin agresif olabilir."
            ));
        } else if style.correction == ErrorCorrection::Low {
            score -= 12;
            warnings.push(
                "Logo kullanirken dusuk hata duzeltme seviyesi risklidir; H veya Q daha guvenlidir."
                    .to_owned(),
            );
        }
    }

    if payload.as_bytes().len() > 450 || version >= 12 {
        score -= 8;
        warnings.push(
            "Veri yogunlugu yuksek; daha kisa icerik ya da daha buyuk cikti taramayi iyilestirir."
                .to_owned(),
        );
    }

    let scan_score = score.clamp(0, 100) as u8;

    QrDiagnostics {
        version,
        matrix_width: matrix.width,
        total_modules,
        output_pixels,
        content_bytes: payload.as_bytes().len(),
        contrast_ratio,
        scan_score,
        recommended_logo_percent,
        warnings,
    }
}

fn encode_matrix(payload: &str, correction: ErrorCorrection) -> Result<QrMatrix, String> {
    if payload.trim().is_empty() {
        return Err("Lutfen kodlanacak bir icerik gir.".to_owned());
    }

    let code = QrCode::with_error_correction_level(payload.as_bytes(), correction.as_qr_level())
        .map_err(|err| format!("QR olusturulamadi: {err}"))?;

    Ok(QrMatrix {
        width: code.width(),
        colors: code.to_colors(),
    })
}

fn background_rgba(style: &QrStyle) -> [u8; 4] {
    if style.transparent_background {
        [0, 0, 0, 0]
    } else {
        rgba_bytes(style.light_color)
    }
}

fn module_rgba(x: usize, y: usize, width: usize, style: &QrStyle, is_finder: bool) -> [u8; 4] {
    if style.finder_accent_enabled && is_finder {
        return rgba_bytes(style.finder_color);
    }

    if style.gradient_mode == GradientMode::Solid || width <= 1 {
        return rgba_bytes(style.dark_color);
    }

    let max = (width - 1) as f32;
    let factor = match style.gradient_mode {
        GradientMode::Solid => 0.0,
        GradientMode::Horizontal => x as f32 / max,
        GradientMode::Vertical => y as f32 / max,
        GradientMode::Diagonal => (x as f32 + y as f32) / (max * 2.0),
    };

    interpolate_color(style.dark_color, style.gradient_color, factor)
}

fn paint_module(
    image: &mut RgbaImage,
    start_x: u32,
    start_y: u32,
    module_size: u32,
    color: [u8; 4],
    shape: ModuleShape,
) {
    let size = module_size as f32;
    for py in 0..module_size {
        for px in 0..module_size {
            if !shape_contains(shape, px as f32 + 0.5, py as f32 + 0.5, size) {
                continue;
            }

            image.put_pixel(start_x + px, start_y + py, Rgba(color));
        }
    }
}

fn shape_contains(shape: ModuleShape, x: f32, y: f32, size: f32) -> bool {
    match shape {
        ModuleShape::Square => true,
        ModuleShape::Dot => {
            let center = size / 2.0;
            let radius = size * 0.38;
            let dx = x - center;
            let dy = y - center;
            dx * dx + dy * dy <= radius * radius
        }
        ModuleShape::Rounded => {
            let radius = (size * 0.28).max(1.0);
            let inner_min = radius;
            let inner_max = size - radius;

            if (x >= inner_min && x <= inner_max) || (y >= inner_min && y <= inner_max) {
                return true;
            }

            let cx = if x < size / 2.0 {
                radius
            } else {
                size - radius
            };
            let cy = if y < size / 2.0 {
                radius
            } else {
                size - radius
            };
            let dx = x - cx;
            let dy = y - cy;
            dx * dx + dy * dy <= radius * radius
        }
    }
}

fn paint_logo(
    image: &mut RgbaImage,
    style: &QrStyle,
    module_size: u32,
    logo: &LoadedLogo,
) -> Result<(), String> {
    let Some(layout) =
        compute_logo_layout(image.width(), module_size, style, logo.width, logo.height)
    else {
        return Ok(());
    };

    if style.logo_background {
        fill_rounded_rect(
            image,
            layout.box_x,
            layout.box_y,
            layout.box_side,
            layout.box_side,
            layout.corner_radius,
            rgba_bytes(logo_background_color(style)),
        );
    }

    let source = logo.as_image()?;
    let resized = imageops::resize(
        &source,
        layout.image_width.max(1),
        layout.image_height.max(1),
        FilterType::Lanczos3,
    );
    imageops::overlay(
        image,
        &resized,
        layout.image_x as i64,
        layout.image_y as i64,
    );

    Ok(())
}

fn compute_logo_layout(
    canvas_side: u32,
    module_size: u32,
    style: &QrStyle,
    logo_width: u32,
    logo_height: u32,
) -> Option<LogoLayout> {
    if logo_width == 0 || logo_height == 0 || style.logo_scale_percent == 0 {
        return None;
    }

    let min_box = module_size * 6;
    let max_box = canvas_side.saturating_sub(module_size * 4).max(min_box);
    let box_side =
        ((canvas_side as f32) * (style.logo_scale_percent as f32 / 100.0)).round() as u32;
    let box_side = box_side.clamp(min_box.min(max_box), max_box);
    let padding = style.logo_padding * module_size;
    let inner_side = box_side.saturating_sub(padding * 2).max(module_size * 2);

    let aspect = logo_width as f32 / logo_height as f32;
    let (image_width, image_height) = if aspect >= 1.0 {
        let width = inner_side;
        let height = ((inner_side as f32) / aspect).round() as u32;
        (width, height.max(1))
    } else {
        let height = inner_side;
        let width = ((inner_side as f32) * aspect).round() as u32;
        (width.max(1), height)
    };

    let box_x = (canvas_side.saturating_sub(box_side)) / 2;
    let box_y = (canvas_side.saturating_sub(box_side)) / 2;
    let image_x = box_x + (box_side.saturating_sub(image_width)) / 2;
    let image_y = box_y + (box_side.saturating_sub(image_height)) / 2;

    Some(LogoLayout {
        box_x,
        box_y,
        box_side,
        image_x,
        image_y,
        image_width,
        image_height,
        corner_radius: (module_size as f32 * 0.9).round() as u32,
    })
}

fn fill_rounded_rect(
    image: &mut RgbaImage,
    start_x: u32,
    start_y: u32,
    width: u32,
    height: u32,
    radius: u32,
    color: [u8; 4],
) {
    let radius = radius.min(width / 2).min(height / 2) as f32;
    for py in 0..height {
        for px in 0..width {
            let x = px as f32 + 0.5;
            let y = py as f32 + 0.5;
            if rounded_rect_contains(x, y, width as f32, height as f32, radius) {
                image.put_pixel(start_x + px, start_y + py, Rgba(color));
            }
        }
    }
}

fn rounded_rect_contains(x: f32, y: f32, width: f32, height: f32, radius: f32) -> bool {
    if radius <= 0.5 {
        return true;
    }

    if (x >= radius && x <= width - radius) || (y >= radius && y <= height - radius) {
        return true;
    }

    let cx = if x < width / 2.0 {
        radius
    } else {
        width - radius
    };
    let cy = if y < height / 2.0 {
        radius
    } else {
        height - radius
    };
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy <= radius * radius
}

fn is_finder_module(x: usize, y: usize, width: usize) -> bool {
    (x < 7 && y < 7)
        || (x >= width.saturating_sub(7) && y < 7)
        || (x < 7 && y >= width.saturating_sub(7))
}

fn recommended_logo_percent(correction: ErrorCorrection) -> u32 {
    match correction {
        ErrorCorrection::Low => 14,
        ErrorCorrection::Medium => 18,
        ErrorCorrection::Quartile => 22,
        ErrorCorrection::High => 26,
    }
}

fn contrast(a: Color32, b: Color32) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (lighter, darker) = if la >= lb { (la, lb) } else { (lb, la) };
    (lighter + 0.05) / (darker + 0.05)
}

fn relative_luminance(color: Color32) -> f32 {
    fn channel(value: u8) -> f32 {
        let normalized = value as f32 / 255.0;
        if normalized <= 0.03928 {
            normalized / 12.92
        } else {
            ((normalized + 0.055) / 1.055).powf(2.4)
        }
    }

    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}

fn logo_background_color(style: &QrStyle) -> Color32 {
    if style.transparent_background {
        Color32::from_rgba_unmultiplied(255, 255, 255, 245)
    } else {
        Color32::from_rgba_unmultiplied(
            style.light_color.r(),
            style.light_color.g(),
            style.light_color.b(),
            245,
        )
    }
}

fn svg_gradient_definition(style: &QrStyle) -> String {
    let (x2, y2) = match style.gradient_mode {
        GradientMode::Solid => (0, 0),
        GradientMode::Horizontal => (100, 0),
        GradientMode::Vertical => (0, 100),
        GradientMode::Diagonal => (100, 100),
    };

    format!(
        r#"<linearGradient id="qrGradient" x1="0%" y1="0%" x2="{x2}%" y2="{y2}%"><stop offset="0%" stop-color="{start}"/><stop offset="100%" stop-color="{end}"/></linearGradient>"#,
        start = hex_color(style.dark_color),
        end = hex_color(style.gradient_color)
    )
}

fn svg_color_and_opacity(color: Color32) -> (String, f32) {
    (hex_color(color), color.a() as f32 / 255.0)
}

fn rgba_bytes(color: Color32) -> [u8; 4] {
    [color.r(), color.g(), color.b(), color.a()]
}

fn interpolate_color(a: Color32, b: Color32, factor: f32) -> [u8; 4] {
    fn lerp(start: u8, end: u8, factor: f32) -> u8 {
        let factor = factor.clamp(0.0, 1.0);
        (start as f32 + (end as f32 - start as f32) * factor).round() as u8
    }

    [
        lerp(a.r(), b.r(), factor),
        lerp(a.g(), b.g(), factor),
        lerp(a.b(), b.b(), factor),
        lerp(a.a(), b.a(), factor),
    ]
}

fn hex_color(color: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b())
}

fn mime_type_from_format(format: Option<ImageFormat>) -> &'static str {
    match format {
        Some(ImageFormat::Jpeg) => "image/jpeg",
        Some(ImageFormat::Png) => "image/png",
        Some(ImageFormat::WebP) => "image/webp",
        Some(ImageFormat::Bmp) => "image/bmp",
        Some(ImageFormat::Ico) => "image/x-icon",
        _ => "image/png",
    }
}

struct QrMatrix {
    width: usize,
    colors: Vec<Color>,
}

impl QrMatrix {
    fn is_dark(&self, x: usize, y: usize) -> bool {
        let idx = y * self.width + x;
        matches!(self.colors.get(idx), Some(Color::Dark))
    }
}

struct LogoLayout {
    box_x: u32,
    box_y: u32,
    box_side: u32,
    image_x: u32,
    image_y: u32,
    image_width: u32,
    image_height: u32,
    corner_radius: u32,
}
