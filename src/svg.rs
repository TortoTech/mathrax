use std::fmt::Write;

use ttf_parser::GlyphId;

use crate::display::{DisplayItem, DisplayList};
use crate::font::FontFace;

fn escape_svg_attr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let u = ch as u32;
        if !matches!(
            u,
            0x9 | 0xA | 0xD | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF
        ) {
            continue;
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

fn write_svg_items(svg: &mut String, display_list: &DisplayList, fonts: &[&FontFace<'_>]) {
    for item in &display_list.items {
        match item {
            DisplayItem::GlyphRun {
                font_id,
                font_size,
                color,
                glyphs,
            } => {
                let Some(font) = fonts.iter().copied().find(|f| f.id() == *font_id) else {
                    continue;
                };
                let fill = color
                    .as_deref()
                    .map(escape_svg_attr)
                    .unwrap_or_else(|| "currentColor".to_string());
                for g in glyphs {
                    if let Some(d) = font.outline_svg_path(GlyphId(g.glyph_id), *font_size, g.x, g.y)
                    {
                        let _ = writeln!(svg, r#"  <path d="{d}" fill="{fill}"/>"#);
                    }
                }
            }
            DisplayItem::Rect {
                x,
                y,
                width,
                height,
                color,
            } => {
                let fill = color
                    .as_deref()
                    .map(escape_svg_attr)
                    .unwrap_or_else(|| "currentColor".to_string());
                let _ = writeln!(
                    svg,
                    r#"  <rect x="{x:.3}" y="{y:.3}" width="{width:.3}" height="{height:.3}" fill="{fill}"/>"#
                );
            }
            DisplayItem::Path { d, color } => {
                let d_escaped = escape_svg_attr(d);
                let fill = color
                    .as_deref()
                    .map(escape_svg_attr)
                    .unwrap_or_else(|| "currentColor".to_string());
                let _ = writeln!(svg, r#"  <path d="{d_escaped}" fill="{fill}"/>"#);
            }
        }
    }
}

/// Render a `DisplayList` into a standalone SVG string using glyph outlines from `font`.
pub fn to_svg(display_list: &DisplayList, font: &FontFace<'_>) -> String {
    to_svg_with_fonts(display_list, &[font])
}

/// Render a `DisplayList` into a standalone SVG string using glyph outlines from `fonts`
/// (primary math font plus any fallback fonts).
pub fn to_svg_with_fonts(display_list: &DisplayList, fonts: &[&FontFace<'_>]) -> String {
    let pad = 1.0_f32;
    let min_x = display_list.ink_bounds.min_x.min(0.0) - pad;
    let min_y = display_list
        .ink_bounds
        .min_y
        .min(-display_list.metrics.ascent)
        - pad;
    let max_x = display_list
        .ink_bounds
        .max_x
        .max(display_list.metrics.advance_width)
        + pad;
    let max_y = display_list
        .ink_bounds
        .max_y
        .max(display_list.metrics.descent)
        + pad;
    let width = (max_x - min_x).max(1.0);
    let height = (max_y - min_y).max(1.0);

    let mut svg = String::with_capacity(1024);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width:.2}" height="{height:.2}" viewBox="{min_x:.2} {min_y:.2} {width:.2} {height:.2}">"#
    );
    write_svg_items(&mut svg, display_list, fonts);
    svg.push_str("</svg>\n");
    svg
}

/// Render a `DisplayList` into an inner SVG fragment (no `<svg>` wrapper) in MathRax's
/// baseline-oriented coordinate system (`y = 0` is baseline, top is `-ascent`, bottom is `+descent`).
pub fn to_svg_fragment(display_list: &DisplayList, font: &FontFace<'_>) -> String {
    to_svg_fragment_with_fonts(display_list, &[font])
}

/// Render a `DisplayList` into an inner SVG fragment using glyph outlines from `fonts`
/// (primary math font plus any fallback fonts).
pub fn to_svg_fragment_with_fonts(display_list: &DisplayList, fonts: &[&FontFace<'_>]) -> String {
    let mut svg = String::with_capacity(1024);
    write_svg_items(&mut svg, display_list, fonts);
    svg
}
