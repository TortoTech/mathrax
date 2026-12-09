use std::fmt::Write;

use ttf_parser::GlyphId;

use crate::display::{DisplayItem, DisplayList};
use crate::font::FontFace;

/// Render a `DisplayList` into a standalone SVG string using glyph outlines from `font`.
pub fn to_svg(display_list: &DisplayList, font: &FontFace<'_>) -> String {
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

    for item in &display_list.items {
        match item {
            DisplayItem::GlyphRun {
                font_id,
                font_size,
                color,
                glyphs,
            } => {
                if *font_id != font.id() {
                    continue;
                }
                let fill = color.as_deref().unwrap_or("currentColor");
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
                let fill = color.as_deref().unwrap_or("currentColor");
                let _ = writeln!(
                    svg,
                    r#"  <rect x="{x:.3}" y="{y:.3}" width="{width:.3}" height="{height:.3}" fill="{fill}"/>"#
                );
            }
            DisplayItem::Path { d, color } => {
                let fill = color.as_deref().unwrap_or("currentColor");
                let _ = writeln!(svg, r#"  <path d="{d}" fill="{fill}"/>"#);
            }
        }
    }

    svg.push_str("</svg>\n");
    svg
}
