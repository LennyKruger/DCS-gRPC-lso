//! Look of the debrief PNGs, taken from the ESF website's Ouija Board and greenie board: navy page
//! with a faint tactical grid, darker panels with chamfered corners and bracket accents, cyan and
//! mint highlights, Orbitron for labels and grade symbols, Manrope for text, neon glow on the
//! flown traces. Rendering only: nothing here reads or changes a grade.

use std::sync::Once;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use once_cell::sync::Lazy;
use plotters::coord::Shift;
use plotters::prelude::*;
use plotters::style::{FontStyle, IntoFont, RGBColor, TextStyle};
use plotters_bitmap::bitmap_pixel::RGBPixel;

use super::DrawError;
use crate::grading::PassGrade;

pub(super) type Area<'a> = DrawingArea<BitMapBackend<'a, RGBPixel>, Shift>;

// Page and panels (website `.ouija-page`, `.ouija-view`, `.ouija-card`).
pub(super) const PAGE_TOP: RGBColor = RGBColor(6, 19, 31); // 06131F
pub(super) const PAGE_BOTTOM: RGBColor = RGBColor(12, 35, 56); // 0C2338
/// Plot interior. Uniform, so that a ship sprite composited over it never shows its rectangle.
pub(super) const PANEL_BG: RGBColor = RGBColor(5, 16, 27); // 05101B
pub(super) const CARD_BG: RGBColor = RGBColor(16, 52, 77); // 10344D
pub(super) const CYAN: RGBColor = RGBColor(25, 199, 255); // 19C7FF
pub(super) const MINT: RGBColor = RGBColor(126, 249, 216); // 7EF9D8
pub(super) const AMBER: RGBColor = RGBColor(255, 179, 71); // FFB347
pub(super) const TEXT_MAIN: RGBColor = RGBColor(244, 248, 252); // F4F8FC
pub(super) const TEXT_SOFT: RGBColor = RGBColor(191, 203, 213); // BFCBD5
pub(super) const TEXT_MUTED: RGBColor = RGBColor(129, 148, 163); // 8194A3

/// Greenie board tone of a grade (website `--grade-*`), shared by the badge on both PNGs.
pub(super) fn grade_tone(grade: PassGrade) -> RGBColor {
    match grade {
        PassGrade::Perfect => RGBColor(0, 255, 179), // 00FFB3
        PassGrade::Ok => RGBColor(61, 255, 110),     // 3DFF6E
        PassGrade::OkParentheses => RGBColor(255, 232, 58), // FFE83A
        PassGrade::NoGrade => RGBColor(255, 143, 31), // FF8F1F
        PassGrade::Cut => RGBColor(255, 45, 85),     // FF2D55
        PassGrade::Bolter => CYAN,
        PassGrade::WaveoffUnknown
        | PassGrade::Waveoff
        | PassGrade::OwnWaveoff
        | PassGrade::PatternWaveoff => RGBColor(193, 92, 255), // C15CFF
        PassGrade::Incomplete => RGBColor(141, 161, 173), // 8DA1AD
    }
}

/// An embedded typeface. `cap_ratio` is its capital height over the pixel size (ab_glyph scales
/// ascent minus descent to that size), so that text can be placed by the top of its capitals.
#[derive(Clone, Copy)]
pub(super) struct Face {
    family: &'static str,
    cap_ratio: f64,
    /// Index in [`FONTS`].
    font: usize,
}

/// Orbitron Bold. Little beyond ASCII: see [`Face::display_or`].
pub(super) const DISPLAY: Face = Face {
    family: "lso-orbitron-bold",
    cap_ratio: 0.72,
    font: 0,
};
pub(super) const DISPLAY_HEAVY: Face = Face {
    family: "lso-orbitron-black",
    cap_ratio: 0.72,
    font: 1,
};
pub(super) const BODY: Face = Face {
    family: "lso-manrope-medium",
    cap_ratio: 0.527,
    font: 2,
};
pub(super) const BODY_BOLD: Face = Face {
    family: "lso-manrope-bold",
    cap_ratio: 0.527,
    font: 3,
};

impl Face {
    /// A plotters text style, for the axis labels plotters places itself.
    pub(super) fn style(self, size: f64, color: RGBColor) -> TextStyle<'static> {
        let mut style = TextStyle::from((self.family, size).into_font());
        style.color = color.to_backend_color();
        style
    }

    /// Orbitron lacks `·`, `¼`, `±`, arrows and every non-Latin script: free text such as a
    /// pilot name falls back to `fallback`.
    pub(super) fn display_or(self, fallback: Face, text: &str) -> Face {
        if text.is_ascii() {
            self
        } else {
            fallback
        }
    }

    pub(super) fn cap_height(self, size: f64) -> i32 {
        (self.cap_ratio * size).round() as i32
    }
}

const ORBITRON_BOLD: &[u8] = include_bytes!("../../fonts/Orbitron-Bold.ttf");
const ORBITRON_BLACK: &[u8] = include_bytes!("../../fonts/Orbitron-Black.ttf");
const MANROPE_MEDIUM: &[u8] = include_bytes!("../../fonts/Manrope-Medium.ttf");
const MANROPE_BOLD: &[u8] = include_bytes!("../../fonts/Manrope-Bold.ttf");

/// The same files, parsed for [`text`].
static FONTS: Lazy<[FontRef<'static>; 4]> = Lazy::new(|| {
    [ORBITRON_BOLD, ORBITRON_BLACK, MANROPE_MEDIUM, MANROPE_BOLD]
        .map(|bytes| FontRef::try_from_slice(bytes).expect("embedded font parses"))
});

/// Register the embedded fonts with plotters, once per process.
pub(super) fn install_fonts() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        for (name, bytes) in [
            (DISPLAY.family, ORBITRON_BOLD),
            (DISPLAY_HEAVY.family, ORBITRON_BLACK),
            (BODY.family, MANROPE_MEDIUM),
            (BODY_BOLD.family, MANROPE_BOLD),
            // Plotters' own defaults (axis descriptions) ask for "sans-serif".
            ("sans-serif", MANROPE_MEDIUM),
        ] {
            let parsed = plotters::style::register_font(name, FontStyle::Normal, bytes).is_ok();
            assert!(parsed, "embedded font {name} does not parse");
        }
    });
}

/// Lay `content` out from `x` on `baseline`: each glyph's coverage pixels, then the advance.
/// Unlike plotters' own ab_glyph renderer, a glyph keeps its side bearing.
fn layout(
    face: Face,
    size: f64,
    content: &str,
    (x, baseline): (f32, f32),
    mut coverage: impl FnMut(i32, i32, f32),
) -> f32 {
    let font = &FONTS[face.font];
    let scaled = font.as_scaled(PxScale::from(size as f32));
    let mut caret = x;
    let mut previous = None;
    for character in content.chars() {
        let id = scaled.glyph_id(character);
        if let Some(previous) = previous {
            caret += scaled.kern(previous, id);
        }
        let glyph = id.with_scale_and_position(scaled.scale(), ab_glyph::point(caret, baseline));
        if let Some(outline) = font.outline_glyph(glyph) {
            let bounds = outline.px_bounds();
            outline.draw(|gx, gy, value| {
                coverage(
                    bounds.min.x as i32 + gx as i32,
                    bounds.min.y as i32 + gy as i32,
                    value,
                )
            });
        }
        caret += scaled.h_advance(id);
        previous = Some(id);
    }
    caret - x
}

/// Draw `content` with its capitals starting at `cap_top`; returns its width in pixels.
pub(super) fn text(
    area: &Area,
    face: Face,
    size: f64,
    color: RGBColor,
    content: &str,
    (x, cap_top): (i32, i32),
) -> Result<i32, DrawError> {
    let baseline = cap_top as f32 + (face.cap_ratio * size) as f32;
    let mut pixels = Vec::new();
    let width = layout(
        face,
        size,
        content,
        (x as f32, baseline),
        |px, py, value| {
            if value > 0.0 {
                pixels.push((px, py, value.min(1.0)));
            }
        },
    );
    for (px, py, value) in pixels {
        area.draw_pixel((px, py), &color.mix(f64::from(value)))?;
    }
    Ok(width.round() as i32)
}

/// Same as [`text`], ending at `right`.
pub(super) fn text_right(
    area: &Area,
    face: Face,
    size: f64,
    color: RGBColor,
    content: &str,
    (right, cap_top): (i32, i32),
) -> Result<i32, DrawError> {
    let width = text_width(face, size, content);
    text(area, face, size, color, content, (right - width, cap_top))
}

pub(super) fn text_width(face: Face, size: f64, content: &str) -> i32 {
    layout(face, size, content, (0.0, 0.0), |_, _, _| {}).round() as i32
}

/// Largest size, at most `size`, at which every line is at most `max_width` pixels wide: one size
/// for all of them, so that a block of lines keeps the same letters.
pub(super) fn fitting_size(face: Face, size: f64, lines: &[String], max_width: i32) -> f64 {
    const STEP: f64 = 0.5;
    const SMALLEST: f64 = 12.0;
    let mut fitting = size;
    while fitting > SMALLEST
        && lines
            .iter()
            .any(|line| text_width(face, fitting, line) > max_width)
    {
        fitting -= STEP;
    }
    fitting
}

/// Letter-spaced capitals, the website's small Orbitron labels (`letter-spacing`).
pub(super) fn label(
    area: &Area,
    content: &str,
    size: f64,
    color: RGBColor,
    (x, cap_top): (i32, i32),
) -> Result<i32, DrawError> {
    let face = DISPLAY.display_or(BODY_BOLD, content);
    let tracking = (size * 0.22).round() as i32;
    let mut cursor = x;
    let mut buffer = [0u8; 4];
    for character in content.chars() {
        let glyph = character.encode_utf8(&mut buffer);
        cursor += text(area, face, size, color, glyph, (cursor, cap_top))? + tracking;
    }
    Ok(cursor - x - tracking)
}

/// A chamfered panel, top-right and bottom-left corners cut as the website's `clip-path`, with a
/// faint outline, bright chamfer edges and bracket marks on the two square corners.
pub(super) fn frame(
    area: &Area,
    (x0, y0): (i32, i32),
    (x1, y1): (i32, i32),
    fill: Option<RGBColor>,
    accent: RGBColor,
    chamfer: i32,
) -> Result<(), DrawError> {
    let outline = vec![
        (x0, y0),
        (x1 - chamfer, y0),
        (x1, y0 + chamfer),
        (x1, y1),
        (x0 + chamfer, y1),
        (x0, y1 - chamfer),
    ];
    if let Some(fill) = fill {
        area.draw(&Polygon::new(outline.clone(), fill.filled()))?;
    }
    let mut closed = outline.clone();
    closed.push(outline[0]);
    area.draw(&PathElement::new(closed, accent.mix(0.30)))?;

    let bright = accent.stroke_width(2);
    let bracket = 18.min((x1 - x0) / 4).min((y1 - y0) / 4);
    for path in [
        vec![(x1 - chamfer, y0), (x1, y0 + chamfer)],
        vec![(x0 + chamfer, y1), (x0, y1 - chamfer)],
        vec![(x0, y0 + bracket), (x0, y0), (x0 + bracket, y0)],
        vec![(x1 - bracket, y1), (x1, y1), (x1, y1 - bracket)],
    ] {
        area.draw(&PathElement::new(path, bright))?;
    }
    Ok(())
}

/// A small outlined chip (website `.ouija-tag`), `height` pixels tall; returns its width.
pub(super) fn tag(
    area: &Area,
    face: Face,
    size: f64,
    tone: RGBColor,
    content: &str,
    (x, y): (i32, i32),
    height: i32,
) -> Result<i32, DrawError> {
    let padding = 10;
    let width = text_width(face, size, content) + 2 * padding;
    area.draw(&Rectangle::new(
        [(x, y), (x + width, y + height)],
        tone.mix(0.10).filled(),
    ))?;
    area.draw(&Rectangle::new(
        [(x, y), (x + width, y + height)],
        tone.mix(0.50),
    ))?;
    let cap_top = y + (height - face.cap_height(size)) / 2;
    text(area, face, size, tone, content, (x + padding, cap_top))?;
    Ok(width)
}

/// Paint the page straight into an RGB buffer: the website's 145° navy gradient, a cyan bloom in
/// the top right corner and a faint 32 px tactical grid.
pub(super) fn paint_page(buffer: &mut [u8], (width, height): (u32, u32)) {
    const GRID_PX: u32 = 32;
    let (w, h) = (f64::from(width), f64::from(height));
    // CSS angles start upwards and turn clockwise; screen y points down.
    let angle = 145f64.to_radians();
    let (dx, dy) = (angle.sin(), -angle.cos());
    let length = (w * dx.abs() + h * dy.abs()).max(1.0);
    let bloom_radius = w * 0.75;
    for y in 0..height {
        for x in 0..width {
            let (px, py) = (f64::from(x), f64::from(y));
            let t = (((px - w / 2.0) * dx + (py - h / 2.0) * dy) / length + 0.5).clamp(0.0, 1.0);
            let mut rgb = mix(PAGE_TOP, PAGE_BOTTOM, t);
            let reach = 1.0 - ((px - w * 0.9).hypot(py) / bloom_radius).min(1.0);
            rgb = mix(rgb, CYAN, 0.10 * reach * reach);
            if x % GRID_PX == 0 || y % GRID_PX == 0 {
                rgb = mix(rgb, CYAN, 0.05);
            }
            let index = ((y * width + x) * 3) as usize;
            buffer[index..index + 3].copy_from_slice(&[rgb.0, rgb.1, rgb.2]);
        }
    }
}

pub(super) fn mix(from: RGBColor, to: RGBColor, t: f64) -> RGBColor {
    let channel = |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * t).round() as u8;
    RGBColor(
        channel(from.0, to.0),
        channel(from.1, to.1),
        channel(from.2, to.2),
    )
}

/// Move a sprite's baked-in background colour `from` to `to`, keeping its anti-aliased edges: a
/// pixel is shifted in proportion to how close it is to `from`.
pub(super) fn rebase_background(image: &mut image::RgbImage, from: RGBColor, to: RGBColor) {
    const REACH: f64 = 40.0;
    for pixel in image.pixels_mut() {
        let distance = f64::from(pixel[0].abs_diff(from.0))
            + f64::from(pixel[1].abs_diff(from.1))
            + f64::from(pixel[2].abs_diff(from.2));
        let weight = (1.0 - distance / REACH).max(0.0);
        if weight > 0.0 {
            for (channel, (old, new)) in
                pixel
                    .0
                    .iter_mut()
                    .zip([(from.0, to.0), (from.1, to.1), (from.2, to.2)])
            {
                let shifted = f64::from(*channel) + (f64::from(new) - f64::from(old)) * weight;
                *channel = shifted.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// Neon glow: blur `glow` (the traces drawn wide on black) and add it onto `base`.
pub(super) fn add_glow(base: &mut [u8], glow: &mut [u8], (width, height): (u32, u32), gain: f64) {
    const RADIUS: usize = 5;
    let (w, h) = (width as usize, height as usize);
    // Three box blurs approach a gaussian.
    for _ in 0..3 {
        blur_lines(glow, h, w, |row, i| (row * w + i) * 3, RADIUS);
        blur_lines(glow, w, h, |column, i| (i * w + column) * 3, RADIUS);
    }
    for (pixel, light) in base.iter_mut().zip(glow.iter()) {
        *pixel = (f64::from(*pixel) + f64::from(*light) * gain).min(255.0) as u8;
    }
}

fn blur_lines(
    buffer: &mut [u8],
    lines: usize,
    length: usize,
    at: impl Fn(usize, usize) -> usize,
    radius: usize,
) {
    let window = (2 * radius + 1) as u32;
    let mut prefix = vec![[0u32; 3]; length + 1];
    for line in 0..lines {
        for i in 0..length {
            let index = at(line, i);
            for channel in 0..3 {
                prefix[i + 1][channel] = prefix[i][channel] + u32::from(buffer[index + channel]);
            }
        }
        for i in 0..length {
            let (low, high) = (i.saturating_sub(radius), (i + radius + 1).min(length));
            let index = at(line, i);
            for channel in 0..3 {
                buffer[index + channel] =
                    ((prefix[high][channel] - prefix[low][channel]) / window) as u8;
            }
        }
    }
}

/// Save an RGB buffer as PNG.
pub(super) fn save_png(
    path: &std::path::Path,
    buffer: &[u8],
    (width, height): (u32, u32),
) -> Result<(), DrawError> {
    image::save_buffer_with_format(
        path,
        buffer,
        width,
        height,
        image::ColorType::Rgb8,
        image::ImageFormat::Png,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_of_lines_shrinks_until_its_longest_line_fits() {
        let short = "Cross: not identified".to_string();
        // The longest touchdown line, cut at the image edge in the capture of 28 December 2026.
        let long = "Touchdown: sink 1.6 m/s, drift 0.0 m/s forward and 0.0 m/s starboard, nose \
                    +0\u{00B0} from the ship's heading; read on the deck, no DCS touchdown event"
            .to_string();
        assert_eq!(
            fitting_size(BODY, 21.0, std::slice::from_ref(&short), 968),
            21.0
        );
        assert!(text_width(BODY, 21.0, &long) > 968);
        let size = fitting_size(BODY, 21.0, &[short, long.clone()], 968);
        assert!((15.0..21.0).contains(&size), "{size}");
        assert!(text_width(BODY, size, &long) <= 968);
    }
}
