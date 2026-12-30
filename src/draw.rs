use std::ops::{Neg, Range};
use std::path::PathBuf;

use image::imageops::FilterType;
use image::ImageFormat;
use plotters::coord::combinators::WithKeyPoints;
use plotters::coord::ranged1d::ValueFormatter;
use plotters::coord::types::RangedCoordf64;
use plotters::coord::Shift;
use plotters::prelude::*;
use plotters::style::{Color, RGBColor, TextStyle};
use plotters_bitmap::bitmap_pixel::RGBPixel;
use plotters_bitmap::BitMapBackend;

use crate::data::{AirplaneInfo, Aoa, CarrierRecovery};
use crate::track::{Datum, GateDatum, GateQuality, GateStatus, PatternDatum, TrackResult};
use crate::utils::{ft_to_nm, m_to_ft, m_to_nm, nm_to_ft, nm_to_m};

mod theme;

use theme::{Area, CYAN, MINT, PANEL_BG, TEXT_MAIN, TEXT_MUTED, TEXT_SOFT};

/// `carrier-side.png` and `carrier-top.png` carry the former chart grey as an opaque background;
/// it is moved to `PANEL_BG` when they are drawn.
const LEGACY_SPRITE_BG: RGBColor = RGBColor(31, 41, 55); // 1F2937

const THEME_GUIDE_RED: RGBColor = RGBColor(255, 45, 85); // FF2D55
const THEME_GUIDE_YELLOW: RGBColor = RGBColor(255, 232, 58); // FFE83A
const THEME_GUIDE_GREEN: RGBColor = RGBColor(61, 255, 110); // 3DFF6E
/// Centreline and innermost guides.
const THEME_GUIDE_AXIS: RGBColor = CYAN;

const THEME_AOA_FAST: RGBColor = RGBColor(255, 77, 77); // FF4D4D
const THEME_AOA_SLIGHTLY_FAST: RGBColor = RGBColor(255, 159, 67); // FF9F43
const THEME_AOA_ON_SPEED: RGBColor = RGBColor(255, 232, 58); // FFE83A
const THEME_AOA_SLIGHTLY_SLOW: RGBColor = RGBColor(180, 240, 60); // B4F03C
const THEME_AOA_SLOW: RGBColor = RGBColor(61, 255, 110); // 3DFF6E
/// Neutral grey for a datum whose AoA is unknown (`NaN`: zero velocity, or no wind reference
/// and no usable geometry). It must never borrow a real band's colour.
const THEME_AOA_UNKNOWN: RGBColor = RGBColor(141, 161, 173); // 8DA1AD

/// The AoA legend printed under both PNGs.
const AOA_LEGEND: [(&str, RGBColor); 6] = [
    ("Fast", THEME_AOA_FAST),
    ("Slightly fast", THEME_AOA_SLIGHTLY_FAST),
    ("On speed", THEME_AOA_ON_SPEED),
    ("Slightly slow", THEME_AOA_SLIGHTLY_SLOW),
    ("Slow", THEME_AOA_SLOW),
    ("Unknown", THEME_AOA_UNKNOWN),
];

/// How much of the blurred glow layer is added onto the image. Only the grade symbol glows: a
/// glow on the flown trace made the deviation harder to read.
const GLOW_GAIN: f64 = 1.35;

/// Width of the plots. The ship sprites and the V/STOL calibration are expressed in these pixels.
const WIDTH: u32 = 1000;
/// Padding of the page around the header, the panels and the footer.
const PAGE_PAD: u32 = 24;
const CANVAS_WIDTH: u32 = WIDTH + 2 * PAGE_PAD;
/// Header of the approach PNG: pilot, aircraft, outcome and grade badge, then the three gates.
const HEADER_HEIGHT: u32 = 244;
/// Optional row of notes under the gates (partial trace, V/STOL spot).
const NOTES_HEIGHT: u32 = 42;
/// Reason of the grade, under the notes: a small label, then the wrapped sentence.
const REASON_TEXT_SIZE: f64 = 21.0;
const REASON_LABEL_HEIGHT: u32 = 24;
const REASON_LINE_HEIGHT: u32 = 27;
const REASON_BOTTOM_GAP: u32 = 12;
/// AoA legend under the panels, then the bottom padding.
const FOOTER_HEIGHT: u32 = 58;
const PANEL_CHAMFER: i32 = 14;
const X_LABEL_AREA_SIZE: u32 = 30;
const RANGE_X: Range<f64> = -0.02..0.78;
const FINAL_APPROACH_ALT_RANGE: Range<f64> = 0.0..500.0;
const MIN_FINAL_SPAN_NM: f64 = 0.20;
// Give the Tarawa artwork real room to the left of x=0.  In V1.8 the
// calibrated bitmap anchor sat outside the -0.02 nm native CATOBAR viewport,
// so Plotters clipped the sprite at the left border even though the 7.5 pixel
// reference itself was correct.  CATOBAR keeps RANGE_X unchanged.
const VSTOL_RANGE_X: Range<f64> = -0.16..0.78;
const TOP_RANGE_Y: Range<f64> = -0.15..0.15;
const SIDE_RANGE_Y: Range<f64> = 0.0..350.0;
const VSTOL_SIDE_RANGE_Y: Range<f64> = 0.0..500.0;
// Keep the vertical-profile and lineup plots in independent panels. Overlapping
// them makes unrelated traces appear to join into a false vertical excursion.
const PANEL_GAP: u32 = 16;
const VSTOL_VERTICAL_PLOT_HEIGHT: u32 = 500;
const VSTOL_HORIZONTAL_PLOT_HEIGHT: u32 = 300;

fn chart_layout(is_vstol: bool) -> (u32, u32, u32) {
    if is_vstol {
        let root_height = VSTOL_VERTICAL_PLOT_HEIGHT
            + PANEL_GAP
            + VSTOL_HORIZONTAL_PLOT_HEIGHT
            + X_LABEL_AREA_SIZE;
        (
            root_height,
            VSTOL_VERTICAL_PLOT_HEIGHT,
            VSTOL_VERTICAL_PLOT_HEIGHT + PANEL_GAP,
        )
    } else {
        let side_height = ((ft_to_nm(SIDE_RANGE_Y.end - SIDE_RANGE_Y.start) * 5.0
            / (RANGE_X.end - RANGE_X.start))
            * f64::from(WIDTH))
        .floor() as u32;
        let top_height = (((TOP_RANGE_Y.end - TOP_RANGE_Y.start) / (RANGE_X.end - RANGE_X.start))
            * f64::from(WIDTH))
        .floor() as u32;

        (
            top_height + side_height + PANEL_GAP + X_LABEL_AREA_SIZE,
            side_height,
            side_height + PANEL_GAP,
        )
    }
}

// Tarawa recovery-artwork calibration. The *_REF_PX coordinates come from the
// exact user-supplied full-ship copies carrying the pink spot-7.5 marker.
// Recovery and pattern assets use separate filenames so changing one renderer
// cannot silently change the other.
const TARAWA_TOP_REF_PX: (f64, f64) = (210.5, 38.5);
const TARAWA_SIDE_REF_PX: (f64, f64) = (224.95, 46.55);

// V/STOL-only visual sizes. Both recovery sprites were prepared from 300 px
// long source images so keep a shared on-screen width for the side and top
// panels. This preserves the same longitudinal Tarawa scale across both
// V/STOL recovery views while keeping independent 7.5 anchor offsets.
const TARAWA_RECOVERY_DISPLAY_WIDTH_PX: u32 = 220;
const TARAWA_TOP_DISPLAY_WIDTH_PX: u32 = TARAWA_RECOVERY_DISPLAY_WIDTH_PX;
const TARAWA_SIDE_DISPLAY_WIDTH_PX: u32 = TARAWA_RECOVERY_DISPLAY_WIDTH_PX;

// Top-view visual calibration.  The Tarawa sprite is intentionally kept large
// enough to remain readable.  Therefore the artwork is treated as a schematic
// overlay in Y: the 7.5 pixel stays exactly on x=0, while the port deck edge and
// hover datum are separated using the same proportions as the real geometry.
// On the full top-view PNG, the 7.5 marker is centred at (210.5, 38.5) px and
// the port flight-deck edge at that station is about source y=62.5 px. The
// hover axis is one AV-8B wingspan (9.24 m) farther port.
const TARAWA_TOP_PORT_EDGE_PX_Y: f64 = 62.5;
const AV8B_WINGSPAN_M: f64 = 9.24;

// V/STOL terminal-phase display calibration. The upper panel keeps the long
// approach in real altitude, then remaps only the hover-to-deck phase so the
// user-marked 7.5 deck point sits 50 ft below the 120-ft hover reference.
const VSTOL_TERMINAL_DESCENT_DISPLAY_FT: f64 = 50.0;
const VSTOL_MARKER_RADIUS_PX: i32 = 3;

// V/STOL terminal phases panel, under the two recovery views: one text line per phase, then a top
// view in metres of the ship frame, from the arrival in slow flight to the contact.
const VSTOL_PHASES_TEXT_HEIGHT: u32 = 190;
const VSTOL_PHASES_PLOT_HEIGHT: u32 = 380;
const VSTOL_PHASES_PANEL_HEIGHT: u32 = VSTOL_PHASES_TEXT_HEIGHT + VSTOL_PHASES_PLOT_HEIGHT;
const VSTOL_PHASES_MARGIN_PX: u32 = 16;
const VSTOL_PHASES_Y_LABEL_AREA: u32 = 75;
const VSTOL_PHASES_X_LABEL_AREA: u32 = 55;
const THEME_PHASE_HOVER: RGBColor = RGBColor(125, 139, 255); // 7D8BFF

fn themed_png_from_bytes(bytes: &[u8]) -> Result<image::DynamicImage, DrawError> {
    // The user-provided Tarawa PNGs already contain an alpha channel. Composite
    // that alpha over the panel colour instead of chroma-keying black pixels;
    // this preserves the genuinely dark parts of the hull/deck.
    let img = image::load_from_memory_with_format(bytes, ImageFormat::Png)?.into_rgba8();
    let mut bg = image::RgbaImage::from_pixel(
        img.width(),
        img.height(),
        image::Rgba([PANEL_BG.0, PANEL_BG.1, PANEL_BG.2, 255]),
    );
    image::imageops::overlay(&mut bg, &img, 0, 0);
    Ok(image::DynamicImage::ImageRgba8(bg))
}

/// An opaque sprite whose background is the former chart grey, moved onto `PANEL_BG`.
fn legacy_sprite(bytes: &[u8], size: (u32, u32)) -> Result<image::DynamicImage, DrawError> {
    let mut sprite = image::load_from_memory_with_format(bytes, ImageFormat::Png)?
        .resize_exact(size.0, size.1, FilterType::Nearest)
        .into_rgb8();
    theme::rebase_background(&mut sprite, LEGACY_SPRITE_BG, PANEL_BG);
    Ok(image::DynamicImage::ImageRgb8(sprite))
}

/// Small owned copy helper for rendering-only approach selections.
fn copy_datum(d: &Datum) -> Datum {
    d.clone()
}

/// Select the single continuous final-approach branch used by both plots.
///
/// The endpoint is interpolated exactly at x=0 when the aircraft crosses the
/// touchdown/reference station. Keeping this as one time- and position-continuous
/// run prevents an earlier overhead crossing from being joined to the real final.
fn select_final_approach_datums(track: &TrackResult) -> Vec<Datum> {
    if track.carrier_info.is_vstol() {
        select_vstol_final_datums(&track.datums)
    } else {
        select_catobar_final_datums(&track.datums)
    }
}

/// Preserve the original V/STOL policy: prefer the longest continuous branch
/// that reaches the abeam-7.5 station, with the latest branch winning a span tie.
fn select_vstol_final_datums(datums: &[Datum]) -> Vec<Datum> {
    continuous_final_runs(datums)
        .into_iter()
        .enumerate()
        .filter(|(_, run)| {
            inbound_span_nm(run) >= MIN_FINAL_SPAN_NM
                && run
                    .last()
                    .map(|datum| m_to_nm(datum.x))
                    .unwrap_or(f64::INFINITY)
                    <= 0.01
        })
        .max_by(|(index_a, run_a), (index_b, run_b)| {
            inbound_span_nm(run_a)
                .partial_cmp(&inbound_span_nm(run_b))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| index_a.cmp(index_b))
        })
        .map(|(_, run)| run)
        .unwrap_or_default()
}

/// CATOBAR grading belongs to the terminal recovery, so prefer the latest
/// substantial inbound branch and retain a shorter fallback for early waveoffs.
fn select_catobar_final_datums(datums: &[Datum]) -> Vec<Datum> {
    let mut runs = continuous_final_runs(datums);
    let selected_index = runs
        .iter()
        .rposition(|run| inbound_span_nm(run) >= MIN_FINAL_SPAN_NM)
        .or_else(|| runs.iter().rposition(|run| inbound_span_nm(run) > 0.0));

    selected_index
        .map(|index| runs.remove(index))
        .unwrap_or_default()
}

fn inbound_span_nm(run: &[Datum]) -> f64 {
    run.first()
        .zip(run.last())
        .map(|(first, last)| m_to_nm(first.x - last.x))
        .unwrap_or(0.0)
}

fn continuous_final_runs(datums: &[Datum]) -> Vec<Vec<Datum>> {
    const MAX_DT_S: f64 = 1.0;
    const MAX_STEP_M: f64 = 60.0;
    const MAX_X_BACKTRACK_M: f64 = 20.0;

    let mut runs: Vec<Vec<Datum>> = Vec::new();
    let mut current: Vec<Datum> = Vec::new();

    let finish_run = |current: &mut Vec<Datum>, runs: &mut Vec<Vec<Datum>>| {
        if current.len() >= 2 {
            runs.push(std::mem::take(current));
        } else {
            current.clear();
        }
    };

    for d in datums {
        let x_nm = m_to_nm(d.x);
        let y_nm = m_to_nm(d.y);
        let alt_ft = m_to_ft(d.alt);
        let common_window = x_nm <= RANGE_X.end
            && TOP_RANGE_Y.contains(&y_nm)
            && FINAL_APPROACH_ALT_RANGE.contains(&alt_ft);

        if current.is_empty() {
            // A final branch must start on the approach side of the abeam station.
            if common_window && x_nm >= 0.0 {
                current.push(copy_datum(d));
            }
            continue;
        }

        let prev = current.last().unwrap();
        let dt = d.time - prev.time;
        let dx = d.x - prev.x;
        let dy = d.y - prev.y;
        let step_m = (dx * dx + dy * dy).sqrt();
        let continuous = common_window
            && dt > 0.0
            && dt <= MAX_DT_S
            && step_m <= MAX_STEP_M
            // On final x should decrease. A small increase is tolerated for
            // carrier-position smoothing / DCS sampling jitter.
            && dx <= MAX_X_BACKTRACK_M;

        if !continuous {
            finish_run(&mut current, &mut runs);
            if common_window && x_nm >= 0.0 {
                current.push(copy_datum(d));
            }
            continue;
        }

        // Exact crossing of the reference station. Keep a synthetic sample at
        // x=0 using linear interpolation between the last inbound sample and
        // the first sample at/past the station, then close the final branch.
        if prev.x > 0.0 && d.x <= 0.0 {
            // Copy the previous sample values before mutating `current`.
            let prev_time = prev.time;
            let prev_x = prev.x;
            let prev_y = prev.y;
            let prev_aoa = prev.aoa;
            let prev_alt = prev.alt;
            let denom = prev_x - d.x;
            let t = if denom.abs() > f64::EPSILON {
                (prev_x / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            current.push(Datum {
                time: prev_time + (d.time - prev_time) * t,
                x: 0.0,
                y: prev_y + (d.y - prev_y) * t,
                aoa: prev_aoa + (d.aoa - prev_aoa) * t,
                alt: prev_alt + (d.alt - prev_alt) * t,
                ..copy_datum(prev)
            });
            finish_run(&mut current, &mut runs);
            continue;
        }

        if d.x >= 0.0 {
            current.push(copy_datum(d));
        } else {
            finish_run(&mut current, &mut runs);
        }
    }
    finish_run(&mut current, &mut runs);
    runs
}

/// Post-x=0 V/STOL lateral translation, for the horizontal chart only.
///
/// A good side-step toward the deck should appear as an almost vertical trace
/// close to x=0: lateral position changes while longitudinal station remains
/// nearly constant. Keeping this phase separate avoids reintroducing the old
/// artificial "spike" at the beginning of final while still letting the pilot
/// inspect whether the hover translation was straight and stable.
fn select_vstol_translation_datums(track: &TrackResult, final_run: &[Datum]) -> Vec<Datum> {
    const MAX_DT_S: f64 = 1.0;
    const MAX_STEP_M: f64 = 30.0;
    const MAX_ABS_X_NM: f64 = 0.03;

    let Some(endpoint) = final_run.last() else {
        return Vec::new();
    };

    let mut out = vec![copy_datum(endpoint)];
    let mut prev_time = endpoint.time;
    let mut prev_x = endpoint.x;
    let mut prev_y = endpoint.y;

    for d in track.datums.iter().filter(|d| d.time > endpoint.time) {
        let x_nm = m_to_nm(d.x);
        let y_nm = m_to_nm(d.y);
        let dt = d.time - prev_time;
        let dx = d.x - prev_x;
        let dy = d.y - prev_y;
        let step_m = (dx * dx + dy * dy).sqrt();

        let in_translation_window = x_nm.abs() <= MAX_ABS_X_NM
            && TOP_RANGE_Y.contains(&y_nm)
            && dt > 0.0
            && dt <= MAX_DT_S
            && step_m <= MAX_STEP_M;

        if !in_translation_window {
            // Once the translation has started, any discontinuity / large
            // longitudinal departure ends this display segment.
            if out.len() > 1 {
                break;
            }
            continue;
        }

        out.push(copy_datum(d));
        prev_time = d.time;
        prev_x = d.x;
        prev_y = d.y;
    }

    if out.len() <= 1 {
        return Vec::new();
    }

    // If the track ends with the synthetic DCS land-event datum, use that as
    // the authoritative terminal point even when its timestamp is not strictly
    // greater than the immediately preceding sample (rounding can produce a
    // tiny non-monotonic tail such as 279.87 -> 279.86). Also clamp any
    // overshoot beyond that touchdown x-position so the displayed side-step
    // stays smooth and ends at the true final spot rather than on a jitter
    // excursion a little farther forward.
    if let Some(last_raw) = track.datums.last() {
        let x_nm = m_to_nm(last_raw.x);
        let y_nm = m_to_nm(last_raw.y);
        let close_enough = out
            .last()
            .map(|last| {
                let dx = last_raw.x - last.x;
                let dy = last_raw.y - last.y;
                (dx * dx + dy * dy).sqrt() <= MAX_STEP_M * 2.0
            })
            .unwrap_or(false);

        if last_raw.time >= endpoint.time
            && x_nm.abs() <= MAX_ABS_X_NM
            && TOP_RANGE_Y.contains(&y_nm)
            && close_enough
        {
            for datum in out.iter_mut().skip(1) {
                if datum.x < last_raw.x {
                    datum.x = last_raw.x;
                }
            }
            if let Some(last) = out.last_mut() {
                *last = copy_datum(last_raw);
            }
        }
    }

    out
}

/// Display stretch of the altitude flown after the spot's station, so that a landing ends on the
/// 7.5 marker. Without a touchdown there is no descent to the deck to show: the real altitude.
fn terminal_altitude_scale(
    touched_down: bool,
    start_alt_ft: f64,
    end_alt_ft: f64,
    visual_deck_alt_ft: f64,
) -> f64 {
    let flown_ft = end_alt_ft - start_alt_ft;
    if touched_down && flown_ft.abs() > 1.0e-9 {
        (visual_deck_alt_ft - start_alt_ft) / flown_ft
    } else {
        1.0
    }
}

fn side_range_y(track: &TrackResult) -> Range<f64> {
    if track.carrier_info.is_vstol() {
        VSTOL_SIDE_RANGE_Y
    } else {
        SIDE_RANGE_Y
    }
}

#[tracing::instrument(skip_all)]
pub fn draw_chart(
    out_dir: &std::path::Path,
    filename: &str,
    track: &TrackResult,
    // Expected Marshal case (e.g. "Case III (night)"), shown after the aircraft; `None` when
    // indeterminate or not assessed (ACMI replay).
    recovery_label: Option<&str>,
) -> Result<PathBuf, DrawError> {
    theme::install_fonts();
    let path = out_dir.join(filename).with_extension("png");

    // Both recovery types use independent vertical-profile and lineup panels.
    // Their plot heights retain the original axis aspect ratios.
    let (root_height, side_height, top_start) = chart_layout(track.carrier_info.is_vstol());
    let phases = track
        .vstol_phases
        .as_ref()
        .filter(|_| track.carrier_info.is_vstol());
    let notes = header_notes(track);
    let reason_top = HEADER_HEIGHT + if notes.is_empty() { 0 } else { NOTES_HEIGHT };
    let reason = shown_reason(track).map_or_else(Vec::new, |reason| {
        wrapped_lines(theme::BODY, reason, WIDTH as i32, REASON_TEXT_SIZE)
    });
    let plots_top = reason_top + reason_height(&reason);
    let phases_top = plots_top + root_height + PANEL_GAP;
    let plots_bottom = match phases {
        Some(_) => phases_top + VSTOL_PHASES_PANEL_HEIGHT,
        None => plots_top + root_height,
    };
    let size = (CANVAS_WIDTH, plots_bottom + FOOTER_HEIGHT);

    // The two views, at the same pixels in every pass.
    let layout = (root_height, side_height, top_start);
    let left = PAGE_PAD as i32;
    let right = (PAGE_PAD + WIDTH) as i32 - 1;
    let side_box = (
        (left, plots_top as i32),
        (right, (plots_top + side_height) as i32 - 1),
    );
    let top_box = (
        (left, (plots_top + top_start) as i32),
        (right, (plots_top + root_height) as i32 - 1),
    );

    let mut pixels = vec![0u8; size.0 as usize * size.1 as usize * 3];
    theme::paint_page(&mut pixels, size);
    {
        let root = BitMapBackend::with_buffer(&mut pixels, size).into_drawing_area();
        for (top_left, bottom_right) in [side_box, top_box] {
            theme::frame(
                &root,
                top_left,
                bottom_right,
                Some(PANEL_BG),
                CYAN,
                PANEL_CHAMFER,
            )?;
        }
        draw_header(&root, track, recovery_label, &notes)?;
        draw_reason(&root, &reason, (left, reason_top as i32))?;
        let (side, top) = approach_views(&root, plots_top, layout);
        draw_side_view(track, side)?;
        draw_top_view(track, top)?;
        theme::label(
            &root,
            "GLIDESLOPE",
            12.0,
            CYAN,
            (side_box.0 .0 + 18, side_box.0 .1 + 18),
        )?;
        theme::label(
            &root,
            "LINEUP",
            12.0,
            CYAN,
            (top_box.0 .0 + 18, top_box.0 .1 + 18),
        )?;

        if let Some(phases) = phases {
            let phases_box = (
                (left, phases_top as i32),
                (right, (phases_top + VSTOL_PHASES_PANEL_HEIGHT) as i32 - 1),
            );
            theme::frame(
                &root,
                phases_box.0,
                phases_box.1,
                Some(PANEL_BG),
                CYAN,
                PANEL_CHAMFER,
            )?;
            let panel = root
                .clone()
                .shrink((PAGE_PAD, phases_top), (WIDTH, VSTOL_PHASES_PANEL_HEIGHT));
            draw_vstol_phases(track, phases, panel)?;
        }
        draw_aoa_legend(&root, (left, (plots_bottom + 20) as i32))?;
    }

    let mut glow = vec![0u8; pixels.len()];
    {
        let root = BitMapBackend::with_buffer(&mut glow, size).into_drawing_area();
        draw_grade_symbol(&root, track)?;
    }
    theme::add_glow(&mut pixels, &mut glow, size, GLOW_GAIN);

    theme::save_png(&path, &pixels, size)?;
    Ok(path)
}

/// The side and top views of the approach PNG, `plots_top` pixels down.
fn approach_views<'a>(
    root: &Area<'a>,
    plots_top: u32,
    (root_height, side_height, top_start): (u32, u32, u32),
) -> (Area<'a>, Area<'a>) {
    let plots = root
        .clone()
        .shrink((PAGE_PAD, plots_top), (WIDTH, root_height));
    let (side, _) = plots.split_vertically(side_height);
    let (_, top) = plots.split_vertically(top_start);
    (side, top)
}

/// Where the grade badge of the approach PNG sits.
fn grade_badge_box() -> ((i32, i32), (i32, i32)) {
    let right = (CANVAS_WIDTH - PAGE_PAD) as i32 - 1;
    let top = PAGE_PAD as i32;
    ((right - 250, top), (right, top + 136))
}

fn draw_grade_symbol(root: &Area, track: &TrackResult) -> Result<(), DrawError> {
    let ((x0, y0), _) = grade_badge_box();
    theme::text(
        root,
        theme::DISPLAY_HEAVY,
        60.0,
        theme::grade_tone(track.pass_grade),
        track.pass_grade.label(),
        (x0 + 20, y0 + 46),
    )?;
    Ok(())
}

fn points_text(track: &TrackResult) -> Option<String> {
    track.grade_points.map(|points| format!("{points:.1} PTS"))
}

/// Pilot, aircraft, outcome, grade badge and the three gates.
fn draw_header(
    root: &Area,
    track: &TrackResult,
    recovery_label: Option<&str>,
    notes: &[(String, RGBColor)],
) -> Result<(), DrawError> {
    let vstol = track.carrier_info.is_vstol();
    let left = PAGE_PAD as i32;
    let ((badge_x0, badge_y0), (badge_x1, badge_y1)) = grade_badge_box();

    theme::label(root, "LSO // RECOVERY DEBRIEF", 12.0, MINT, (left, 26))?;
    let pilot_room = badge_x0 - left - 24;
    let pilot_size = fitting_size(theme::BODY_BOLD, &track.pilot_name, pilot_room, 48.0);
    theme::text(
        root,
        theme::BODY_BOLD,
        pilot_size,
        TEXT_MAIN,
        &track.pilot_name,
        (left, 52),
    )?;
    let aircraft = match recovery_label {
        Some(label) => format!("{}  ·  {label}", track.plane_info.name),
        None => track.plane_info.name.to_string(),
    };
    let aircraft_size = fitting_size(theme::BODY, &aircraft, pilot_room, 25.0);
    theme::text(
        root,
        theme::BODY,
        aircraft_size,
        TEXT_SOFT,
        &aircraft,
        (left, 94),
    )?;
    // Same pilot-facing headline as the Discord embed and SQLite log: DCS/LQM wire evidence is
    // shown alone whenever available, never next to a diverging Rust estimate.
    // See Grading::pilot_facing_outcome for the rationale.
    let outcome = track.grading.pilot_facing_outcome(vstol);
    let outcome_size = fitting_size(theme::BODY_BOLD, &outcome, pilot_room - 20, 22.0);
    theme::tag(
        root,
        theme::BODY_BOLD,
        outcome_size,
        MINT,
        &outcome,
        (left, 122),
        34,
    )?;

    // Grade badge (greenie board tone).
    let tone = theme::grade_tone(track.pass_grade);
    theme::frame(
        root,
        (badge_x0, badge_y0),
        (badge_x1, badge_y1),
        Some(theme::mix(PANEL_BG, tone, 0.10)),
        tone,
        16,
    )?;
    theme::label(root, "GRADE", 12.0, tone, (badge_x0 + 20, badge_y0 + 20))?;
    match points_text(track) {
        Some(points) => {
            theme::text_right(
                root,
                theme::DISPLAY,
                17.0,
                TEXT_MAIN,
                &points,
                (badge_x1 - 20, badge_y0 + 20),
            )?;
        }
        None => {
            theme::text_right(
                root,
                theme::DISPLAY,
                15.0,
                TEXT_MUTED,
                "NO PTS",
                (badge_x1 - 20, badge_y0 + 20),
            )?;
        }
    }
    draw_grade_symbol(root, track)?;
    let assessment = if track.telemetry_quality.completeness == crate::track::Completeness::Complete
    {
        None
    } else if track.pass_grade != crate::grading::PassGrade::Incomplete {
        Some("PARTIAL ASSESSMENT")
    } else {
        Some("OUTCOME ONLY")
    };
    if let Some(assessment) = assessment {
        theme::tag(
            root,
            theme::DISPLAY,
            11.0,
            theme::AMBER,
            assessment,
            (badge_x0 + 20, badge_y1 - 34),
            22,
        )?;
    }

    // The three gates, one card each.
    let gates = track.displayed_gates();
    let gates = [
        (
            "3/4 NM",
            gates.at_three_quarter_nm.as_ref(),
            &gates.three_quarter_quality,
        ),
        ("1/2 NM", gates.at_half_nm.as_ref(), &gates.half_quality),
        (
            "1/4 NM",
            gates.at_quarter_nm.as_ref(),
            &gates.quarter_quality,
        ),
    ];
    let gap = 12;
    let card_width = (WIDTH as i32 - 2 * gap) / 3;
    let (card_top, card_height) = (176, 56);
    for (index, (name, gate, quality)) in gates.into_iter().enumerate() {
        let x0 = left + index as i32 * (card_width + gap);
        let x1 = x0 + card_width;
        let (value, tone) = gate_reading(gate, quality, vstol);
        theme::frame(
            root,
            (x0, card_top),
            (x1, card_top + card_height),
            Some(theme::mix(PANEL_BG, theme::CARD_BG, 0.55)),
            tone,
            10,
        )?;
        theme::label(root, name, 11.0, MINT, (x0 + 16, card_top + 13))?;
        let value_size = fitting_size(theme::BODY_BOLD, &value, card_width - 32, 23.0);
        let value_colour = if tone == CYAN { TEXT_MAIN } else { tone };
        theme::text(
            root,
            theme::BODY_BOLD,
            value_size,
            value_colour,
            &value,
            (x0 + 16, card_top + 33),
        )?;
    }

    let mut x = left;
    for (note, tone) in notes {
        x += theme::tag(
            root,
            theme::BODY_BOLD,
            19.0,
            *tone,
            note,
            (x, HEADER_HEIGHT as i32),
            30,
        )? + 10;
    }
    Ok(())
}

/// Extra lines under the gates: a CATOBAR trace in several fragments, the V/STOL spot, a V/STOL
/// approach graded over the stern instead of offset to port.
fn header_notes(track: &TrackResult) -> Vec<(String, RGBColor)> {
    let mut notes = Vec::new();
    if track.carrier_info.is_vstol() {
        if let (Some(spot_grade), Some(distance_m)) = (track.spot_grade, track.spot_distance_m) {
            notes.push((
                format!("Spot 7.5: {}  {:.2}m", spot_grade.label(), distance_m),
                CYAN,
            ));
        }
        if track.graded_over_the_stern() {
            notes.push(("Axis: tramline (over the stern)".to_string(), CYAN));
        }
    } else {
        let fragment_count = select_catobar_display_runs(&track.datums).len();
        if fragment_count > 1 {
            notes.push((
                format!(
                    "TRACE PARTIAL — {} fragments, gaps non raccordés",
                    fragment_count
                ),
                theme::AMBER,
            ));
        }
    }
    notes
}

/// Why the pass got its grade, the sentence of the Discord embed. Nothing when missing evidence
/// replaced the grade by `NC` afterwards: the reason would explain a grade the badge does not show.
fn shown_reason(track: &TrackResult) -> Option<&str> {
    use crate::grading::PassGrade;
    let replaced =
        track.pass_grade == PassGrade::Incomplete && track.approach_grade != PassGrade::Incomplete;
    let reason = track.grade_reason.trim();
    (!replaced && !reason.is_empty()).then_some(reason)
}

fn reason_height(lines: &[String]) -> u32 {
    if lines.is_empty() {
        return 0;
    }
    REASON_LABEL_HEIGHT + REASON_LINE_HEIGHT * lines.len() as u32 + REASON_BOTTOM_GAP
}

fn draw_reason(root: &Area, lines: &[String], (x, top): (i32, i32)) -> Result<(), DrawError> {
    if lines.is_empty() {
        return Ok(());
    }
    theme::label(root, "WHY THIS GRADE", 11.0, MINT, (x, top + 2))?;
    for (index, line) in lines.iter().enumerate() {
        let cap_top = top + REASON_LABEL_HEIGHT as i32 + REASON_LINE_HEIGHT as i32 * index as i32;
        theme::text(
            root,
            theme::BODY,
            REASON_TEXT_SIZE,
            TEXT_MAIN,
            line,
            (x, cap_top),
        )?;
    }
    Ok(())
}

/// `content` cut between words into lines of at most `room` pixels.
fn wrapped_lines(face: theme::Face, content: &str, room: i32, size: f64) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in content.split_whitespace() {
        match lines.last_mut() {
            Some(line) if theme::text_width(face, size, &format!("{line} {word}")) <= room => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

/// The gate reading and its tone: cyan when measured, mint when covered by the continuous
/// trajectory, amber when late, invalid or unavailable.
fn gate_reading(
    gate: Option<&GateDatum>,
    quality: &GateQuality,
    vstol: bool,
) -> (String, RGBColor) {
    let tone = match gate {
        Some(_) => CYAN,
        None if quality.coverage_source == Some("continuous_trajectory_bracket") => MINT,
        None => theme::AMBER,
    };
    (fmt_gate(gate, quality, vstol), tone)
}

/// The largest size up to `size` at which `content` fits in `room` pixels.
fn fitting_size(face: theme::Face, content: &str, room: i32, size: f64) -> f64 {
    let width = theme::text_width(face, size, content);
    if width <= room || width == 0 {
        return size;
    }
    (size * f64::from(room) / f64::from(width))
        .floor()
        .max(12.0)
}

/// "AOA" then one short glowing stroke per band.
fn draw_aoa_legend(root: &Area, (x, cap_top): (i32, i32)) -> Result<(), DrawError> {
    let mut cursor = x + theme::label(root, "AOA", 11.0, TEXT_MUTED, (x, cap_top + 1))? + 22;
    for (name, colour) in AOA_LEGEND {
        let middle = cap_top + 5;
        root.draw(&PathElement::new(
            vec![(cursor, middle), (cursor + 22, middle)],
            colour.mix(0.35).stroke_width(7),
        ))?;
        root.draw(&PathElement::new(
            vec![(cursor, middle), (cursor + 22, middle)],
            colour.stroke_width(3),
        ))?;
        cursor += 30;
        cursor += theme::text(root, theme::BODY, 20.0, TEXT_SOFT, name, (cursor, cap_top))? + 22;
    }
    Ok(())
}

/// Draw AoA-coloured runs: a dark outline, then the coloured line. A run is never joined to the
/// next one.
fn draw_aoa_runs<X, Y>(
    chart: &mut ChartContext<'_, BitMapBackend<'_, RGBPixel>, Cartesian2d<X, Y>>,
    runs: &[Vec<((f64, f64), RGBColor)>],
) -> Result<(), DrawError>
where
    X: Ranged<ValueType = f64>,
    Y: Ranged<ValueType = f64>,
{
    for run in runs {
        // On a colour change the boundary point ends one segment and starts the next.
        let mut segments: Vec<(RGBColor, Vec<(f64, f64)>)> = Vec::new();
        for &(point, colour) in run {
            match segments.last_mut() {
                Some((current, line)) if *current == colour => line.push(point),
                Some((_, line)) => {
                    line.push(point);
                    segments.push((colour, vec![point]));
                }
                None => segments.push((colour, vec![point])),
            }
        }
        chart.draw_series(LineSeries::new(
            run.iter().map(|&(point, _)| point),
            PANEL_BG.stroke_width(6),
        ))?;
        for (colour, line) in segments {
            chart.draw_series(LineSeries::new(line, colour.stroke_width(3)))?;
        }
    }
    Ok(())
}

/// Axis tick labels.
fn axis_text() -> TextStyle<'static> {
    theme::BODY_BOLD.style(19.0, TEXT_MUTED)
}

#[tracing::instrument(skip_all)]
fn draw_top_view(
    track: &TrackResult,
    canvas: DrawingArea<BitMapBackend<'_, RGBPixel>, Shift>,
) -> Result<(), DrawError> {
    let chart_range_x = if track.carrier_info.is_vstol() {
        VSTOL_RANGE_X
    } else {
        RANGE_X
    };
    let mut chart = ChartBuilder::on(&canvas)
        .margin(0u32)
        .x_label_area_size(X_LABEL_AREA_SIZE)
        .y_label_area_size(0u32)
        .build_cartesian_2d(
            CustomRange(
                chart_range_x
                    .clone()
                    .with_key_points(vec![0.25f64, 0.5, 0.75, 1.0]),
            ),
            TOP_RANGE_Y,
        )?;

    chart
        .configure_mesh()
        .disable_mesh()
        .disable_y_axis()
        .axis_style(CYAN.mix(0.35))
        .x_label_style(axis_text())
        .draw()?;

    let mut vstol_visual_ref_y_nm: Option<f64> = None;
    // Zero for the port axis, drawn at y=0. A pass graded over the stern has its guides through
    // the 7.5 marker, and its trace drawn around them.
    let graded_axis_offset_m = track.graded_axis_offset_m();

    if let CarrierRecovery::Vstol {
        landing_point,
        approach_axis_port_m,
        ..
    } = &track.carrier_info.recovery
    {
        // V/STOL keeps the native CATOBAR visual grammar but uses the user-provided
        // Tarawa top-down artwork.  The pink-square reference supplied by the user
        // was used off-line to calibrate the spot-7.5 pixel location; the production
        // image added to /img is the clean version without the marker.
        let _ship_axis_y = m_to_nm(*approach_axis_port_m);

        let (plot_w, plot_h) = chart.plotting_area().dim_in_pixel();
        let x_nm_per_px = (chart_range_x.end - chart_range_x.start) / f64::from(plot_w.max(1));
        let y_nm_per_px = (TOP_RANGE_Y.end - TOP_RANGE_Y.start) / f64::from(plot_h.max(1));

        let img = themed_png_from_bytes(include_bytes!("../img/tarawa-vstol-recovery-top.png"))?;
        let src_w = img.width() as f64;
        let src_h = img.height() as f64;
        let display_w = TARAWA_TOP_DISPLAY_WIDTH_PX;
        let display_h = ((src_h / src_w) * f64::from(display_w)).round() as u32;
        let resized = img.resize_exact(display_w, display_h.max(1), FilterType::CatmullRom);

        // Longitudinal calibration remains exact: the user-marked 7.5 pixel is
        // placed on x=0.  Laterally, keep the readable sprite size and position
        // it so the y=0 convergence point is visibly over the sea, one AV-8B
        // wingspan outside the port deck edge, while remaining perpendicular to
        // the 7.5 station.
        let scale = f64::from(display_h.max(1)) / src_h;
        let ref_x_px = TARAWA_TOP_REF_PX.0 / src_w * f64::from(display_w);
        let ref_y_px = TARAWA_TOP_REF_PX.1 * scale;
        let ref_to_port_edge_px = (TARAWA_TOP_PORT_EDGE_PX_Y - TARAWA_TOP_REF_PX.1) * scale;
        // The V/STOL approach axis is one AV-8B wingspan outside the 18 m
        // port flight-deck edge.  Because the calibrated 7.5 point itself is
        // at landing_point.x = -3.10 m, its actual distance to that edge is
        // 18.0 - 3.10 = 14.90 m.  Derive this from the recovery geometry so
        // the artwork and the scoring reference cannot drift apart.
        let ref_to_port_edge_m = (*approach_axis_port_m - AV8B_WINGSPAN_M + landing_point.x).abs();
        let port_edge_to_hover_px = if ref_to_port_edge_m > 1.0e-9 {
            ref_to_port_edge_px * (AV8B_WINGSPAN_M / ref_to_port_edge_m)
        } else {
            0.0
        };
        let ref_to_hover_px = ref_to_port_edge_px + port_edge_to_hover_px;

        // In chart coordinates y=0 is the hover/parallel-approach axis.  Place
        // the 7.5 point above it by the visual distance calculated above.
        let visual_ref_y = ref_to_hover_px * y_nm_per_px;
        vstol_visual_ref_y_nm = Some(visual_ref_y);
        let anchor_x = -ref_x_px * x_nm_per_px;
        let anchor_y = visual_ref_y + ref_y_px * y_nm_per_px;
        let elem: BitMapElement<_> = ((anchor_x, anchor_y), resized).into();
        chart.draw_series(std::iter::once(elem))?;

        // Explicit ideal axis: y=0 is the AV-8B parallel approach line, the 7.5 marker the
        // tramline one.
        let axis_y = if graded_axis_offset_m == 0.0 {
            0.0
        } else {
            visual_ref_y
        };
        chart.draw_series(LineSeries::new(
            [(0.0, axis_y), (chart_range_x.end, axis_y)],
            THEME_GUIDE_AXIS.mix(0.70),
        ))?;

        // Same converging lineup corridors as the CATOBAR chart, but centred
        // on the parallel AV-8B approach line instead of the angled deck.
        draw_lineup_corridors(&mut chart, chart_range_x.end, axis_y)?;
    } else {
        // carrier top image is 300x300px which corresponds to 115x115m
        let (w, _h) = canvas.dim_in_pixel();
        let a = nm_to_m(RANGE_X.end - RANGE_X.start);
        let m2px = f64::from(w) / a;
        let img_size = ((115.0 * m2px) as u32, (115.0 * m2px) as u32);
        let img_carrier_top = legacy_sprite(include_bytes!("../img/carrier-top.png"), img_size)?;
        let elem: BitMapElement<_> = (
            (-m_to_nm(115.0 * 1.0 / 3.0), m_to_nm(115.0 / 2.0)),
            img_carrier_top,
        )
            .into();
        chart.draw_series(std::iter::once(elem))?;

        // draw centerline
        // Source: A Review and Analysis of Precision Approach and Landing System (PALS) Certifification
        // Procedures, Figure 5
        draw_lineup_corridors(&mut chart, RANGE_X.end, 0.0)?;
    }

    let vstol = track.carrier_info.is_vstol();
    let final_run = select_final_approach_datums(track);
    let track_runs_in_nm: Vec<Vec<Datum>> = if vstol && graded_axis_offset_m != 0.0 {
        // Over the stern the whole trace, landing included, keeps its real distance to the
        // tramline, which ends on the 7.5 marker: no display scale is needed.
        let marker_y = vstol_visual_ref_y_nm.unwrap_or(0.0);
        let translation = select_vstol_translation_datums(track, &final_run);
        vec![final_run
            .iter()
            .chain(translation.iter().skip(1))
            .map(|d| Datum {
                x: m_to_nm(d.x),
                y: marker_y + m_to_nm(d.y - graded_axis_offset_m),
                ..copy_datum(d)
            })
            .collect()]
    } else if vstol {
        let mut combined = final_run
            .iter()
            .map(|d| Datum {
                x: m_to_nm(d.x),
                y: m_to_nm(d.y),
                ..copy_datum(d)
            })
            .collect::<Vec<_>>();

        // Horizontal terminal phase: keep the real side-step shape, but remap
        // only its lateral display scale so the *physical* Tarawa 7.5 axis
        // (approach_axis_port_m from the hover axis) lands exactly on the
        // user-calibrated yellow 7.5 point in the readable top-down sprite.
        // The terminal phase uses a fixed physical-to-visual lateral transform
        // between the hover axis and the calibrated 7.5 marker.
        let translation = select_vstol_translation_datums(track, &final_run);
        if translation.len() > 1 {
            if let (
                Some(_endpoint),
                CarrierRecovery::Vstol {
                    landing_point,
                    approach_axis_port_m,
                    ..
                },
            ) = (final_run.last(), &track.carrier_info.recovery)
            {
                // The recorded V/STOL datums use plane.position (DCS aircraft
                // origin) for the horizontal trace, while spot 7.5 is calibrated
                // against the AV-8B pilot-ground landing_reference. Therefore the
                // physical lateral value of the origin at an exact 7.5 touchdown
                // is shorter than the pilot-ground displacement.
                //
                // Current calibration:
                //   hover axis -> pilot-ground 7.5 = 27.24 - 3.10 = 24.14 m
                //   pilot-ground offset from origin = 3.43 m
                //   hover axis -> aircraft origin at exact 7.5 = 20.71 m
                //
                // IMPORTANT: use a FIXED transform between those two known
                // references. Older builds anchored the transform on endpoint.y
                // (the aircraft's actual lateral position at x=0). If the pilot
                // had already started the side-step before crossing x=0, that
                // endpoint could sit very close to physical_75_y_nm. The resulting
                // tiny denominator made the display scale explode and produced the
                // long vertical green/red spike seen in V1.20.
                //
                // y=0 (hover axis) is fixed to visual y=0 and the physical aircraft
                // origin at exact spot 7.5 is fixed to the yellow 7.5 marker. This
                // transform therefore cannot become singular and is independent of
                // when the pilot starts the lateral translation.
                let physical_75_y_m =
                    *approach_axis_port_m + landing_point.x - track.plane_info.landing_reference.x;
                let physical_75_y_nm = m_to_nm(physical_75_y_m);
                let visual_75_y_nm = vstol_visual_ref_y_nm.unwrap_or(physical_75_y_nm);
                let scale = if physical_75_y_nm.abs() > 1.0e-9 {
                    visual_75_y_nm / physical_75_y_nm
                } else {
                    1.0
                };

                // Once the terminal translation begins, keep its entire segment in
                // the same fixed visual coordinate system, including the synthetic
                // x=0 endpoint already stored at the end of `combined`. This avoids
                // connecting an unscaled x=0 point to a scaled next sample, which
                // would otherwise create a smaller vertical hook at the transition.
                if let Some(last) = combined.last_mut() {
                    last.y *= scale;
                }

                combined.extend(translation.into_iter().skip(1).map(|d| {
                    let real_y_nm = m_to_nm(d.y);
                    Datum {
                        x: m_to_nm(d.x),
                        y: real_y_nm * scale,
                        ..copy_datum(&d)
                    }
                }));
            }
        }
        vec![combined]
    } else {
        select_catobar_display_runs(&track.datums)
            .into_iter()
            .map(|run| {
                run.iter()
                    .map(|d| Datum {
                        x: m_to_nm(d.x),
                        y: m_to_nm(d.y),
                        ..copy_datum(d)
                    })
                    .collect()
            })
            .collect()
    };

    let runs: Vec<Vec<_>> = track_runs_in_nm
        .iter()
        .map(|run| {
            run.iter()
                .map(|d| ((d.x, d.y), aoa_color(d.aoa, track.plane_info)))
                .collect()
        })
        .collect();
    draw_aoa_runs(&mut chart, &runs)?;

    // Draw the calibrated V/STOL 7.5 marker last so the terminal trace or
    // the Tarawa artwork can never hide it.
    if let Some(visual_ref_y) = vstol_visual_ref_y_nm {
        draw_spot_marker(&mut chart, (0.0, visual_ref_y))?;
    }

    Ok(())
}

/// Converging lineup corridors at 0.25°, 0.75°, 3° and 6° either side of the axis, from `axis_y`
/// at x=0.
fn draw_lineup_corridors<X>(
    chart: &mut ChartContext<'_, BitMapBackend<'_, RGBPixel>, Cartesian2d<X, RangedCoordf64>>,
    range_end_nm: f64,
    axis_y: f64,
) -> Result<(), DrawError>
where
    X: Ranged<ValueType = f64>,
{
    let lines = [
        (0.25f64, THEME_GUIDE_AXIS),
        (0.75, THEME_GUIDE_GREEN),
        (3.0, THEME_GUIDE_YELLOW),
        (6.0, THEME_GUIDE_RED),
    ];
    for (deg, color) in lines {
        let y = deg.to_radians().tan() * range_end_nm;
        for end in [y, y.neg()] {
            chart.draw_series(LineSeries::new(
                [(0.0, axis_y), (range_end_nm, axis_y + end)],
                color.mix(0.35),
            ))?;
        }
    }
    Ok(())
}

/// The V/STOL spot 7.5 marker.
fn draw_spot_marker<X>(
    chart: &mut ChartContext<'_, BitMapBackend<'_, RGBPixel>, Cartesian2d<X, RangedCoordf64>>,
    at: (f64, f64),
) -> Result<(), DrawError>
where
    X: Ranged<ValueType = f64>,
{
    chart.draw_series(std::iter::once(Circle::new(
        at,
        VSTOL_MARKER_RADIUS_PX + 1,
        THEME_GUIDE_YELLOW.filled(),
    )))?;
    Ok(())
}

#[tracing::instrument(skip_all)]
fn draw_side_view(
    track: &TrackResult,
    canvas: DrawingArea<BitMapBackend<'_, RGBPixel>, Shift>,
) -> Result<(), DrawError> {
    let side_range = side_range_y(track);
    let chart_range_x = if track.carrier_info.is_vstol() {
        VSTOL_RANGE_X
    } else {
        RANGE_X
    };
    let mut chart = ChartBuilder::on(&canvas)
        .margin(0u32)
        .x_label_area_size(0u32)
        .y_label_area_size(0u32)
        .build_cartesian_2d(
            CustomRange(
                chart_range_x
                    .clone()
                    .with_key_points(vec![0.25f64, 0.5, 0.75, 1.0]),
            ),
            side_range.clone(),
        )?;

    if let CarrierRecovery::Vstol {
        target_altitude_ft, ..
    } = &track.carrier_info.recovery
    {
        // Use the user-provided Tarawa side profile.  The clean asset is stored
        // under /img as a recovery-only asset while the pink-square copy was used
        // only to calibrate the spot-7.5 pixel reference.
        let visual_deck_alt_ft = *target_altitude_ft - VSTOL_TERMINAL_DESCENT_DISPLAY_FT;
        let (plot_w, plot_h) = chart.plotting_area().dim_in_pixel();
        let x_nm_per_px = (chart_range_x.end - chart_range_x.start) / f64::from(plot_w.max(1));
        let y_ft_per_px = (side_range.end - side_range.start) / f64::from(plot_h.max(1));

        let img = themed_png_from_bytes(include_bytes!("../img/tarawa-vstol-recovery-side.png"))?;
        let src_w = img.width() as f64;
        let src_h = img.height() as f64;
        let display_w = TARAWA_SIDE_DISPLAY_WIDTH_PX;
        let display_h = ((src_h / src_w) * f64::from(display_w)).round() as u32;
        let resized = img.resize_exact(display_w, display_h.max(1), FilterType::CatmullRom);

        // The side-view pink square marks the deck-level 7.5 location. Align its
        // x coordinate with x=0 and place it exactly 50 ft below the 120-ft
        // hover reference. This is a V/STOL display transform only; the raw
        // aircraft altitude remains unchanged in the recorded data.
        let ref_x_px = TARAWA_SIDE_REF_PX.0 / src_w * f64::from(display_w);
        let ref_y_px = TARAWA_SIDE_REF_PX.1 / src_h * f64::from(display_h.max(1));
        let anchor_x = -ref_x_px * x_nm_per_px;
        let anchor_y = visual_deck_alt_ft + ref_y_px * y_ft_per_px;
        let elem: BitMapElement<_> = ((anchor_x, anchor_y), resized).into();
        chart.draw_series(std::iter::once(elem))?;

        // CATOBAR-style glide-path fan translated upward to the V/STOL target.
        // The centreline reaches 120 ft above the water at x=0 (abeam 7.5).
        // AV-8B V/STOL guide fan centred on the aircraft-specific 3.0-degree
        // glide slope.  The +/-0.5 and +/-1.0 degree boundaries deliberately
        // match the CATOBAR-derived grading thresholds used for GS deviations.
        // The +/-0.25 green lines are visual inner references only.
        // Over the stern the fan converges on the ramp instead, the pilot's eye 50 ft above the
        // deck, around the two published slopes, and the path is level from there to the spot.
        let (foot_nm, foot_ft, lowest_deg, highest_deg) = match track.over_the_stern_slope() {
            Some(slope) => (
                m_to_nm(slope.foot_astern_of_spot_m),
                m_to_ft(slope.foot_altitude_m),
                slope.lowest_deg,
                slope.highest_deg,
            ),
            None => (
                0.0,
                *target_altitude_ft,
                track.plane_info.glide_slope,
                track.plane_info.glide_slope,
            ),
        };
        let mut lines = vec![
            (lowest_deg - 1.0, THEME_GUIDE_RED),
            (lowest_deg - 0.5, THEME_GUIDE_YELLOW),
            (lowest_deg - 0.25, THEME_GUIDE_GREEN),
            (lowest_deg, THEME_GUIDE_AXIS),
            (highest_deg + 0.25, THEME_GUIDE_GREEN),
            (highest_deg + 0.5, THEME_GUIDE_YELLOW),
            (highest_deg + 1.0, THEME_GUIDE_RED),
        ];
        if foot_nm > 0.0 {
            lines.push((highest_deg, THEME_GUIDE_AXIS));
            chart.draw_series(LineSeries::new(
                [(0.0, foot_ft), (foot_nm, foot_ft)],
                THEME_GUIDE_AXIS.mix(0.35),
            ))?;
        }

        for (deg, color) in lines {
            let mut x = chart_range_x.end;
            let mut y = foot_ft + nm_to_ft(deg.to_radians().tan() * (chart_range_x.end - foot_nm));
            if y > side_range.end {
                x = foot_nm + ft_to_nm(side_range.end - foot_ft) / deg.to_radians().tan();
                y = side_range.end;
            }
            chart.draw_series(LineSeries::new(
                [(foot_nm, foot_ft), (x, y)],
                color.mix(0.35),
            ))?;
        }

        // Keep the guide fan converging on the 120-ft hover reference, but
        // dissociate the yellow final-position marker from that hover datum.
        // The yellow point represents the deck-level 7.5 touchdown location,
        // visually 50 ft below the hover reference, matching the top-view logic
        // where the guide convergence and the physical 7.5 spot are distinct.
    } else {
        // carrier side image is 300x150px which corresponds to 115x57.5m
        let (w, _h) = canvas.dim_in_pixel();
        let a = nm_to_m(RANGE_X.end - RANGE_X.start);
        let m2px = f64::from(w) / a;
        let img_size = ((115.0 * m2px) as u32, (57.5 * m2px) as u32);
        let img_carrier_side = legacy_sprite(include_bytes!("../img/carrier-side.png"), img_size)?;
        let elem: BitMapElement<_> = ((-m_to_nm(115.0 * 1.0 / 3.0), 24.0), img_carrier_side).into();
        chart.draw_series(std::iter::once(elem))?;

        // draw centerline
        let lines = [
            (track.plane_info.glide_slope - 0.9, THEME_GUIDE_RED),
            (track.plane_info.glide_slope - 0.6, THEME_GUIDE_YELLOW),
            (track.plane_info.glide_slope - 0.25, THEME_GUIDE_GREEN),
            (track.plane_info.glide_slope, THEME_GUIDE_AXIS),
            (track.plane_info.glide_slope + 0.25, THEME_GUIDE_GREEN),
            (track.plane_info.glide_slope + 0.7, THEME_GUIDE_YELLOW),
            (track.plane_info.glide_slope + 1.5, THEME_GUIDE_RED),
        ];

        for (deg, color) in lines {
            let mut x = RANGE_X.end;
            let mut y = nm_to_ft(deg.to_radians().tan() * RANGE_X.end);
            if y > SIDE_RANGE_Y.end {
                x = ft_to_nm(SIDE_RANGE_Y.end) / deg.to_radians().tan();
                y = SIDE_RANGE_Y.end;
            }
            chart.draw_series(LineSeries::new([(0.0, 0.0), (x, y)], color.mix(0.35)))?;
        }
    }

    let vstol = track.carrier_info.is_vstol();
    let final_run = select_final_approach_datums(track);
    let track_descent_runs: Vec<Vec<Datum>> = if vstol {
        let mut combined = final_run
            .iter()
            .map(|d| Datum {
                x: m_to_nm(d.x),
                alt: m_to_ft(d.alt),
                ..copy_datum(d)
            })
            .collect::<Vec<_>>();

        // Vertical terminal phase: after x=0, continue the trace through the
        // hover-to-deck descent.  The real AV-8B origin altitude at touchdown
        // contact is deck altitude minus the (negative) landing-reference Y.
        // Remap only this terminal segment so that a correct touchdown reaches
        // the user-marked 7.5 deck point, visually 50 ft below the hover datum.
        let translation = select_vstol_translation_datums(track, &final_run);
        if translation.len() > 1 {
            if let (
                Some(endpoint),
                CarrierRecovery::Vstol {
                    target_altitude_ft, ..
                },
            ) = (final_run.last(), &track.carrier_info.recovery)
            {
                let start_alt_ft = m_to_ft(endpoint.alt);
                // The exact land-event datum appended by Track::landed() is
                // the authoritative touchdown altitude for the terminal display.
                // This removes the small remaining gap caused by estimating the
                // touchdown altitude from static aircraft geometry.
                let physical_touchdown_alt_ft = translation
                    .last()
                    .map(|d| m_to_ft(d.alt))
                    .unwrap_or_else(|| {
                        m_to_ft(
                            track.carrier_info.deck_altitude - track.plane_info.landing_reference.y,
                        )
                    });
                let visual_deck_alt_ft = *target_altitude_ft - VSTOL_TERMINAL_DESCENT_DISPLAY_FT;
                let scale = terminal_altitude_scale(
                    track.touchdown_time_dcs.is_some(),
                    start_alt_ft,
                    physical_touchdown_alt_ft,
                    visual_deck_alt_ft,
                );

                combined.extend(translation.into_iter().skip(1).map(|d| {
                    let real_alt_ft = m_to_ft(d.alt);
                    Datum {
                        x: m_to_nm(d.x),
                        alt: start_alt_ft + (real_alt_ft - start_alt_ft) * scale,
                        ..copy_datum(&d)
                    }
                }));
            }
        }
        vec![combined]
    } else {
        select_catobar_display_runs(&track.datums)
            .into_iter()
            .map(|run| {
                run.iter()
                    .map(|d| Datum {
                        x: m_to_nm(d.x),
                        alt: m_to_ft(d.alt),
                        ..copy_datum(d)
                    })
                    .collect()
            })
            .collect()
    };

    let runs: Vec<Vec<_>> = track_descent_runs
        .iter()
        .map(|run| {
            run.iter()
                .map(|d| ((d.x, d.alt), aoa_color(d.aoa, track.plane_info)))
                .collect()
        })
        .collect();
    draw_aoa_runs(&mut chart, &runs)?;

    // Draw the deck-level 7.5 marker last so it remains visible even when the
    // touchdown trace terminates on the exact same point.
    if let CarrierRecovery::Vstol {
        target_altitude_ft, ..
    } = &track.carrier_info.recovery
    {
        let visual_deck_alt_ft = *target_altitude_ft - VSTOL_TERMINAL_DESCENT_DISPLAY_FT;
        draw_spot_marker(&mut chart, (0.0, visual_deck_alt_ft))?;
    }

    Ok(())
}

/// Plot ranges in metres (x = aft of the spot, y = starboard of it) holding every point, with
/// the same number of metres per pixel on both axes.
fn equal_aspect_ranges(
    points: impl Iterator<Item = (f64, f64)>,
    plot_px: (u32, u32),
) -> (Range<f64>, Range<f64>) {
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for (x, y) in points {
        x0 = x0.min(x);
        x1 = x1.max(x);
        y0 = y0.min(y);
        y1 = y1.max(y);
    }
    let pad = 10.0;
    let (x0, x1, y0, y1) = (x0 - pad, x1 + pad, y0 - pad, y1 + pad);
    let metres_per_px =
        ((x1 - x0) / f64::from(plot_px.0.max(1))).max((y1 - y0) / f64::from(plot_px.1.max(1)));
    let half_w = metres_per_px * f64::from(plot_px.0) / 2.0;
    let half_h = metres_per_px * f64::from(plot_px.1) / 2.0;
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    ((cx - half_w)..(cx + half_w), (cy - half_h)..(cy + half_h))
}

/// The terminal phases of a V/STOL pass (`crate::vstol_phases`): one line per phase, then the
/// track seen from above in the ship's frame. Diagnostic only, like the JSON block it reads.
fn draw_vstol_phases(
    track: &TrackResult,
    phases: &crate::vstol_phases::VstolPhaseReport,
    area: DrawingArea<BitMapBackend<'_, RGBPixel>, Shift>,
) -> Result<(), DrawError> {
    let margin = VSTOL_PHASES_MARGIN_PX as i32 + 2;
    let title_width = theme::label(&area, "V/STOL PHASES", 12.0, CYAN, (margin, 18))?;
    theme::text(
        &area,
        theme::BODY,
        20.0,
        TEXT_MUTED,
        "measured",
        (margin + title_width + 14, 18),
    )?;
    let over_the_stern = track.graded_over_the_stern();
    let lines = phases.display_lines(over_the_stern);
    // One size for the four lines, set by the longest.
    let room = WIDTH as i32 - 2 * margin;
    let size = lines.iter().fold(21.0, |size, line| {
        fitting_size(theme::BODY, line, room, size)
    });
    for (index, line) in lines.iter().enumerate() {
        theme::text(
            &area,
            theme::BODY,
            size,
            TEXT_SOFT,
            line,
            (margin, 46 + 27 * index as i32),
        )?;
    }

    let (_, plot_area) = area.split_vertically(VSTOL_PHASES_TEXT_HEIGHT);
    let terminal = phases.terminal_series(over_the_stern);
    // Ship frame seen from above, bow to the left as in the views above: x is aft of the spot.
    let centreline = match &track.carrier_info.recovery {
        CarrierRecovery::Vstol { landing_point, .. } => -landing_point.x,
        _ => 0.0,
    };
    let half_deck = phases.criteria.deck_max_lateral_from_centerline_m;
    let contact = phases.phases.touchdown.as_ref().map(|touchdown| {
        (
            -touchdown.event.forward_of_spot_m,
            touchdown.event.starboard_of_spot_m,
        )
    });
    let plot_px = (
        WIDTH - 2 * VSTOL_PHASES_MARGIN_PX - VSTOL_PHASES_Y_LABEL_AREA,
        VSTOL_PHASES_PLOT_HEIGHT - VSTOL_PHASES_MARGIN_PX - VSTOL_PHASES_X_LABEL_AREA,
    );
    let (x_range, y_range) = equal_aspect_ranges(
        terminal
            .iter()
            .map(|sample| (-sample.forward_of_spot_m, sample.starboard_of_spot_m))
            .chain(contact)
            .chain([
                (-30.0, centreline - half_deck),
                (30.0, centreline + half_deck),
            ]),
        plot_px,
    );

    let mut chart = ChartBuilder::on(&plot_area)
        .margin_left(VSTOL_PHASES_MARGIN_PX)
        .margin_right(VSTOL_PHASES_MARGIN_PX)
        .margin_bottom(VSTOL_PHASES_MARGIN_PX)
        .x_label_area_size(VSTOL_PHASES_X_LABEL_AREA)
        .y_label_area_size(VSTOL_PHASES_Y_LABEL_AREA)
        .build_cartesian_2d(x_range.clone(), y_range.clone())?;
    chart
        .configure_mesh()
        .light_line_style(PANEL_BG.mix(0.0))
        .bold_line_style(CYAN.mix(0.08))
        .axis_style(CYAN.mix(0.35))
        .x_label_style(axis_text())
        .y_label_style(axis_text())
        .axis_desc_style(theme::BODY.style(19.0, TEXT_MUTED))
        .x_label_formatter(&|aft| format!("{:.0}", 0.0 - aft))
        .y_label_formatter(&|starboard| format!("{starboard:.0}"))
        .x_desc("m forward of spot 7.5 (negative: aft)")
        .y_desc("m starboard")
        .draw()?;

    // Deck centreline and edges, across the whole view.
    chart.draw_series(LineSeries::new(
        [(x_range.start, centreline), (x_range.end, centreline)],
        CYAN.mix(0.35).stroke_width(1),
    ))?;
    for edge in [centreline - half_deck, centreline + half_deck] {
        chart.draw_series(LineSeries::new(
            [(x_range.start, edge), (x_range.end, edge)],
            CYAN.mix(0.7).stroke_width(2),
        ))?;
    }

    // The track, one colour per phase, broken at capture gaps longer than a phase allows.
    let colour = |time: f64| match phases.phase_at(time, over_the_stern) {
        Some("hover_abeam" | "hover_over_spot") => THEME_PHASE_HOVER,
        Some("cross" | "level_over_deck") => THEME_GUIDE_YELLOW,
        Some("vertical_descent") => THEME_GUIDE_GREEN,
        _ => TEXT_SOFT,
    };
    let point = |sample: &crate::vstol_phases::VstolSample| {
        (-sample.forward_of_spot_m, sample.starboard_of_spot_m)
    };
    let mut run: Vec<(f64, f64)> = Vec::new();
    let mut run_colour = None;
    for (index, sample) in terminal.iter().enumerate() {
        let gap = index > 0
            && sample.time_dcs - terminal[index - 1].time_dcs > phases.criteria.max_phase_gap_s;
        let sample_colour = colour(sample.time_dcs);
        if gap || run_colour != Some(sample_colour) {
            if let Some(previous) = run_colour.filter(|_| run.len() > 1) {
                chart.draw_series(LineSeries::new(run.clone(), previous.stroke_width(2)))?;
            }
            // A new colour continues from the last point; a gap starts afresh.
            let last = run.last().copied().filter(|_| !gap);
            run.clear();
            run.extend(last);
            run_colour = Some(sample_colour);
        }
        run.push(point(sample));
    }
    if let Some(colour) = run_colour.filter(|_| run.len() > 1) {
        chart.draw_series(LineSeries::new(run, colour.stroke_width(2)))?;
    }

    chart.draw_series(std::iter::once(Circle::new(
        (0.0, 0.0),
        5,
        THEME_GUIDE_RED.filled(),
    )))?;
    // A hover or a vertical descent hardly moves seen from above: mark where each phase starts.
    let found = &phases.phases;
    let descent = (
        found
            .vertical_descent
            .map(|phase| phase.interval.start_time_dcs),
        THEME_GUIDE_GREEN,
    );
    let starts = if over_the_stern {
        [
            (
                found
                    .level_over_deck
                    .map(|phase| phase.interval.start_time_dcs),
                THEME_GUIDE_YELLOW,
            ),
            (
                found
                    .hover_over_spot
                    .map(|phase| phase.interval.start_time_dcs),
                THEME_PHASE_HOVER,
            ),
            descent,
        ]
    } else {
        [
            (
                found.hover_abeam.map(|phase| phase.interval.start_time_dcs),
                THEME_PHASE_HOVER,
            ),
            (
                found.cross.map(|phase| phase.interval.start_time_dcs),
                THEME_GUIDE_YELLOW,
            ),
            descent,
        ]
    };
    // Phases that start where the previous one did stay visible as rings around it.
    for ((start, colour), radius) in starts.into_iter().zip([8, 6, 4]) {
        if let Some(sample) =
            start.and_then(|time| terminal.iter().find(|sample| sample.time_dcs >= time))
        {
            chart.draw_series(std::iter::once(Circle::new(
                point(sample),
                radius,
                colour.filled(),
            )))?;
        }
    }
    chart.draw_series(std::iter::once(Text::new(
        "7.5",
        (0.0, 0.0),
        theme::BODY_BOLD
            .style(19.0, TEXT_SOFT)
            .pos(plotters::style::text_anchor::Pos::new(
                plotters::style::text_anchor::HPos::Left,
                plotters::style::text_anchor::VPos::Bottom,
            )),
    )))?;
    if let Some(contact) = contact {
        chart.draw_series(std::iter::once(Circle::new(
            contact,
            6,
            TEXT_MAIN.stroke_width(2),
        )))?;
    }

    // Legend, one row between the text lines and the plot.
    let [first, second] = if over_the_stern {
        [
            // Short, to hold the row in the panel: the lines above name both in full.
            ("level", THEME_GUIDE_YELLOW),
            ("hover", THEME_PHASE_HOVER),
        ]
    } else {
        [
            ("hover abeam", THEME_PHASE_HOVER),
            ("cross", THEME_GUIDE_YELLOW),
        ]
    };
    let legend = [
        ("approach / other", TEXT_SOFT),
        first,
        second,
        ("vertical descent", THEME_GUIDE_GREEN),
        ("contact", TEXT_MAIN),
        ("deck centreline and edges", CYAN),
    ];
    let legend_top = 46 + 27 * 4 + 6;
    let mut legend_x = margin;
    for (label, colour) in legend {
        area.draw(&PathElement::new(
            vec![(legend_x, legend_top + 5), (legend_x + 24, legend_top + 5)],
            colour.stroke_width(3),
        ))?;
        legend_x += 32;
        legend_x += theme::text(
            &area,
            theme::BODY,
            19.0,
            TEXT_SOFT,
            label,
            (legend_x, legend_top),
        )? + 22;
    }
    Ok(())
}

fn fmt_gate(gate: Option<&GateDatum>, quality: &GateQuality, vstol: bool) -> String {
    match gate {
        Some(g) if vstol => format!("ALT {:+.0}ft  LAT {:+.0}ft", g.gs_deviation_ft, g.lineup_ft),
        Some(g) => format!(
            "GS {:+.1}\u{00B0}  LU {:+.1}\u{00B0}",
            g.gs_deviation_deg, g.lineup_deg
        ),
        None if quality.coverage_source == Some("continuous_trajectory_bracket") => {
            "COVERED — continuous trajectory".to_string()
        }
        None if quality.status == GateStatus::Late => "LATE".to_string(),
        None if quality.status == GateStatus::Invalid => {
            if quality.reason.as_deref() == Some("stale_gate_bracket") {
                quality.bracket_gap_ms.map_or_else(
                    || "INVALID — stale bracket".to_string(),
                    |gap| format!("INVALID — bracket gap {:.0} ms", gap),
                )
            } else {
                format!(
                    "INVALID — {}",
                    quality.reason.as_deref().unwrap_or("telemetry unavailable")
                )
            }
        }
        None => "TELEMETRY UNAVAILABLE".to_string(),
    }
}

/// Preserve every continuous fragment belonging to the latest CATOBAR final.
/// Fragments are deliberately returned separately so the renderer never draws
/// a line through a telemetry outage.
fn select_catobar_display_runs(datums: &[Datum]) -> Vec<Vec<Datum>> {
    const MAX_FRAGMENT_GAP_S: f64 = 2.0;
    const MAX_FINAL_DURATION_S: f64 = 45.0;

    let runs = continuous_final_runs(datums);
    let Some(selected_index) = runs
        .iter()
        .rposition(|run| inbound_span_nm(run) >= MIN_FINAL_SPAN_NM)
        .or_else(|| runs.iter().rposition(|run| inbound_span_nm(run) > 0.0))
    else {
        return Vec::new();
    };

    let final_time = runs[selected_index]
        .last()
        .map(|datum| datum.time)
        .unwrap_or_default();
    let mut first_index = selected_index;
    while first_index > 0 {
        let previous = &runs[first_index - 1];
        let current = &runs[first_index];
        let Some((previous_end, current_start)) = previous.last().zip(current.first()) else {
            break;
        };
        let gap = current_start.time - previous_end.time;
        let still_inbound = previous_end.x + 20.0 >= current_start.x;
        let recent = final_time - previous_end.time <= MAX_FINAL_DURATION_S;
        if gap <= 0.0 || gap > MAX_FRAGMENT_GAP_S || !still_inbound || !recent {
            break;
        }
        first_index -= 1;
    }
    runs.into_iter()
        .skip(first_index)
        .take(selected_index - first_index + 1)
        .collect()
}

fn aoa_color(aoa: f64, plane_info: &'static AirplaneInfo) -> RGBColor {
    // Every module's rating table is a chain of `<=`/`<` comparisons, all of which are false for
    // NaN, so an unknown AoA used to fall through to the last arm and be painted as Slow
    // (review finding F17). Grading already skips non-finite AoA; the chart must too.
    if !aoa.is_finite() {
        return THEME_AOA_UNKNOWN;
    }
    match (plane_info.aoa_rating)(aoa) {
        Aoa::Fast => THEME_AOA_FAST,
        Aoa::SlightlyFast => THEME_AOA_SLIGHTLY_FAST,
        Aoa::OnSpeed => THEME_AOA_ON_SPEED,
        Aoa::SlightlySlow => THEME_AOA_SLIGHTLY_SLOW,
        Aoa::Slow => THEME_AOA_SLOW,
    }
}

struct CustomRange(WithKeyPoints<RangedCoordf64>);

impl Ranged for CustomRange {
    type ValueType = <plotters::coord::types::RangedCoordf64 as Ranged>::ValueType;
    type FormatOption = plotters::coord::ranged1d::NoDefaultFormatting;

    fn map(&self, value: &Self::ValueType, limit: (i32, i32)) -> i32 {
        self.0.map(value, limit)
    }

    fn key_points<Hint: plotters::coord::ranged1d::KeyPointHint>(
        &self,
        hint: Hint,
    ) -> Vec<Self::ValueType> {
        self.0.key_points(hint)
    }

    fn range(&self) -> std::ops::Range<Self::ValueType> {
        self.0.range()
    }

    fn axis_pixel_range(&self, limit: (i32, i32)) -> std::ops::Range<i32> {
        self.0.axis_pixel_range(limit)
    }
}

impl ValueFormatter<f64> for CustomRange {
    fn format(v: &f64) -> String {
        match *v {
            v if (v - 0.25).abs() < f64::EPSILON => "¼ nm".to_string(),
            v if (v - 0.50).abs() < f64::EPSILON => "½ nm".to_string(),
            v if (v - 0.75).abs() < f64::EPSILON => "¾ nm".to_string(),
            _ => format!("{}nm", v),
        }
    }
}

#[cfg(test)]
mod layout_tests {
    use super::{
        aoa_color, chart_layout, fitting_size, pattern_branch_diagnostic,
        select_catobar_display_runs, select_catobar_final_datums, select_pattern_branches,
        select_vstol_final_datums, terminal_altitude_scale, theme, wrapped_lines, Datum,
        PatternDatum, PANEL_GAP, THEME_AOA_SLOW, THEME_AOA_UNKNOWN,
    };

    #[test]
    fn a_long_phase_line_shrinks_to_the_panel() {
        // Cut at the image edge in the capture of 28 December 2026.
        let line = "Touchdown: sink 1.6 m/s, drift 0.0 m/s forward and 0.0 m/s starboard, nose \
                    +0\u{00B0} from the ship's heading; read on the deck, no DCS touchdown event";
        assert!(theme::text_width(theme::BODY, 21.0, line) > 964);
        let size = fitting_size(theme::BODY, line, 964, 21.0);
        assert!((15.0..21.0).contains(&size), "{size}");
        assert!(theme::text_width(theme::BODY, size, line) <= 964);
    }

    #[test]
    fn a_long_reason_is_wrapped_between_words_without_losing_any() {
        let reason = "Grading unavailable: the recorded approach stopped 512 m from the touchdown \
                      point, before 1/4 NM. A positioning/detection limitation, not a pilot failure.";
        let lines = wrapped_lines(theme::BODY, reason, 1_000, 21.0);
        assert!(lines.len() > 1);
        assert_eq!(lines.join(" "), reason);
        for line in &lines {
            assert!(
                theme::text_width(theme::BODY, 21.0, line) <= 1_000,
                "{line}"
            );
        }
        assert_eq!(
            wrapped_lines(theme::BODY, "OK: short.", 1_000, 21.0),
            ["OK: short."]
        );
        assert!(wrapped_lines(theme::BODY, "", 1_000, 21.0).is_empty());
    }

    #[test]
    fn unknown_aoa_is_painted_neutral_not_slow() {
        for aircraft in ["FA-18C_hornet", "F-14B", "T-45", "AV8BNA"] {
            let plane = crate::data::AirplaneInfo::by_type(aircraft).unwrap();
            assert_eq!(aoa_color(f64::NAN, plane), THEME_AOA_UNKNOWN, "{aircraft}");
            assert_eq!(
                aoa_color(f64::INFINITY, plane),
                THEME_AOA_UNKNOWN,
                "{aircraft}"
            );
            assert_eq!(aoa_color(40.0, plane), THEME_AOA_SLOW, "{aircraft}");
        }
    }

    fn two_complete_final_approach_runs() -> Vec<Datum> {
        let mut datums = Vec::new();

        // The earlier branch deliberately spans farther than the later branch.
        for (index, x_m) in (0..=24).map(|index| (index, 1_200.0 - index as f64 * 50.0)) {
            datums.push(Datum {
                time: index as f64 * 0.1,
                x: x_m,
                y: 180.0,
                aoa: 2.0,
                alt: 100.0,
                ..Datum::default()
            });
        }

        // Leave the shared chart window before commencing the later final.
        datums.push(Datum {
            time: 10.0,
            x: 1_300.0,
            y: 400.0,
            aoa: 2.0,
            alt: 100.0,
            ..Datum::default()
        });

        for (index, x_m) in (0..=22).map(|index| (index, 1_100.0 - index as f64 * 50.0)) {
            datums.push(Datum {
                time: 100.0 + index as f64 * 0.1,
                x: x_m,
                y: 4.0,
                aoa: 7.0,
                alt: 100.0,
                ..Datum::default()
            });
        }

        datums
    }

    #[test]
    fn catobar_chart_panels_do_not_overlap() {
        let (_root_height, side_height, top_start) = chart_layout(false);

        assert_eq!(top_start - side_height, PANEL_GAP);
    }

    #[test]
    fn vstol_chart_panels_do_not_overlap() {
        let (_root_height, side_height, top_start) = chart_layout(true);

        assert_eq!(top_start - side_height, PANEL_GAP);
    }

    #[test]
    fn catobar_final_approach_selection_uses_latest_continuous_inbound_run() {
        let selected = select_catobar_final_datums(&two_complete_final_approach_runs());

        assert!(!selected.is_empty());
        assert!(selected.iter().all(|datum| datum.time >= 100.0));
        assert!(selected.iter().all(|datum| datum.y == 4.0));
        assert_eq!(selected.last().map(|datum| datum.x), Some(0.0));
    }

    #[test]
    fn catobar_display_preserves_fragments_without_connecting_them() {
        let mut datums = Vec::new();
        for (time, x) in [
            (1.0, 1_300.0),
            (1.1, 1_240.0),
            (2.0, 1_100.0),
            (2.1, 1_040.0),
        ] {
            datums.push(Datum {
                time,
                x,
                y: 0.0,
                alt: 80.0,
                ..Datum::default()
            });
        }
        let runs = select_catobar_display_runs(&datums);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].last().unwrap().x, 1_240.0);
        assert_eq!(runs[1].first().unwrap().x, 1_100.0);
    }

    #[test]
    fn vstol_final_approach_selection_preserves_longest_completed_branch_policy() {
        let selected = select_vstol_final_datums(&two_complete_final_approach_runs());

        assert!(!selected.is_empty());
        assert!(selected.iter().all(|datum| datum.time < 100.0));
        assert!(selected.iter().all(|datum| datum.y == 180.0));
        assert_eq!(selected.last().map(|datum| datum.x), Some(0.0));
    }

    /// A Harrier that flew over the deck at 200 ft and left is not drawn down to the deck.
    #[test]
    fn only_a_landing_is_stretched_down_to_the_deck_marker() {
        let drawn_end = |touched_down, end_alt_ft: f64| {
            220.0
                + (end_alt_ft - 220.0)
                    * terminal_altitude_scale(touched_down, 220.0, end_alt_ft, 70.0)
        };
        assert!((drawn_end(true, 72.0) - 70.0).abs() < 1.0e-9);
        assert_eq!(drawn_end(false, 200.0), 200.0);
        assert_eq!(drawn_end(true, 220.0), 220.0);
    }

    fn pattern_datum(time: f64, astern_m: f64) -> PatternDatum {
        PatternDatum {
            time,
            astern_m,
            port_m: 0.0,
            alt_ft: 600.0,
            aoa: 7.0,
        }
    }

    #[test]
    fn simple_pattern_stays_in_one_primary_branch() {
        let datums = [
            pattern_datum(0.0, 2_000.0),
            pattern_datum(1.0, 1_600.0),
            pattern_datum(2.0, 1_200.0),
            pattern_datum(3.0, 800.0),
            pattern_datum(4.0, 400.0),
            pattern_datum(5.0, 200.0),
        ];

        let selection = select_pattern_branches(&datums, Some(4.5), Some(5.0));
        assert_eq!(selection.ranges, vec![0..6]);
        assert_eq!(selection.primary_index, Some(0));
        assert_eq!(selection.reason, "groove_entry");
    }

    #[test]
    fn repeated_high_passes_are_separate_and_the_groove_branch_is_primary() {
        let datums = [
            // First high pass, followed by a departure of more than 150 m.
            pattern_datum(0.0, 2_500.0),
            pattern_datum(1.0, 2_100.0),
            pattern_datum(2.0, 1_700.0),
            pattern_datum(3.0, 1_300.0),
            pattern_datum(4.0, 900.0),
            pattern_datum(5.0, 1_000.0),
            pattern_datum(6.0, 1_100.0),
            // Circuit and second high pass.
            pattern_datum(7.0, 1_500.0),
            pattern_datum(8.0, 1_900.0),
            pattern_datum(9.0, 2_300.0),
            pattern_datum(10.0, 1_900.0),
            pattern_datum(11.0, 1_500.0),
            pattern_datum(12.0, 1_100.0),
            pattern_datum(13.0, 800.0),
            pattern_datum(14.0, 900.0),
            pattern_datum(15.0, 1_000.0),
            // Circuit and actual final.
            pattern_datum(16.0, 1_400.0),
            pattern_datum(17.0, 1_800.0),
            pattern_datum(18.0, 2_200.0),
            pattern_datum(19.0, 1_800.0),
            pattern_datum(20.0, 1_400.0),
            pattern_datum(21.0, 1_000.0),
            pattern_datum(22.0, 850.0),
            pattern_datum(23.0, 450.0),
            pattern_datum(24.0, 100.0),
        ];

        let selection = select_pattern_branches(&datums, Some(22.0), Some(24.0));
        assert_eq!(selection.ranges, vec![0..7, 7..16, 16..25]);
        assert_eq!(selection.primary_index, Some(2));

        let diagnostic = pattern_branch_diagnostic(&datums, Some(22.0), Some(24.0));
        assert_eq!(diagnostic.pattern_branch_count, 3);
        assert_eq!(diagnostic.primary_pattern_branch, Some(2));
        assert_eq!(diagnostic.attenuated_branch_count, 2);
        assert_eq!(diagnostic.selection_reason, "groove_entry");
    }

    #[test]
    fn a_time_discontinuity_never_creates_a_rendering_connection() {
        let datums = [
            pattern_datum(0.0, 2_000.0),
            pattern_datum(1.0, 1_500.0),
            pattern_datum(10.0, 1_000.0),
            pattern_datum(11.0, 500.0),
        ];

        let selection = select_pattern_branches(&datums, None, Some(11.0));
        assert_eq!(selection.ranges, vec![0..2, 2..4]);
        assert_eq!(selection.primary_index, Some(1));
        assert_eq!(selection.reason, "touchdown");
    }
}

// ---------------------------------------------------------------------------
// Pattern (circuit) overview chart
// ---------------------------------------------------------------------------

/// Width in nm of the pattern chart (port–starboard).
const PAT_WIDTH_NM: f64 = 5.0;
/// Height in nm of the pattern chart (ahead–astern, 0 = carrier).
const PAT_ASTERN_NM: f64 = 3.0; // astern (bottom of chart)
const PAT_AHEAD_NM: f64 = 3.0; // ahead  (top of chart)
/// Plot of the pattern PNG, at the same number of pixels per nm on both axes (152 px/nm), so a
/// circle around the carrier stays a circle.
const PAT_PLOT_W: u32 = 760;
const PAT_PLOT_H: u32 = 912;
const PAT_HEADER_H: u32 = 116;
const PAT_INNER: u32 = 16;
const PAT_Y_LABELS: u32 = 56;
const PAT_X_LABELS: u32 = 46;
const PAT_PANEL_W: u32 = PAT_INNER + PAT_Y_LABELS + PAT_PLOT_W + PAT_INNER;
const PAT_PANEL_H: u32 = PAT_INNER + PAT_PLOT_H + PAT_X_LABELS + PAT_INNER / 2;
/// Physical size of the pattern PNG.
const PAT_IMG_W: u32 = 2 * PAGE_PAD + PAT_PANEL_W;
const PAT_IMG_H: u32 = PAT_HEADER_H + PAT_PANEL_H + FOOTER_HEIGHT;

const PATTERN_BRANCH_REVERSAL_M: f64 = 150.0;
const PATTERN_BRANCH_MAX_GAP_S: f64 = 2.0;
const PATTERN_BRANCH_MAX_STEP_M: f64 = 500.0;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(crate) struct PatternRenderingDiagnostic {
    pub pattern_branch_count: usize,
    /// Zero-based index in chronological branch order.
    pub primary_pattern_branch: Option<usize>,
    pub selection_reason: &'static str,
    pub attenuated_branch_count: usize,
}

#[derive(Debug, PartialEq, Eq)]
struct PatternBranchSelection {
    ranges: Vec<std::ops::Range<usize>>,
    primary_index: Option<usize>,
    reason: &'static str,
}

/// Split overview history at a confirmed approach-to-departure reversal or a
/// telemetry discontinuity. A branch starts just after one pass and contains
/// the following circuit plus its next inbound leg, so drawing branches as
/// separate series cannot join two circuits with an artificial chord.
fn select_pattern_branches(
    datums: &[PatternDatum],
    groove_entry_time: Option<f64>,
    touchdown_time: Option<f64>,
) -> PatternBranchSelection {
    #[derive(Clone, Copy)]
    enum Motion {
        Approaching { minimum_distance_m: f64 },
        Departing { maximum_distance_m: f64 },
    }

    if datums.is_empty() {
        return PatternBranchSelection {
            ranges: Vec::new(),
            primary_index: None,
            reason: "no_pattern_data",
        };
    }

    let distance = |datum: &PatternDatum| datum.astern_m.hypot(datum.port_m);
    let mut ranges = Vec::new();
    let mut branch_start = 0;
    let mut motion = Motion::Approaching {
        minimum_distance_m: distance(&datums[0]),
    };

    for index in 1..datums.len() {
        let previous = &datums[index - 1];
        let datum = &datums[index];
        let previous_distance_m = distance(previous);
        let current_distance_m = distance(datum);
        let dt = datum.time - previous.time;
        let step_m = (datum.astern_m - previous.astern_m).hypot(datum.port_m - previous.port_m);
        let continuous = datum.time.is_finite()
            && previous.time.is_finite()
            && previous_distance_m.is_finite()
            && current_distance_m.is_finite()
            && dt > 0.0
            && dt <= PATTERN_BRANCH_MAX_GAP_S
            && step_m.is_finite()
            && step_m <= PATTERN_BRANCH_MAX_STEP_M;

        if !continuous {
            ranges.push(branch_start..index);
            branch_start = index;
            motion = Motion::Approaching {
                minimum_distance_m: distance(datum),
            };
            continue;
        }

        motion = match motion {
            Motion::Approaching { minimum_distance_m }
                if current_distance_m - minimum_distance_m > PATTERN_BRANCH_REVERSAL_M =>
            {
                ranges.push(branch_start..index + 1);
                branch_start = index + 1;
                Motion::Departing {
                    maximum_distance_m: current_distance_m,
                }
            }
            Motion::Approaching { minimum_distance_m } => Motion::Approaching {
                minimum_distance_m: minimum_distance_m.min(current_distance_m),
            },
            Motion::Departing { maximum_distance_m }
                if maximum_distance_m - current_distance_m > PATTERN_BRANCH_REVERSAL_M =>
            {
                Motion::Approaching {
                    minimum_distance_m: current_distance_m,
                }
            }
            Motion::Departing { maximum_distance_m } => Motion::Departing {
                maximum_distance_m: maximum_distance_m.max(current_distance_m),
            },
        };
    }
    if branch_start < datums.len() {
        ranges.push(branch_start..datums.len());
    }
    ranges.retain(|range| !range.is_empty());

    let anchor = groove_entry_time
        .filter(|time| time.is_finite())
        .map(|time| (time, "groove_entry"))
        .or_else(|| {
            touchdown_time
                .filter(|time| time.is_finite())
                .map(|time| (time, "touchdown"))
        });
    let anchored_index = anchor.and_then(|(anchor_time, _)| {
        ranges.iter().position(|range| {
            datums[range.start].time <= anchor_time && anchor_time <= datums[range.end - 1].time
        })
    });
    let primary_index = anchored_index.or_else(|| ranges.len().checked_sub(1));
    let reason = if anchored_index.is_some() {
        anchor.map(|(_, reason)| reason).unwrap_or("latest_branch")
    } else {
        "latest_branch"
    };

    PatternBranchSelection {
        ranges,
        primary_index,
        reason,
    }
}

pub(crate) fn pattern_branch_diagnostic(
    datums: &[PatternDatum],
    groove_entry_time: Option<f64>,
    touchdown_time: Option<f64>,
) -> PatternRenderingDiagnostic {
    let selection = select_pattern_branches(datums, groove_entry_time, touchdown_time);
    PatternRenderingDiagnostic {
        pattern_branch_count: selection.ranges.len(),
        primary_pattern_branch: selection.primary_index,
        selection_reason: selection.reason,
        attenuated_branch_count: selection
            .ranges
            .len()
            .saturating_sub(usize::from(selection.primary_index.is_some())),
    }
}

/// Draw a top-down bird's-eye chart of the full recovery circuit and save it
/// next to the approach chart as `<filename>-pattern.png`.
///
/// Coordinate conventions (carrier = origin):
/// - chart X axis: right = starboard, left = port  (chart_x = -port_m)
/// - chart Y axis: top = ahead of carrier, bottom = astern  (chart_y = -astern_m)
///
/// A standard Case I left-hand circuit will appear with the break/abeam
/// positions on the left side and the approach from the bottom.
#[tracing::instrument(skip_all)]
pub fn draw_pattern_chart(
    out_dir: &std::path::Path,
    filename: &str,
    track: &TrackResult,
) -> Result<PathBuf, DrawError> {
    theme::install_fonts();
    let path = out_dir
        .join(format!("{filename}-pattern"))
        .with_extension("png");
    let size = (PAT_IMG_W, PAT_IMG_H);

    let groove_entry_time = track.groove_entry.as_ref().map(|entry| entry.timestamp_dcs);
    let branch_selection = select_pattern_branches(
        &track.pattern_datums,
        groove_entry_time,
        track.touchdown_time_dcs,
    );

    let mut pixels = vec![0u8; size.0 as usize * size.1 as usize * 3];
    theme::paint_page(&mut pixels, size);
    {
        let root = BitMapBackend::with_buffer(&mut pixels, size).into_drawing_area();
        theme::frame(
            &root,
            (PAGE_PAD as i32, PAT_HEADER_H as i32),
            (
                (PAGE_PAD + PAT_PANEL_W) as i32 - 1,
                (PAT_HEADER_H + PAT_PANEL_H) as i32 - 1,
            ),
            Some(PANEL_BG),
            CYAN,
            PANEL_CHAMFER,
        )?;
        draw_pattern_header(&root, track, &branch_selection)?;
        draw_pattern_plot(track, plot_area(&root), &branch_selection)?;
        draw_aoa_legend(
            &root,
            (PAGE_PAD as i32, (PAT_HEADER_H + PAT_PANEL_H + 20) as i32),
        )?;
    }

    let mut glow = vec![0u8; pixels.len()];
    {
        let root = BitMapBackend::with_buffer(&mut glow, size).into_drawing_area();
        draw_pattern_grade_symbol(&root, track)?;
    }
    theme::add_glow(&mut pixels, &mut glow, size, GLOW_GAIN);

    theme::save_png(&path, &pixels, size)?;
    Ok(path)
}

/// The pattern plot with its axis labels, inside the panel.
fn plot_area<'a>(root: &Area<'a>) -> Area<'a> {
    root.clone().shrink(
        (PAGE_PAD + PAT_INNER, PAT_HEADER_H + PAT_INNER),
        (PAT_Y_LABELS + PAT_PLOT_W, PAT_PLOT_H + PAT_X_LABELS),
    )
}

fn pattern_badge_box() -> ((i32, i32), (i32, i32)) {
    let right = (PAT_IMG_W - PAGE_PAD) as i32 - 1;
    let top = PAGE_PAD as i32;
    ((right - 220, top), (right, top + 82))
}

fn draw_pattern_grade_symbol(root: &Area, track: &TrackResult) -> Result<(), DrawError> {
    let ((x0, y0), _) = pattern_badge_box();
    theme::text(
        root,
        theme::DISPLAY_HEAVY,
        40.0,
        theme::grade_tone(track.pass_grade),
        track.pass_grade.label(),
        (x0 + 18, y0 + 38),
    )?;
    Ok(())
}

fn draw_pattern_header(
    root: &Area,
    track: &TrackResult,
    branch_selection: &PatternBranchSelection,
) -> Result<(), DrawError> {
    let left = PAGE_PAD as i32;
    let ((x0, y0), (x1, y1)) = pattern_badge_box();
    theme::label(root, "LSO // PATTERN", 12.0, MINT, (left, 26))?;
    let room = x0 - left - 24;
    let pilot_size = fitting_size(theme::BODY_BOLD, &track.pilot_name, room, 42.0);
    theme::text(
        root,
        theme::BODY_BOLD,
        pilot_size,
        TEXT_MAIN,
        &track.pilot_name,
        (left, 50),
    )?;

    let mut x = left;
    if track.telemetry_quality.completeness != crate::track::Completeness::Complete {
        x += theme::tag(
            root,
            theme::DISPLAY,
            11.0,
            theme::AMBER,
            "PARTIAL / NO POINTS",
            (left, 80),
            24,
        )? + 14;
    }
    if branch_selection.ranges.len() > 1 {
        let previous_count = branch_selection.ranges.len() - 1;
        let plural = if previous_count > 1 { "s" } else { "" };
        theme::text(
            root,
            theme::BODY,
            21.0,
            TEXT_MUTED,
            &format!("{previous_count} circuit{plural} antérieur{plural} atténué{plural}"),
            (x, 87),
        )?;
    }

    let tone = theme::grade_tone(track.pass_grade);
    theme::frame(
        root,
        (x0, y0),
        (x1, y1),
        Some(theme::mix(PANEL_BG, tone, 0.10)),
        tone,
        14,
    )?;
    theme::label(root, "GRADE", 11.0, tone, (x0 + 18, y0 + 16))?;
    match points_text(track) {
        Some(points) => theme::text_right(
            root,
            theme::DISPLAY,
            15.0,
            TEXT_MAIN,
            &points,
            (x1 - 18, y0 + 16),
        )?,
        None => theme::text_right(
            root,
            theme::DISPLAY,
            13.0,
            TEXT_MUTED,
            "NO PTS",
            (x1 - 18, y0 + 16),
        )?,
    };
    draw_pattern_grade_symbol(root, track)
}

/// The pattern plot: grid, BRC, ship and gate rings, earlier circuits attenuated, then the
/// selected branch and its end marker.
fn draw_pattern_plot(
    track: &TrackResult,
    area: Area,
    branch_selection: &PatternBranchSelection,
) -> Result<(), DrawError> {
    let x_range = (-PAT_WIDTH_NM / 2.0)..(PAT_WIDTH_NM / 2.0);
    // chart_y = -astern_m: carrier at 0, ahead = positive, astern = negative
    let y_range = (-PAT_ASTERN_NM)..PAT_AHEAD_NM;

    let mut chart = ChartBuilder::on(&area)
        .margin(0u32)
        .x_label_area_size(PAT_X_LABELS)
        .y_label_area_size(PAT_Y_LABELS)
        .build_cartesian_2d(x_range, y_range.clone())?;

    let ring = |radius_nm: f64| {
        (0..=180).map(move |step| {
            let angle = f64::from(step) / 180.0 * std::f64::consts::TAU;
            (radius_nm * angle.sin(), radius_nm * angle.cos())
        })
    };

    chart
        .configure_mesh()
        .light_line_style(PANEL_BG.mix(0.0))
        .bold_line_style(CYAN.mix(0.07))
        .axis_style(CYAN.mix(0.35))
        .x_label_style(axis_text())
        .y_label_style(axis_text())
        .axis_desc_style(theme::BODY.style(19.0, TEXT_MUTED))
        .x_desc("← Port                 Starboard →")
        .y_desc("nm")
        .draw()?;

    // BRC reference line through carrier, and range rings every nm.
    chart.draw_series(LineSeries::new(
        [(0.0, y_range.start), (0.0, y_range.end)],
        CYAN.mix(0.25).stroke_width(1),
    ))?;
    for radius_nm in [1.0, 2.0] {
        chart.draw_series(LineSeries::new(ring(radius_nm), CYAN.mix(0.10)))?;
    }

    // Draw the ship image at the chart centre.
    // CATOBAR keeps the original carrier image/scale from the fork.
    // V/STOL swaps only the centre ship image to the Tarawa while keeping
    // the rest of the pattern chart behaviour unchanged.
    let (ship_len_m, ship_wid_m, ship_png) = if track.carrier_info.is_vstol() {
        (
            233.0_f64,
            48.0_f64,
            include_bytes!("../img/tarawa-vstol-pattern-top.png").as_slice(),
        )
    } else {
        (
            333.0_f64,
            99.0_f64,
            include_bytes!("../img/carrier-top-full-transp.png").as_slice(),
        )
    };
    let vs = 4.5_f64;

    let (plot_w, plot_h) = chart.plotting_area().dim_in_pixel();
    let m2px_x = f64::from(plot_w) / nm_to_m(PAT_WIDTH_NM);
    let m2px_y = f64::from(plot_h) / nm_to_m(PAT_ASTERN_NM + PAT_AHEAD_NM);

    let img_w = ((ship_wid_m * vs * m2px_x) as u32).max(1);
    let img_h = ((ship_len_m * vs * m2px_y) as u32).max(1);

    let img = image::load_from_memory_with_format(ship_png, ImageFormat::Png)?
        .rotate90()
        .resize_exact(img_w, img_h, FilterType::CatmullRom)
        .into_rgba8();
    let mut bg = image::RgbaImage::from_pixel(
        img_w,
        img_h,
        image::Rgba([PANEL_BG.0, PANEL_BG.1, PANEL_BG.2, 255]),
    );
    image::imageops::overlay(&mut bg, &img, 0, 0);

    let anchor_x = -m_to_nm(ship_wid_m * vs / 2.0);
    let anchor_y = m_to_nm(ship_len_m * vs / 2.0);
    let elem: BitMapElement<_> = ((anchor_x, anchor_y), image::DynamicImage::ImageRgba8(bg)).into();
    chart.draw_series(std::iter::once(elem))?;

    // Gate rings (1/4, 1/2, 3/4 nm from the carrier), labelled ahead to starboard, the
    // quarter a Case I circuit leaves empty.
    for (gate_nm, name) in [(0.25, "¼"), (0.5, "½"), (0.75, "¾")] {
        chart.draw_series(LineSeries::new(ring(gate_nm), CYAN.mix(0.30)))?;
        let along = gate_nm * std::f64::consts::FRAC_1_SQRT_2;
        chart.draw_series(std::iter::once(Text::new(
            name,
            (along + 0.02, along + 0.02),
            theme::BODY_BOLD.style(19.0, TEXT_SOFT),
        )))?;
    }

    // Draw each circuit as an independent series. Only the branch containing
    // groove entry (or touchdown fallback) keeps the normal AoA colours.
    let mut primary_datums_nm = Vec::new();
    for (branch_index, range) in branch_selection.ranges.iter().enumerate() {
        let datums_nm: Vec<_> = track.pattern_datums[range.clone()]
            .iter()
            .map(|d| PatternDatum {
                time: d.time,
                // chart coords: port on left (negate port_m), ahead at top (negate astern_m)
                astern_m: -m_to_nm(d.astern_m),
                port_m: -m_to_nm(d.port_m),
                alt_ft: d.alt_ft,
                aoa: d.aoa,
            })
            .filter(|d| {
                d.port_m >= -PAT_WIDTH_NM / 2.0
                    && d.port_m <= PAT_WIDTH_NM / 2.0
                    && d.astern_m >= -PAT_ASTERN_NM
                    && d.astern_m <= PAT_AHEAD_NM
            })
            .collect();

        if Some(branch_index) != branch_selection.primary_index {
            chart.draw_series(LineSeries::new(
                datums_nm.iter().map(|d| (d.port_m, d.astern_m)),
                TEXT_MUTED.mix(0.45).stroke_width(1),
            ))?;
            continue;
        }
        primary_datums_nm = datums_nm;
    }
    let primary_run: Vec<_> = primary_datums_nm
        .iter()
        .map(|d| ((d.port_m, d.astern_m), aoa_color(d.aoa, track.plane_info)))
        .collect();
    draw_aoa_runs(&mut chart, &[primary_run])?;

    // Touchdown/end marker belongs to the selected final branch, not to an
    // unrelated later fragment.
    if let Some(last) = primary_datums_nm.last() {
        chart.draw_series(std::iter::once(Circle::new(
            (last.port_m, last.astern_m),
            5,
            TEXT_MAIN.filled(),
        )))?;
    }
    Ok(())
}

#[derive(Debug, thiserror::Error)]
pub enum DrawError {
    #[error(transparent)]
    Plotter(#[from] DrawingAreaErrorKind<<BitMapBackend<'static> as DrawingBackend>::ErrorType>),
    #[error(transparent)]
    Image(#[from] image::ImageError),
}
