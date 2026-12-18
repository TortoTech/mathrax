use ttf_parser::GlyphId;

use crate::display::{DisplayItem, DisplayList, InkBounds, Metrics, PositionedGlyph};
use crate::error::{Diagnostic, Error};
use crate::font::{AssemblyPart, FontFace, FontId};
use crate::ir::{
    AccentKind, ColumnAlign, DisplayStyle, EncloseNotation, Formula, InputKind, Length, LimitsMode,
    MathVariant, Node, OperatorForm, OperatorNode, PaddedDim, RowAlign, ScriptLevelChange,
    TableCell, TexAtomClass,
};
use crate::unicode_math::map_math_variant;

/// Options controlling formula layout.
#[derive(Debug, Clone)]
pub struct RenderOptions {
    /// Base font size in logical units (e.g. px or pt).
    pub font_size: f32,
    /// Display (block) or Inline style.
    pub display_style: DisplayStyle,
    /// Optional default foreground color (CSS color string, e.g. `"#000"`).
    pub color: Option<String>,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            font_size: 16.0,
            display_style: DisplayStyle::Inline,
            color: None,
        }
    }
}

#[derive(Clone)]
struct LayoutContext<'a> {
    base_font_size: f32,
    font_size: f32,
    display_style: DisplayStyle,
    script_level: u8,
    cramped: bool,
    variant: Option<MathVariant>,
    color: Option<String>,
    input_kind: InputKind,
    suppress_op_spacing: bool,
    fallbacks: &'a [&'a FontFace<'a>],
}

impl<'a> LayoutContext<'a> {
    fn scale_for_level(font: &FontFace<'_>, level: u8) -> f32 {
        match level {
            0 => 1.0,
            1 => font.constants().script_scale_down,
            _ => font.constants().script_script_scale_down,
        }
    }

    fn with_script_level(&self, font: &FontFace<'_>, level: u8, cramped: bool) -> Self {
        let new_level = level.min(16);
        let old_scale = Self::scale_for_level(font, self.script_level);
        let new_scale = Self::scale_for_level(font, new_level);
        let ratio = if old_scale > 0.0 {
            new_scale / old_scale
        } else {
            1.0
        };
        Self {
            base_font_size: self.base_font_size,
            font_size: self.font_size * ratio,
            display_style: DisplayStyle::Inline,
            script_level: new_level,
            cramped,
            variant: self.variant,
            color: self.color.clone(),
            input_kind: self.input_kind,
            suppress_op_spacing: false,
            fallbacks: self.fallbacks,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn with_style(
        &self,
        font: &FontFace<'_>,
        display_style: Option<DisplayStyle>,
        variant: Option<MathVariant>,
        color: Option<&str>,
        font_size: Option<Length>,
        script_level: Option<ScriptLevelChange>,
        diags: Option<&mut Vec<Diagnostic>>,
        span: Option<crate::error::Span>,
    ) -> Self {
        let mut next = Self {
            display_style: display_style.unwrap_or(self.display_style),
            variant: variant.or(self.variant),
            color: color.map(str::to_string).or_else(|| self.color.clone()),
            ..self.clone()
        };
        if let Some(sl) = script_level {
            let new_level = match sl {
                ScriptLevelChange::Absolute(v) => v.min(16),
                ScriptLevelChange::Delta(d) => {
                    (next.script_level as i16 + d as i16).clamp(0, 16) as u8
                }
            };
            let old_scale = Self::scale_for_level(font, next.script_level);
            let new_scale = Self::scale_for_level(font, new_level);
            let ratio = if old_scale > 0.0 {
                new_scale / old_scale
            } else {
                1.0
            };
            next.script_level = new_level;
            next.font_size *= ratio;
        }
        if let Some(fs) = font_size {
            let px = fs.to_px(next.font_size);
            if px.is_finite() && px > 0.0 {
                next.font_size = px;
            } else if let Some(d) = diags {
                d.push(Diagnostic::unsupported(
                    "non-finite or non-positive <mstyle> mathsize/fontsize value",
                    span,
                ));
            }
        }
        next
    }

    fn for_fraction_part(&self, font: &FontFace<'_>, is_denominator: bool) -> Self {
        let cramped = self.cramped || is_denominator;
        let suppress = if is_denominator {
            false
        } else {
            self.suppress_op_spacing
        };
        if self.display_style == DisplayStyle::Display && self.script_level == 0 {
            Self {
                display_style: DisplayStyle::Inline,
                cramped,
                suppress_op_spacing: suppress,
                ..self.clone()
            }
        } else {
            let mut next =
                self.with_script_level(font, self.script_level.saturating_add(1), cramped);
            next.suppress_op_spacing = suppress;
            next
        }
    }

    fn for_script(&self, font: &FontFace<'_>, is_sub: bool) -> Self {
        self.with_script_level(font, self.script_level.saturating_add(1), self.cramped || is_sub)
    }

    fn cramped(&self) -> Self {
        Self {
            cramped: true,
            ..self.clone()
        }
    }
}

#[derive(Debug, Clone)]
enum BoxItem {
    Glyph {
        font_id: Option<FontId>,
        glyph_id: GlyphId,
        font_size: f32,
        x: f32,
        y: f32,
        color: Option<String>,
    },
    Rect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        color: Option<String>,
    },
    /// Pure background rectangle (does not represent structural rules like overline/fraction bar).
    BgRect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        color: Option<String>,
    },
    DiagonalLine {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        thickness: f32,
        color: Option<String>,
    },
    WavyLine {
        x: f32,
        y: f32,
        width: f32,
        amp: f32,
        half_period: f32,
        thickness: f32,
        color: Option<String>,
    },
    SubBox {
        x: f32,
        y: f32,
        inner: LayoutBox,
    },
}

#[derive(Debug, Clone, Default)]
struct LayoutBox {
    width: f32,
    ascent: f32,
    descent: f32,
    italic_correction: f32,
    items: Vec<BoxItem>,
}

impl LayoutBox {
    fn empty() -> Self {
        Self::default()
    }

    fn push_box(&mut self, x: f32, y: f32, inner: LayoutBox) {
        self.ascent = self.ascent.max(inner.ascent - y);
        self.descent = self.descent.max(inner.descent + y);
        self.width = self.width.max(x + inner.width);
        self.items.push(BoxItem::SubBox { x, y, inner });
    }

    fn push_rect(&mut self, x: f32, y: f32, width: f32, height: f32, color: Option<String>) {
        self.ascent = self.ascent.max(-y);
        self.descent = self.descent.max(y + height);
        self.width = self.width.max(x + width);
        self.items.push(BoxItem::Rect {
            x,
            y,
            width,
            height,
            color,
        });
    }
}

/// Lay out a parsed `Formula` with the given OpenType `MATH` font and options.
pub fn layout(
    formula: &Formula,
    font: &FontFace<'_>,
    options: &RenderOptions,
) -> Result<DisplayList, Error> {
    layout_with_fallbacks(formula, font, &[], options)
}

/// Lay out a parsed `Formula` with a primary OpenType `MATH` font and optional fallback fonts
/// (e.g. text/CJK fonts loaded via `FontFace::from_text_slice`) for missing glyphs.
pub fn layout_with_fallbacks(
    formula: &Formula,
    font: &FontFace<'_>,
    fallbacks: &[&FontFace<'_>],
    options: &RenderOptions,
) -> Result<DisplayList, Error> {
    let ctx = LayoutContext {
        base_font_size: options.font_size.max(1.0),
        font_size: options.font_size.max(1.0),
        display_style: options.display_style,
        script_level: 0,
        cramped: false,
        variant: None,
        color: options.color.clone(),
        input_kind: formula.input_kind,
        suppress_op_spacing: false,
        fallbacks,
    };

    let mut diagnostics = formula.diagnostics.clone();
    let root_box = layout_node(&formula.root, font, &ctx, &mut diagnostics);

    let mut items = Vec::new();
    let mut ink = InkBounds::empty();
    flatten_box(&root_box, 0.0, 0.0, font, fallbacks, &mut items, &mut ink)?;

    let metrics = Metrics {
        advance_width: root_box.width,
        ascent: root_box.ascent,
        descent: root_box.descent,
    };
    let ink_bounds = ink.normalized();
    validate_finite_layout(&metrics, &ink_bounds, &items)?;

    Ok(DisplayList {
        metrics,
        ink_bounds,
        items,
        diagnostics,
    })
}

fn validate_finite_layout(
    metrics: &Metrics,
    ink: &InkBounds,
    items: &[DisplayItem],
) -> Result<(), Error> {
    let min_x = ink.min_x.min(0.0);
    let min_y = ink.min_y.min(-metrics.ascent);
    let max_x = ink.max_x.max(metrics.advance_width);
    let max_y = ink.max_y.max(metrics.descent);
    let span_ok = metrics.advance_width.is_finite()
        && metrics.ascent.is_finite()
        && metrics.descent.is_finite()
        && (metrics.ascent + metrics.descent).is_finite()
        && min_x.is_finite()
        && min_y.is_finite()
        && max_x.is_finite()
        && max_y.is_finite()
        && (max_x - min_x).is_finite()
        && (max_y - min_y).is_finite();
    if !span_ok {
        return Err(Error::ResourceLimitExceeded(
            "layout dimensions overflow finite range".to_string(),
        ));
    }
    for item in items {
        let ok = match item {
            DisplayItem::GlyphRun {
                font_size, glyphs, ..
            } => {
                font_size.is_finite()
                    && glyphs.iter().all(|g| g.x.is_finite() && g.y.is_finite())
            }
            DisplayItem::Rect {
                x,
                y,
                width,
                height,
                ..
            } => x.is_finite() && y.is_finite() && width.is_finite() && height.is_finite(),
            DisplayItem::Path { d, .. } => !d.contains("NaN") && !d.contains("inf"),
        };
        if !ok {
            return Err(Error::ResourceLimitExceeded(
                "layout coordinates overflow finite range".to_string(),
            ));
        }
    }
    Ok(())
}

fn flatten_box(
    b: &LayoutBox,
    ox: f32,
    oy: f32,
    font: &FontFace<'_>,
    fallbacks: &[&FontFace<'_>],
    out: &mut Vec<DisplayItem>,
    ink: &mut InkBounds,
) -> Result<(), Error> {
    for item in &b.items {
        match item {
            BoxItem::Glyph {
                font_id: item_font_id,
                glyph_id,
                font_size,
                x,
                y,
                color,
            } => {
                let gx = ox + x;
                let gy = oy + y;
                let resolved_font = item_font_id
                    .and_then(|id| fallbacks.iter().copied().find(|f| f.id() == id))
                    .unwrap_or(font);
                let resolved_font_id = resolved_font.id();
                let m = resolved_font.glyph_metrics(*glyph_id, *font_size);
                ink.include_rect(gx + m.x_min, gy - m.ascent, gx + m.x_max, gy + m.descent);

                let pg = PositionedGlyph {
                    glyph_id: glyph_id.0,
                    x: gx,
                    y: gy,
                };
                if let Some(DisplayItem::GlyphRun {
                    font_id,
                    font_size: run_size,
                    color: run_color,
                    glyphs,
                }) = out.last_mut()
                {
                    if *font_id == resolved_font_id
                        && (*run_size - *font_size).abs() < 1e-4
                        && *run_color == *color
                    {
                        glyphs.push(pg);
                        continue;
                    }
                }
                out.push(DisplayItem::GlyphRun {
                    font_id: resolved_font_id,
                    font_size: *font_size,
                    color: color.clone(),
                    glyphs: vec![pg],
                });
            }
            BoxItem::Rect {
                x,
                y,
                width,
                height,
                color,
            }
            | BoxItem::BgRect {
                x,
                y,
                width,
                height,
                color,
            } => {
                let rx = ox + x;
                let ry = oy + y;
                ink.include_rect(rx, ry, rx + width, ry + height);
                out.push(DisplayItem::Rect {
                    x: rx,
                    y: ry,
                    width: *width,
                    height: *height,
                    color: color.clone(),
                });
            }
            BoxItem::DiagonalLine {
                x1,
                y1,
                x2,
                y2,
                thickness,
                color,
            } => {
                let ax = ox + x1;
                let ay = oy + y1;
                let bx = ox + x2;
                let by = oy + y2;
                let dx = bx - ax;
                let dy = by - ay;
                let len = dx.hypot(dy).max(1e-4);
                let nx = -dy / len * (thickness * 0.5);
                let ny = dx / len * (thickness * 0.5);
                let pts = [
                    ax + nx,
                    ay + ny,
                    bx + nx,
                    by + ny,
                    bx - nx,
                    by - ny,
                    ax - nx,
                    ay - ny,
                ];
                if !pts.iter().all(|v| v.is_finite()) {
                    return Err(Error::ResourceLimitExceeded(
                        "diagonal line coordinates overflow finite range".to_string(),
                    ));
                }
                let d = format!(
                    "M{:.3} {:.3}L{:.3} {:.3}L{:.3} {:.3}L{:.3} {:.3}Z",
                    pts[0], pts[1], pts[2], pts[3], pts[4], pts[5], pts[6], pts[7]
                );
                ink.include_rect(
                    ax.min(bx) - thickness * 0.5,
                    ay.min(by) - thickness * 0.5,
                    ax.max(bx) + thickness * 0.5,
                    ay.max(by) + thickness * 0.5,
                );
                out.push(DisplayItem::Path {
                    d,
                    color: color.clone(),
                });
            }
            BoxItem::WavyLine {
                x,
                y,
                width,
                amp,
                half_period,
                thickness,
                color,
            } => {
                const MAX_WAVY_SEGMENTS: usize = 512;
                if !width.is_finite()
                    || !half_period.is_finite()
                    || !amp.is_finite()
                    || !thickness.is_finite()
                    || *width <= 0.0
                    || *half_period <= 0.0
                {
                    return Err(Error::ResourceLimitExceeded(
                        "invalid wavy line geometry".into(),
                    ));
                }
                let raw_segments = (width / half_period).round().max(2.0);
                if !raw_segments.is_finite() || raw_segments > MAX_WAVY_SEGMENTS as f32 {
                    return Err(Error::ResourceLimitExceeded(format!(
                        "wavy line requires {} segments (limit {})",
                        raw_segments, MAX_WAVY_SEGMENTS
                    )));
                }
                let segments = raw_segments as usize;
                let start_x = ox + x;
                let center_y = oy + y;
                let half_t = thickness * 0.5;
                let step = width / segments as f32;
                let mut d = String::new();
                use std::fmt::Write;
                let _ = write!(d, "M{:.3} {:.3}", start_x, center_y - half_t);
                for i in 0..segments {
                    let x0 = start_x + i as f32 * step;
                    let x1 = start_x + (i + 1) as f32 * step;
                    let xm = (x0 + x1) * 0.5;
                    let cy = if i % 2 == 0 {
                        center_y - amp - half_t
                    } else {
                        center_y + amp - half_t
                    };
                    let _ = write!(d, "Q{:.3} {:.3} {:.3} {:.3}", xm, cy, x1, center_y - half_t);
                }
                let _ = write!(d, "L{:.3} {:.3}", start_x + width, center_y + half_t);
                for i in (0..segments).rev() {
                    let x0 = start_x + i as f32 * step;
                    let x1 = start_x + (i + 1) as f32 * step;
                    let xm = (x0 + x1) * 0.5;
                    let cy = if i % 2 == 0 {
                        center_y - amp + half_t
                    } else {
                        center_y + amp + half_t
                    };
                    let _ = write!(d, "Q{:.3} {:.3} {:.3} {:.3}", xm, cy, x0, center_y + half_t);
                }
                d.push('Z');
                ink.include_rect(
                    start_x,
                    center_y - amp - half_t,
                    start_x + width,
                    center_y + amp + half_t,
                );
                out.push(DisplayItem::Path {
                    d,
                    color: color.clone(),
                });
            }
            BoxItem::SubBox { x, y, inner } => {
                flatten_box(inner, ox + x, oy + y, font, fallbacks, out, ink)?;
            }
        }
    }
    Ok(())
}

fn layout_node(
    node: &Node,
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    layout_node_with_target(node, font, ctx, diags, None)
}

fn layout_node_with_target(
    node: &Node,
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
    inline_target: Option<f32>,
) -> LayoutBox {
    match node {
        Node::Row(children) => layout_row(children, font, ctx, diags),
        Node::Ident { text, variant, .. } => {
            let effective_variant = variant.or(ctx.variant).unwrap_or_else(|| {
                if text.chars().count() == 1 {
                    MathVariant::Italic
                } else {
                    MathVariant::Normal
                }
            });
            layout_text(text, Some(effective_variant), font, ctx, diags)
        }
        Node::Number { text, .. } => layout_text(text, ctx.variant, font, ctx, diags),
        Node::Text { text, .. } => layout_text(text, Some(MathVariant::Normal), font, ctx, diags),
        Node::Operator(op) => {
            if let Some(width) = inline_target {
                if let Some(ch) = op.text.chars().next() {
                    return layout_horizontal_stretchy(ch, width, font, ctx, diags);
                }
            }
            layout_operator(op, None, font, ctx, diags)
        }
        Node::Fraction {
            num,
            den,
            line_thickness_em,
            ..
        } => layout_fraction(num, den, *line_thickness_em, font, ctx, diags),
        Node::Radical {
            radicand, index, ..
        } => layout_radical(radicand, index.as_deref(), font, ctx, diags),
        Node::Scripts {
            base,
            sub,
            sup,
            limits,
            accent,
            accentunder,
            ..
        } => layout_scripts(
            base,
            sub.as_deref(),
            sup.as_deref(),
            *limits,
            *accent,
            *accentunder,
            font,
            ctx,
            diags,
        ),
        Node::Fenced {
            open,
            close,
            open_paint,
            close_paint,
            content,
            ..
        } => layout_fenced(
            open.as_deref(),
            close.as_deref(),
            open_paint,
            close_paint,
            content,
            font,
            ctx,
            diags,
        ),
        Node::Table {
            rows,
            col_aligns,
            row_col_aligns,
            row_aligns,
            row_backgrounds,
            hlines,
            is_aligned,
            display_cells,
            ..
        } => layout_table(
            rows,
            col_aligns,
            row_col_aligns,
            row_aligns,
            row_backgrounds,
            hlines,
            *is_aligned,
            *display_cells,
            font,
            ctx,
            diags,
        ),
        Node::Space {
            width,
            height,
            depth,
            ..
        } => LayoutBox {
            width: width.to_px(ctx.font_size),
            ascent: height.to_px(ctx.font_size).max(0.0),
            descent: depth.to_px(ctx.font_size).max(0.0),
            ..LayoutBox::empty()
        },
        Node::Phantom { content, .. } => {
            let inner = layout_node(content, font, ctx, diags);
            LayoutBox {
                width: inner.width,
                ascent: inner.ascent,
                descent: inner.descent,
                italic_correction: inner.italic_correction,
                items: Vec::new(),
            }
        }
        Node::Styled {
            content,
            display_style,
            variant,
            color,
            font_size,
            script_level,
            span,
            ..
        } => {
            let next = ctx.with_style(
                font,
                *display_style,
                *variant,
                color.as_deref(),
                *font_size,
                *script_level,
                Some(diags),
                *span,
            );
            layout_node_with_target(content, font, &next, diags, inline_target)
        }
        Node::Background { content, color, .. } => {
            let inner = layout_node_with_target(content, font, ctx, diags, inline_target);
            let ic = inner.italic_correction;
            let h = inner.ascent + inner.descent;
            let mut out = LayoutBox::empty();
            if inner.width > 0.0 && h > 0.0 {
                out.items.push(BoxItem::BgRect {
                    x: 0.0,
                    y: -inner.ascent,
                    width: inner.width,
                    height: h,
                    color: Some(color.clone()),
                });
            }
            out.push_box(0.0, 0.0, inner);
            out.italic_correction = ic;
            out
        }
        Node::Accent {
            base,
            kind,
            stretchy,
            paint,
            ..
        } => layout_accent(base, kind, *stretchy, paint, font, ctx, diags),
        Node::StretchyOp {
            op,
            over,
            under,
            accent,
            accentunder,
            paint,
            ..
        } => layout_stretchy_op(
            op,
            over.as_deref(),
            under.as_deref(),
            *accent,
            *accentunder,
            paint,
            font,
            ctx,
            diags,
        ),
        Node::Enclose {
            content,
            notations,
            ..
        } => layout_enclose(content, notations, font, ctx, diags),
        Node::Padded {
            content,
            width,
            height,
            depth,
            lspace,
            voffset,
            ..
        } => layout_padded(
            content,
            *width,
            *height,
            *depth,
            *lspace,
            *voffset,
            font,
            ctx,
            diags,
        ),
        Node::Multiscripts {
            base,
            postscripts,
            prescripts,
            ..
        } => layout_multiscripts(base, postscripts, prescripts, font, ctx, diags),
    }
}

fn layout_text(
    text: &str,
    variant: Option<MathVariant>,
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    let mut b = LayoutBox::empty();
    let mut cursor_x = 0.0_f32;
    let mut last_ic = 0.0_f32;
    for ch in text.chars() {
        let mapped = match variant {
            Some(v) => map_math_variant(ch, v),
            None => ch,
        };
        let resolved = font
            .glyph_index(mapped)
            .or_else(|| font.glyph_index(ch))
            .map(|gid| (None, font, gid))
            .or_else(|| {
                ctx.fallbacks.iter().copied().find_map(|fb| {
                    fb.glyph_index(mapped)
                        .or_else(|| fb.glyph_index(ch))
                        .map(|gid| (Some(fb.id()), fb, gid))
                })
            });
        let Some((fb_id, resolved_font, gid)) = resolved else {
            diags.push(Diagnostic::unsupported(
                format!("missing glyph for U+{:04X} '{ch}'", ch as u32),
                None,
            ));
            cursor_x += ctx.font_size * 0.5;
            last_ic = 0.0;
            continue;
        };
        let m = resolved_font.glyph_metrics(gid, ctx.font_size);
        b.ascent = b.ascent.max(m.ascent);
        b.descent = b.descent.max(m.descent);
        b.items.push(BoxItem::Glyph {
            font_id: fb_id,
            glyph_id: gid,
            font_size: ctx.font_size,
            x: cursor_x,
            y: 0.0,
            color: ctx.color.clone(),
        });
        cursor_x += m.advance;
        last_ic = m.italic_correction;
    }
    b.width = cursor_x;
    b.italic_correction = last_ic;
    b
}

/// MathML operator dictionary entry (in `em` units).
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
struct OpDictEntry {
    lspace: f32,
    rspace: f32,
    stretchy: bool,
    largeop: bool,
    movablelimits: bool,
}

fn mathml_op_dict(text: &str, form: OperatorForm) -> OpDictEntry {
    let thin = 3.0 / 18.0;
    let med = 4.0 / 18.0;
    let thick = 5.0 / 18.0;
    match (text, form) {
        (text, _) if crate::ir::is_horizontal_arrow(text) => OpDictEntry {
            lspace: thick,
            rspace: thick,
            stretchy: true,
            largeop: false,
            movablelimits: false,
        },
        ("+" | "-" | "\u{2212}" | "\u{00B1}", OperatorForm::Prefix) => OpDictEntry {
            lspace: 0.0,
            rspace: 0.0,
            stretchy: false,
            largeop: false,
            movablelimits: false,
        },
        ("+" | "-" | "\u{2212}" | "\u{00B1}" | "\u{00D7}" | "\u{00B7}", _) => OpDictEntry {
            lspace: med,
            rspace: med,
            stretchy: false,
            largeop: false,
            movablelimits: false,
        },
        ("=" | "<" | ">" | "\u{2264}" | "\u{2265}" | "\u{2260}" | "\u{2248}", _) => {
            OpDictEntry {
                lspace: thick,
                rspace: thick,
                stretchy: false,
                largeop: false,
                movablelimits: false,
            }
        }
        ("\u{2211}" | "\u{220F}", _) => OpDictEntry {
            lspace: 0.0,
            rspace: thin,
            stretchy: false,
            largeop: true,
            movablelimits: true,
        },
        ("\u{222B}", _) => OpDictEntry {
            lspace: 0.0,
            rspace: thin,
            stretchy: false,
            largeop: true,
            movablelimits: false,
        },
        ("(" | "[" | "{" | "\u{2308}" | "\u{230A}" | "\u{27E8}", _) => OpDictEntry {
            lspace: 0.0,
            rspace: 0.0,
            stretchy: true,
            largeop: false,
            movablelimits: false,
        },
        (")" | "]" | "}" | "\u{2309}" | "\u{230B}" | "\u{27E9}" | "|", _) => OpDictEntry {
            lspace: 0.0,
            rspace: 0.0,
            stretchy: true,
            largeop: false,
            movablelimits: false,
        },
        ("," | ";", _) => OpDictEntry {
            lspace: 0.0,
            rspace: thin,
            stretchy: false,
            largeop: false,
            movablelimits: false,
        },
        _ => OpDictEntry {
            lspace: 0.0,
            rspace: 0.0,
            stretchy: false,
            largeop: false,
            movablelimits: false,
        },
    }
}

fn node_tex_class(node: &Node) -> TexAtomClass {
    match node {
        Node::Operator(op) => op.tex_class.unwrap_or_else(|| match op.text.as_str() {
            "+" | "-" | "\u{2212}" | "\u{00B1}" | "\u{00D7}" | "\u{00B7}" => TexAtomClass::Bin,
            "=" | "<" | ">" | "\u{2264}" | "\u{2265}" | "\u{2260}" | "\u{2248}" | "\u{2192}" => {
                TexAtomClass::Rel
            }
            "\u{2211}" | "\u{220F}" | "\u{222B}" => TexAtomClass::Op,
            "(" | "[" | "{" => TexAtomClass::Open,
            ")" | "]" | "}" => TexAtomClass::Close,
            "," | ";" => TexAtomClass::Punct,
            _ => TexAtomClass::Ord,
        }),
        Node::Scripts { base, .. } => node_tex_class(base),
        Node::Styled {
            tex_class: Some(tc),
            ..
        } => *tc,
        Node::Styled { content, .. } => node_tex_class(content),
        Node::Background { content, .. } => node_tex_class(content),
        Node::Fenced { .. } => TexAtomClass::Inner,
        Node::StretchyOp { .. } => TexAtomClass::Rel,
        _ => TexAtomClass::Ord,
    }
}

fn tex_inter_atom_space(left: TexAtomClass, right: TexAtomClass, script_level: u8) -> f32 {
    let thin = 3.0 / 18.0;
    let med = if script_level == 0 { 4.0 / 18.0 } else { 0.0 };
    let thick = if script_level == 0 { 5.0 / 18.0 } else { 0.0 };
    use TexAtomClass::*;
    match (left, right) {
        (Ord, Op) | (Op, Ord) | (Op, Op) | (Close, Op) | (Inner, Op) => thin,
        (Ord, Bin) | (Bin, Ord) | (Bin, Op) | (Bin, Open) | (Bin, Inner) | (Close, Bin)
        | (Inner, Bin) => med,
        (Ord, Rel) | (Rel, Ord) | (Rel, Op) | (Rel, Open) | (Rel, Inner) | (Close, Rel)
        | (Inner, Rel) => thick,
        (Punct, Ord) | (Punct, Op) | (Punct, Rel) | (Punct, Open) | (Punct, Close)
        | (Punct, Punct) | (Punct, Inner) => thin,
        (Inner, Ord) | (Inner, Open) | (Inner, Punct) | (Inner, Inner) => thin,
        _ => 0.0,
    }
}

fn layout_row(
    children: &[Node],
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    if children.is_empty() {
        return LayoutBox::empty();
    }

    match ctx.input_kind {
        InputKind::MathMl | InputKind::Programmatic => layout_row_mathml(children, font, ctx, diags),
        InputKind::Latex => layout_row_tex(children, font, ctx, diags),
    }
}

fn is_invisible_operator(text: &str) -> bool {
    matches!(
        text,
        "\u{2061}" | "\u{2062}" | "\u{2063}" | "\u{2064}"
    )
}

fn is_space_like(node: &Node) -> bool {
    match node {
        // Per MathML Core: <mspace> and all <mtext> are space-like; <mphantom> depends on its content.
        Node::Space { .. } | Node::Text { .. } => true,
        Node::Phantom { content, .. } => is_space_like(content),
        Node::Padded { content, .. } => is_space_like(content),
        Node::Styled { content, .. } => is_space_like(content),
        Node::Background { content, .. } => is_space_like(content),
        Node::Row(children) => children.iter().all(is_space_like),
        _ => false,
    }
}

fn embellished_operator_with_ctx<'a, 'f>(
    node: &'a Node,
    font: &FontFace<'_>,
    ctx: &LayoutContext<'f>,
) -> Option<(&'a OperatorNode, LayoutContext<'f>)> {
    match node {
        Node::Operator(op) => Some((op, ctx.clone())),
        Node::StretchyOp { op, .. } => Some((op, ctx.clone())),
        Node::Accent { base, .. } => embellished_operator_with_ctx(base, font, ctx),
        Node::Scripts { base, .. } => embellished_operator_with_ctx(base, font, ctx),
        Node::Fraction { num, .. } => {
            let num_ctx = ctx.for_fraction_part(font, false);
            embellished_operator_with_ctx(num, font, &num_ctx)
        }
        Node::Phantom { content, .. } => embellished_operator_with_ctx(content, font, ctx),
        Node::Padded { content, .. } => embellished_operator_with_ctx(content, font, ctx),
        Node::Background { content, .. } => embellished_operator_with_ctx(content, font, ctx),
        Node::Multiscripts { base, .. } => embellished_operator_with_ctx(base, font, ctx),
        Node::Styled {
            content,
            display_style,
            variant,
            color,
            font_size,
            script_level,
            ..
        } => {
            let next = ctx.with_style(
                font,
                *display_style,
                *variant,
                color.as_deref(),
                *font_size,
                *script_level,
                None,
                None,
            );
            embellished_operator_with_ctx(content, font, &next)
        }
        Node::Row(children) => {
            let mut non_space = children.iter().filter(|c| !is_space_like(c));
            let first = non_space.next()?;
            if non_space.next().is_some() {
                return None;
            }
            embellished_operator_with_ctx(first, font, ctx)
        }
        _ => None,
    }
}

fn layout_row_mathml(
    children: &[Node],
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    let mut row = LayoutBox::empty();
    let mut cursor_x = 0.0_f32;

    let non_space_indices: Vec<usize> = children
        .iter()
        .enumerate()
        .filter_map(|(i, c)| (!is_space_like(c)).then_some(i))
        .collect();
    let first_non_space = non_space_indices.first().copied();
    let last_non_space = non_space_indices.last().copied();
    let non_space_count = non_space_indices.len();

    // Only a single-non-space-like row is part of an embellished-operator wrapper chain.
    let suppress_here = ctx.suppress_op_spacing && non_space_count <= 1;

    for (i, child) in children.iter().enumerate() {
        let inferred_form = if non_space_count <= 1 {
            OperatorForm::Infix
        } else if Some(i) == first_non_space {
            OperatorForm::Prefix
        } else if Some(i) == last_non_space {
            OperatorForm::Postfix
        } else {
            OperatorForm::Infix
        };

        let (lspace, rspace, b) = if !suppress_here {
            if let Some((op, core_ctx)) = embellished_operator_with_ctx(child, font, ctx) {
                let form = op.form.unwrap_or(inferred_form);
                let dict = mathml_op_dict(&op.text, form);
                let ls = op.lspace_em.unwrap_or(if core_ctx.script_level == 0 {
                    dict.lspace
                } else {
                    0.0
                });
                let rs = op.rspace_em.unwrap_or(if core_ctx.script_level == 0 {
                    dict.rspace
                } else {
                    0.0
                });
                let laid = if let Node::Operator(bare_op) = child {
                    layout_operator(bare_op, Some(form), font, ctx, diags)
                } else {
                    let inner_ctx = LayoutContext {
                        suppress_op_spacing: true,
                        ..ctx.clone()
                    };
                    layout_node(child, font, &inner_ctx, diags)
                };
                (ls * core_ctx.font_size, rs * core_ctx.font_size, laid)
            } else {
                let child_ctx = LayoutContext {
                    suppress_op_spacing: false,
                    ..ctx.clone()
                };
                (0.0, 0.0, layout_node(child, font, &child_ctx, diags))
            }
        } else {
            // Propagate suppression only along the single non-space-like embellished child.
            let child_ctx = LayoutContext {
                suppress_op_spacing: !is_space_like(child),
                ..ctx.clone()
            };
            (0.0, 0.0, layout_node(child, font, &child_ctx, diags))
        };

        cursor_x += lspace;
        let w = b.width;
        row.push_box(cursor_x, 0.0, b);
        cursor_x += w + rspace;
    }
    row.width = cursor_x;
    row
}

fn flatten_tex_row<'a, 'f>(
    nodes: &'a [Node],
    ctx: &LayoutContext<'f>,
    out: &mut Vec<(&'a Node, LayoutContext<'f>)>,
) {
    for n in nodes {
        if let Node::Styled {
            content,
            display_style: None,
            variant: None,
            color: Some(c),
            font_size: None,
            script_level: None,
            tex_class: None,
            ..
        } = n
        {
            let mut next = ctx.clone();
            next.color = Some(c.clone());
            match content.as_ref() {
                Node::Row(inner) => flatten_tex_row(inner, &next, out),
                other => flatten_tex_row(std::slice::from_ref(other), &next, out),
            }
        } else {
            out.push((n, ctx.clone()));
        }
    }
}

fn layout_row_tex(
    children: &[Node],
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    let mut flat = Vec::with_capacity(children.len());
    flatten_tex_row(children, ctx, &mut flat);

    // Resolve TeX atom classes (skipping explicit Space glue) with Bin -> Ord conversion.
    let mut classes: Vec<Option<TexAtomClass>> = flat
        .iter()
        .map(|(n, _)| match n {
            Node::Space { .. } => None,
            _ => Some(node_tex_class(n)),
        })
        .collect();
    for i in 0..classes.len() {
        if classes[i] == Some(TexAtomClass::Bin) {
            let prev_class = classes[..i].iter().rev().flatten().next().copied();
            let next_class = classes[i + 1..].iter().flatten().next().copied();
            let prev_forces_ord = match prev_class {
                None => true,
                Some(
                    TexAtomClass::Bin
                    | TexAtomClass::Op
                    | TexAtomClass::Rel
                    | TexAtomClass::Open
                    | TexAtomClass::Punct,
                ) => true,
                _ => false,
            };
            let next_forces_ord = match next_class {
                None => true,
                Some(TexAtomClass::Rel | TexAtomClass::Close | TexAtomClass::Punct) => true,
                _ => false,
            };
            if prev_forces_ord || next_forces_ord {
                classes[i] = Some(TexAtomClass::Ord);
            }
        }
    }

    let mut row = LayoutBox::empty();
    let mut cursor_x = 0.0_f32;
    let mut prev_atom: Option<TexAtomClass> = None;
    for (i, (child, child_ctx)) in flat.iter().enumerate() {
        if let Some(curr_class) = classes[i] {
            if let Some(prev_class) = prev_atom {
                let sp = tex_inter_atom_space(prev_class, curr_class, child_ctx.script_level);
                cursor_x += sp * child_ctx.font_size;
            }
            prev_atom = Some(curr_class);
        }
        let b = layout_node(child, font, child_ctx, diags);
        let w = b.width;
        row.push_box(cursor_x, 0.0, b);
        cursor_x += w;
    }
    row.width = cursor_x;
    row
}

fn layout_operator(
    op: &OperatorNode,
    form: Option<OperatorForm>,
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    if is_invisible_operator(&op.text) {
        return LayoutBox::empty();
    }
    let f = form.or(op.form).unwrap_or(OperatorForm::Infix);
    let dict = mathml_op_dict(&op.text, f);
    let is_largeop = op.largeop.unwrap_or(dict.largeop);

    // Display-style large operator (e.g. \sum, \int) uses OpenType vertical variant.
    if is_largeop && ctx.display_style == DisplayStyle::Display && ctx.script_level == 0 {
        let mut chars = op.text.chars();
        if let (Some(ch), None) = (chars.next(), chars.next()) {
            if let Some(base_gid) = font.glyph_index(ch) {
                let min_h = font.constants().display_operator_min_height;
                let variants = font.vertical_variants(base_gid);
                let chosen = variants
                    .iter()
                    .find(|(_, adv)| *adv >= min_h)
                    .or_else(|| variants.last())
                    .map(|(gid, _)| *gid)
                    .unwrap_or(base_gid);

                let m = font.glyph_metrics(chosen, ctx.font_size);
                let axis = font.constants().axis_height * ctx.font_size;
                // Center glyph vertically on math axis.
                let mid = (m.ascent - m.descent) * 0.5;
                let shift_y = mid - axis;
                let mut b = LayoutBox::empty();
                b.width = m.advance;
                b.ascent = (m.ascent - shift_y).max(0.0);
                b.descent = (m.descent + shift_y).max(0.0);
                b.italic_correction = m.italic_correction;
                b.items.push(BoxItem::Glyph {
                    font_id: None,
                    glyph_id: chosen,
                    font_size: ctx.font_size,
                    x: 0.0,
                    y: shift_y,
                    color: ctx.color.clone(),
                });
                return b;
            }
        }
    }

    layout_text(&op.text, Some(MathVariant::Normal), font, ctx, diags)
}

fn layout_fraction(
    num: &Node,
    den: &Node,
    line_thickness_em: Option<f32>,
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    let c = font.constants();
    let num_ctx = ctx.for_fraction_part(font, false);
    let den_ctx = ctx.for_fraction_part(font, true);
    let num_box = layout_node(num, font, &num_ctx, diags);
    let den_box = layout_node(den, font, &den_ctx, diags);

    let size = ctx.font_size;
    let axis = c.axis_height * size;
    let is_display = ctx.display_style == DisplayStyle::Display && ctx.script_level == 0;
    let thickness = line_thickness_em.unwrap_or(c.fraction_rule_thickness) * size;

    let (num_shift_up, den_shift_down) = if thickness > 0.0 {
        let mut u = if is_display {
            c.fraction_numerator_display_style_shift_up
        } else {
            c.fraction_numerator_shift_up
        } * size;
        let mut v = if is_display {
            c.fraction_denominator_display_style_shift_down
        } else {
            c.fraction_denominator_shift_down
        } * size;
        let num_gap = if is_display {
            c.fraction_num_display_style_gap_min
        } else {
            c.fraction_numerator_gap_min
        } * size;
        let den_gap = if is_display {
            c.fraction_denom_display_style_gap_min
        } else {
            c.fraction_denominator_gap_min
        } * size;

        let rule_top = axis + thickness * 0.5;
        let rule_bot = axis - thickness * 0.5;
        if (u - num_box.descent) - rule_top < num_gap {
            u = rule_top + num_gap + num_box.descent;
        }
        if rule_bot - (den_box.ascent - v) < den_gap {
            v = den_box.ascent + den_gap - rule_bot;
        }
        (u, v)
    } else {
        let mut u = if is_display {
            c.stack_top_display_style_shift_up
        } else {
            c.stack_top_shift_up
        } * size;
        let mut v = if is_display {
            c.stack_bottom_display_style_shift_down
        } else {
            c.stack_bottom_shift_down
        } * size;
        let gap = if is_display {
            c.stack_display_style_gap_min
        } else {
            c.stack_gap_min
        } * size;
        let actual_gap = (u - num_box.descent) - (den_box.ascent - v);
        if actual_gap < gap {
            let extra = (gap - actual_gap) * 0.5;
            u += extra;
            v += extra;
        }
        (u, v)
    };

    let content_w = num_box.width.max(den_box.width);
    let pad = 0.08 * size;
    let total_w = content_w + pad * 2.0;

    let mut out = LayoutBox::empty();
    let num_x = pad + (content_w - num_box.width) * 0.5;
    let den_x = pad + (content_w - den_box.width) * 0.5;
    out.push_box(num_x, -num_shift_up, num_box);
    out.push_box(den_x, den_shift_down, den_box);

    if thickness > 0.0 {
        let rule_y = -(axis + thickness * 0.5);
        out.push_rect(pad, rule_y, content_w, thickness, ctx.color.clone());
    }
    out.width = total_w;
    out
}

fn layout_radical(
    radicand: &Node,
    index: Option<&Node>,
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    let c = font.constants();
    let size = ctx.font_size;
    let rad_box = layout_node(radicand, font, &ctx.cramped(), diags);

    let is_display = ctx.display_style == DisplayStyle::Display && ctx.script_level == 0;
    let gap = if is_display {
        c.radical_display_style_vertical_gap
    } else {
        c.radical_vertical_gap
    } * size;
    let rule_t = c.radical_rule_thickness * size;
    let extra_asc = c.radical_extra_ascender * size;

    let min_clear_h = rad_box.ascent + rad_box.descent + gap + rule_t;
    let surd = layout_vertical_stretchy('\u{221A}', min_clear_h, font, ctx, diags);

    // Place surd so its top aligns with the vinculum top.
    let inner_h = rad_box.ascent + rad_box.descent;
    let surd_h = surd.ascent + surd.descent;
    let extra_gap = ((surd_h - rule_t - inner_h) * 0.5).max(gap);
    let vinculum_top_y = -(rad_box.ascent + extra_gap + rule_t);
    let surd_y = vinculum_top_y + surd.ascent;

    let mut out = LayoutBox::empty();
    let mut x_offset = 0.0_f32;

    if let Some(idx_node) = index {
        let idx_ctx = ctx.with_script_level(font, 2, false);
        let idx_box = layout_node(idx_node, font, &idx_ctx, diags);
        let kern_before = c.radical_kern_before_degree * size;
        let kern_after = c.radical_kern_after_degree * size;
        let total_rad_h = (rad_box.ascent + extra_gap + rule_t) + rad_box.descent;
        let raise = total_rad_h * c.radical_degree_bottom_raise_percent;
        let idx_y = rad_box.descent - raise - idx_box.descent;

        let idx_x = kern_before.max(0.0);
        let idx_w = idx_box.width;
        out.push_box(idx_x, idx_y, idx_box);
        x_offset = (idx_x + idx_w + kern_after).max(0.0);
    }

    let surd_w = surd.width;
    out.push_box(x_offset, surd_y, surd);
    let rad_x = x_offset + surd_w;
    let rad_w = rad_box.width;
    out.push_box(rad_x, 0.0, rad_box);
    out.push_rect(rad_x, vinculum_top_y, rad_w, rule_t, ctx.color.clone());
    out.ascent = out.ascent.max(-vinculum_top_y + extra_asc);
    out.width = rad_x + rad_w;
    out
}

/// MathML Core §3.4.2.2: non-stretching children determine the common
/// target. If every child stretches, first measure them at target zero.
fn layout_arrow_stack(
    children: [Option<&Node>; 3],
    accentunder: bool,
    accent: bool,
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    let base = children[0].expect("a script stack always has a base");
    let script_ctx = |accent: bool, is_sub: bool| {
        if accent {
            ctx.with_script_level(font, ctx.script_level, ctx.cramped || is_sub)
        } else {
            ctx.for_script(font, is_sub)
        }
    };
    let under_ctx = script_ctx(accentunder, true);
    let over_ctx = script_ctx(accent, false);
    let contexts = [ctx, &under_ctx, &over_ctx];
    let stretch = children.map(|node| {
        node.and_then(Node::horizontal_arrow).is_some_and(|op| {
            op.stretchy.unwrap_or_else(|| {
                mathml_op_dict(&op.text, op.form.unwrap_or(OperatorForm::Infix)).stretchy
            })
        })
    });
    let all_stretch = (0..3).all(|i| children[i].is_none() || stretch[i]);
    let mut boxes = [None, None, None];
    let mut target = 0.0_f32;
    for i in 0..3 {
        let Some(node) = children[i] else { continue };
        if !stretch[i] {
            let measured = layout_node(node, font, contexts[i], diags);
            target = target.max(measured.width);
            boxes[i] = Some(measured);
        } else if all_stretch {
            // Discard provisional diagnostics. The final pass reports them once.
            let measured =
                layout_node_with_target(node, font, contexts[i], &mut Vec::new(), Some(0.0));
            target = target.max(measured.width);
        }
    }
    for i in 0..3 {
        if stretch[i] {
            boxes[i] = children[i]
                .map(|node| layout_node_with_target(node, font, contexts[i], diags, Some(target)));
        }
    }

    let [base_box, under_box, over_box] = boxes;
    let base_box = base_box.expect("a script stack always has a base");
    let large = embellished_operator_with_ctx(base, font, ctx).is_some_and(|(op, _)| {
        op.largeop.unwrap_or_else(|| {
            mathml_op_dict(&op.text, op.form.unwrap_or(OperatorForm::Infix)).largeop
        })
    });
    let ic = if large {
        base_box.italic_correction * 0.5
    } else {
        0.0
    };
    let half = base_box.width * 0.5;
    let mut left = half;
    let mut right = half;
    for (child, offset) in [(&under_box, -ic), (&over_box, ic)] {
        if let Some(b) = child {
            left = left.max(b.width * 0.5 - offset);
            right = right.max(b.width * 0.5 + offset);
        }
    }
    let c = font.constants();
    let size = ctx.font_size;
    let mut out = LayoutBox::empty();
    let ascent = base_box.ascent;
    let descent = base_box.descent;
    out.push_box(left - half, 0.0, base_box);
    if let Some(ob) = over_box {
        let shift = if large {
            (c.upper_limit_baseline_rise_min * size).max(c.upper_limit_gap_min * size + ob.descent)
        } else if stretch[0] {
            (c.stretch_stack_top_shift_up * size)
                .max(c.stretch_stack_gap_below_min * size + ob.descent)
        } else {
            let gap = if accent {
                (c.accent_base_height * size - ascent).max(0.0)
            } else {
                c.overbar_vertical_gap * size
            };
            gap + ob.descent
        };
        out.push_box(left + ic - ob.width * 0.5, -(ascent + shift), ob);
        if !large && !stretch[0] {
            out.ascent += c.overbar_extra_ascender * size;
        }
    }
    if let Some(ub) = under_box {
        let shift = if large {
            (c.lower_limit_baseline_drop_min * size).max(c.lower_limit_gap_min * size + ub.ascent)
        } else if stretch[0] {
            (c.stretch_stack_bottom_shift_down * size)
                .max(c.stretch_stack_gap_above_min * size + ub.ascent)
        } else {
            let gap = if accentunder {
                0.0
            } else {
                c.underbar_vertical_gap * size
            };
            gap + ub.ascent
        };
        out.push_box(left - ic - ub.width * 0.5, descent + shift, ub);
        if !large && !stretch[0] {
            out.descent += c.underbar_extra_descender * size;
        }
    }
    out.width = left + right;
    out
}

fn layout_scripts(
    base: &Node,
    sub: Option<&Node>,
    sup: Option<&Node>,
    limits: LimitsMode,
    accent: bool,
    accentunder: bool,
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    let use_above_below = match limits {
        LimitsMode::AboveBelow => true,
        LimitsMode::Side => false,
        LimitsMode::Movable => ctx.display_style == DisplayStyle::Display && ctx.script_level == 0,
    };

    if use_above_below && ctx.input_kind == InputKind::MathMl {
        let children = [Some(base), sub, sup];
        if children
            .iter()
            .flatten()
            .any(|n| n.horizontal_arrow().is_some())
        {
            return layout_arrow_stack(children, accentunder, accent, font, ctx, diags);
        }
    }
    let base_box = layout_node(base, font, ctx, diags);
    let c = font.constants();
    let size = ctx.font_size;

    if use_above_below {
        let sup_ctx = if accent {
            ctx.cramped()
        } else {
            ctx.for_script(font, false)
        };
        let sub_ctx = if accentunder {
            ctx.cramped()
        } else {
            ctx.for_script(font, true)
        };
        let sup_box = sup.map(|n| layout_node(n, font, &sup_ctx, diags));
        let sub_box = sub.map(|n| layout_node(n, font, &sub_ctx, diags));

        let max_w = base_box
            .width
            .max(sup_box.as_ref().map_or(0.0, |b| b.width))
            .max(sub_box.as_ref().map_or(0.0, |b| b.width));
        let ic_half = base_box.italic_correction * 0.5;

        let mut out = LayoutBox::empty();
        let base_x = (max_w - base_box.width) * 0.5;
        let base_asc = base_box.ascent;
        let base_desc = base_box.descent;
        out.push_box(base_x, 0.0, base_box);

        if let Some(sb) = sup_box {
            let rise = (c.upper_limit_gap_min * size + sb.descent)
                .max(c.upper_limit_baseline_rise_min * size);
            let y = -(base_asc + rise);
            let x = (max_w - sb.width) * 0.5 + ic_half;
            out.push_box(x, y, sb);
        }
        if let Some(sb) = sub_box {
            let drop = (c.lower_limit_gap_min * size + sb.ascent)
                .max(c.lower_limit_baseline_drop_min * size);
            let y = base_desc + drop;
            let x = ((max_w - sb.width) * 0.5 - ic_half).max(0.0);
            out.push_box(x, y, sb);
        }
        out.width = out.width.max(max_w);
        return out;
    }

    // Side scripts (OpenType MATH rules).
    let sup_box = sup.map(|n| layout_node(n, font, &ctx.for_script(font, false), diags));
    let sub_box = sub.map(|n| layout_node(n, font, &ctx.for_script(font, true), diags));

    let base_w = base_box.width;
    let base_asc = base_box.ascent;
    let base_desc = base_box.descent;
    let ic = base_box.italic_correction;

    let mut sup_shift = if sup_box.is_some() {
        let min_shift = if ctx.cramped {
            c.superscript_shift_up_cramped
        } else {
            c.superscript_shift_up
        } * size;
        let from_base = base_asc - c.superscript_baseline_drop_max * size;
        let sb_desc = sup_box.as_ref().map_or(0.0, |b| b.descent);
        let from_min = c.superscript_bottom_min * size + sb_desc;
        min_shift.max(from_base).max(from_min)
    } else {
        0.0
    };

    let mut sub_shift = if sub_box.is_some() {
        let min_shift = c.subscript_shift_down * size;
        let from_base = base_desc + c.subscript_baseline_drop_min * size;
        let sb_asc = sub_box.as_ref().map_or(0.0, |b| b.ascent);
        let from_max = sb_asc - c.subscript_top_max * size;
        min_shift.max(from_base).max(from_max)
    } else {
        0.0
    };

    if let (Some(sup_b), Some(sub_b)) = (&sup_box, &sub_box) {
        let gap = (sup_shift - sup_b.descent) - (sub_b.ascent - sub_shift);
        let min_gap = c.sub_superscript_gap_min * size;
        if gap < min_gap {
            let needed = min_gap - gap;
            let max_sup_bot = c.superscript_bottom_max_with_subscript * size;
            let sup_bot = sup_shift - sup_b.descent;
            let can_raise = (max_sup_bot - sup_bot).max(0.0);
            let raise = needed.min(can_raise);
            sup_shift += raise;
            sub_shift += needed - raise;
        }
    }

    let mut out = LayoutBox::empty();
    out.push_box(0.0, 0.0, base_box);
    let mut max_right = base_w;
    if let Some(sb) = sup_box {
        let x = base_w + ic;
        max_right = max_right.max(x + sb.width);
        out.push_box(x, -sup_shift, sb);
    }
    if let Some(sb) = sub_box {
        let x = base_w;
        max_right = max_right.max(x + sb.width);
        out.push_box(x, sub_shift, sb);
    }
    out.width = max_right + c.space_after_script * size;
    out
}

fn ctx_with_paint<'f>(
    ctx: &LayoutContext<'f>,
    paint: &crate::ir::VisualPaint,
) -> LayoutContext<'f> {
    if let Some(color) = &paint.color {
        LayoutContext {
            color: Some(color.clone()),
            ..ctx.clone()
        }
    } else {
        ctx.clone()
    }
}

fn wrap_box_with_bg(inner: LayoutBox, paint: &crate::ir::VisualPaint) -> LayoutBox {
    let Some(bg) = &paint.background else {
        return inner;
    };
    let h = inner.ascent + inner.descent;
    if inner.width <= 0.0 || h <= 0.0 {
        return inner;
    }
    let ic = inner.italic_correction;
    let mut out = LayoutBox::empty();
    out.items.push(BoxItem::BgRect {
        x: 0.0,
        y: -inner.ascent,
        width: inner.width,
        height: h,
        color: Some(bg.clone()),
    });
    out.push_box(0.0, 0.0, inner);
    out.italic_correction = ic;
    out
}

fn layout_fenced(
    open: Option<&str>,
    close: Option<&str>,
    open_paint: &crate::ir::VisualPaint,
    close_paint: &crate::ir::VisualPaint,
    content: &Node,
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    let inner = layout_node(content, font, ctx, diags);
    let axis = font.constants().axis_height * ctx.font_size;
    let half_h = (inner.ascent - axis).max(inner.descent + axis).max(0.0);
    let target_h = (half_h * 2.0).max(ctx.font_size * 0.9);

    let mut out = LayoutBox::empty();
    let mut cursor_x = 0.0_f32;

    if let Some(open_s) = open.filter(|s| !s.is_empty()) {
        if let Some(ch) = open_s.chars().next() {
            let open_ctx = ctx_with_paint(ctx, open_paint);
            let d = wrap_box_with_bg(
                layout_vertical_stretchy(ch, target_h, font, &open_ctx, diags),
                open_paint,
            );
            let w = d.width;
            out.push_box(cursor_x, 0.0, d);
            cursor_x += w;
        }
    }

    let inner_w = inner.width;
    out.push_box(cursor_x, 0.0, inner);
    cursor_x += inner_w;

    if let Some(close_s) = close.filter(|s| !s.is_empty()) {
        if let Some(ch) = close_s.chars().next() {
            let close_ctx = ctx_with_paint(ctx, close_paint);
            let d = wrap_box_with_bg(
                layout_vertical_stretchy(ch, target_h, font, &close_ctx, diags),
                close_paint,
            );
            let w = d.width;
            out.push_box(cursor_x, 0.0, d);
            cursor_x += w;
        }
    }

    out.width = cursor_x;
    out
}

/// Lay out a vertically stretchy glyph using OpenType `MATH` precomposed variants or multi-part assembly.
fn layout_vertical_stretchy(
    ch: char,
    target_height: f32,
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    let Some(base_gid) = font.glyph_index(ch) else {
        diags.push(Diagnostic::unsupported(
            format!("missing stretchy glyph for '{ch}'"),
            None,
        ));
        return LayoutBox::empty();
    };

    let size = ctx.font_size;
    let axis = font.constants().axis_height * size;
    let target_em = target_height / size;

    // 1. Try precomposed vertical variants.
    let variants = font.vertical_variants(base_gid);
    if let Some((gid, _)) = variants.iter().find(|(_, adv)| *adv >= target_em) {
        return centered_single_glyph(*gid, axis, font, ctx);
    }

    // 2. Try vertical multi-part glyph assembly.
    if let Some(asm) = font.vertical_assembly(base_gid) {
        if !asm.parts.is_empty() {
            return build_vertical_assembly(&asm, target_em, axis, font, ctx, diags);
        }
    }

    // 3. Fallback to largest available variant or base glyph.
    let fallback_gid = variants.last().map(|(g, _)| *g).unwrap_or(base_gid);
    centered_single_glyph(fallback_gid, axis, font, ctx)
}

fn centered_single_glyph(
    gid: GlyphId,
    axis: f32,
    font: &FontFace<'_>,
    ctx: &LayoutContext,
) -> LayoutBox {
    let m = font.glyph_metrics(gid, ctx.font_size);
    let mid = (m.ascent - m.descent) * 0.5;
    let shift_y = mid - axis;
    let mut b = LayoutBox::empty();
    b.width = m.advance;
    b.ascent = (m.ascent - shift_y).max(0.0);
    b.descent = (m.descent + shift_y).max(0.0);
    b.italic_correction = m.italic_correction;
    b.items.push(BoxItem::Glyph {
        font_id: None,
        glyph_id: gid,
        font_size: ctx.font_size,
        x: 0.0,
        y: shift_y,
        color: ctx.color.clone(),
    });
    b
}

fn connector_overlaps(prev: &AssemblyPart, next: &AssemblyPart, min_overlap: f32) -> (f32, f32) {
    let end = prev.end_connector_length;
    let start = next.start_connector_length;
    // Some fonts (e.g. STIXTwoMath right arrow heads) declare a zero connector
    // on one side. Use the non-zero side to keep the joint from gapping.
    let max_conn = end.min(start);
    let hi = if max_conn > 0.0 {
        max_conn
    } else {
        min_overlap.min(end.max(start))
    };
    let lo = min_overlap.min(hi).max(0.0);
    (lo, hi.max(lo))
}

/// Compute per-junction overlaps for a glyph assembly so each junction stays within
/// `[min_overlap, min(prev.end_connector_length, next.start_connector_length)]`
/// and distributes extra overlap evenly if the minimum-overlap assembly exceeds `target_em`.
fn compute_assembly_overlaps(parts: &[AssemblyPart], target_em: f32, min_overlap: f32) -> Vec<f32> {
    if parts.len() <= 1 {
        return Vec::new();
    }
    let mut max_overlaps = Vec::with_capacity(parts.len() - 1);
    let mut sum_adv = parts[0].full_advance;
    let mut sum_min_ov = 0.0_f32;
    let mut sum_slack = 0.0_f32;

    for i in 0..parts.len() - 1 {
        let (lo, hi) = connector_overlaps(&parts[i], &parts[i + 1], min_overlap);
        max_overlaps.push((lo, hi));
        sum_adv += parts[i + 1].full_advance;
        sum_min_ov += lo;
        sum_slack += hi - lo;
    }

    let max_span = sum_adv - sum_min_ov;
    let excess = (max_span - target_em).max(0.0);
    let ratio = if sum_slack > 1e-5 {
        (excess / sum_slack).clamp(0.0, 1.0)
    } else {
        0.0
    };

    max_overlaps
        .into_iter()
        .map(|(lo, hi)| lo + (hi - lo) * ratio)
        .collect()
}

fn assembly_span(parts: &[AssemblyPart], overlaps: &[f32]) -> f32 {
    if parts.is_empty() {
        return 0.0;
    }
    let mut total = parts[0].full_advance;
    for i in 1..parts.len() {
        total += parts[i].full_advance - overlaps[i - 1];
    }
    total
}

fn choose_assembly_parts(
    asm: &crate::font::GlyphAssembly,
    target_em: f32,
    min_overlap: f32,
    diags: &mut Vec<Diagnostic>,
) -> (Vec<AssemblyPart>, Vec<f32>) {
    // Bound total added glyphs even for recipes with multiple extenders.
    const MAX_EXTRA_PARTS: usize = 4096;
    let max_span = |parts: &[AssemblyPart]| {
        parts.windows(2).fold(parts[0].full_advance, |span, pair| {
            span + (pair[1].full_advance - connector_overlaps(&pair[0], &pair[1], min_overlap).0)
        })
    };

    // Omitting extenders changes which connectors meet, so try it separately.
    let mut parts: Vec<_> = asm
        .parts
        .iter()
        .copied()
        .filter(|p| !p.is_extender)
        .collect();
    let extenders = asm.parts.len() - parts.len();
    if parts.is_empty() {
        parts.push(asm.parts[0]);
    }
    if extenders > 0 && max_span(&parts) < target_em {
        // After one copy, each repetition adds only extender-to-itself joints.
        let remaining = target_em - max_span(&asm.parts);
        let growth: f32 = asm
            .parts
            .iter()
            .filter(|p| p.is_extender)
            .map(|p| p.full_advance - connector_overlaps(p, p, min_overlap).0)
            .sum();
        let limit = MAX_EXTRA_PARTS / extenders;
        let needed = if remaining <= 0.0 {
            0
        } else if growth > 0.0 {
            (remaining / growth).ceil() as usize
        } else {
            diags.push(Diagnostic::approximate(
                "glyph assembly cannot extend further",
                None,
            ));
            0
        };
        if needed > limit {
            diags.push(Diagnostic::approximate(
                "glyph assembly reached the part limit",
                None,
            ));
        }
        let extra = needed.min(limit);
        parts.clear();
        parts.reserve(asm.parts.len() + extra * extenders);
        for part in &asm.parts {
            parts.push(*part);
            if part.is_extender {
                parts.resize(parts.len() + extra, *part);
            }
        }
    }
    let overlaps = compute_assembly_overlaps(&parts, target_em, min_overlap);
    (parts, overlaps)
}

fn build_vertical_assembly(
    asm: &crate::font::GlyphAssembly,
    target_em: f32,
    axis: f32,
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    let min_overlap = font.constants().min_connector_overlap;
    let (chosen_parts, overlaps) = choose_assembly_parts(asm, target_em, min_overlap, diags);

    let size = ctx.font_size;
    let total_h = assembly_span(&chosen_parts, &overlaps) * size;

    // Position parts from bottom to top, centered on math axis.
    let bottom_y = total_h * 0.5 - axis;
    let mut cur_y = bottom_y;
    let mut out = LayoutBox::empty();
    let mut max_w = 0.0_f32;

    for (i, part) in chosen_parts.iter().enumerate() {
        let m = font.glyph_metrics(part.glyph, size);
        max_w = max_w.max(m.advance);
        // Align part's bottom (descent) with cur_y.
        let baseline_y = cur_y - m.descent;
        out.ascent = out.ascent.max(m.ascent - baseline_y);
        out.descent = out.descent.max(m.descent + baseline_y);
        out.items.push(BoxItem::Glyph {
            font_id: None,
            glyph_id: part.glyph,
            font_size: size,
            x: 0.0,
            y: baseline_y,
            color: ctx.color.clone(),
        });
        if i + 1 < chosen_parts.len() {
            cur_y -= (part.full_advance - overlaps[i]) * size;
        }
    }

    out.width = max_w;
    out.italic_correction = asm.italic_correction * size;
    out
}

/// Lay out a horizontally stretchy glyph using OpenType `MATH` precomposed variants or assembly.
fn layout_horizontal_stretchy(
    ch: char,
    target_width: f32,
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    let Some(base_gid) = font.glyph_index(ch) else {
        diags.push(Diagnostic::unsupported(
            format!("missing horizontal stretchy glyph for '{ch}'"),
            None,
        ));
        return LayoutBox::empty();
    };

    let size = ctx.font_size;
    let target_em = target_width / size;

    // MathML Core tests the original advance before the MATH variants.
    // The first variant's advanceMeasurement can be smaller than that advance.
    if ctx.input_kind == InputKind::MathMl
        && font.glyph_metrics(base_gid, size).advance >= target_width
    {
        return single_glyph_box(base_gid, font, ctx);
    }

    // 1. Try precomposed horizontal variants.
    let variants = font.horizontal_variants(base_gid);
    if let Some((gid, _)) = variants.iter().find(|(_, adv)| *adv >= target_em) {
        return single_glyph_box(*gid, font, ctx);
    }

    // 2. Try horizontal multi-part glyph assembly.
    if let Some(asm) = font.horizontal_assembly(base_gid) {
        if !asm.parts.is_empty() {
            return build_horizontal_assembly(&asm, target_em, font, ctx, diags);
        }
    }

    // 3. Fallback to largest available variant or base glyph.
    let fallback_gid = variants.last().map(|(g, _)| *g).unwrap_or(base_gid);
    single_glyph_box(fallback_gid, font, ctx)
}

fn single_glyph_box(gid: GlyphId, font: &FontFace<'_>, ctx: &LayoutContext) -> LayoutBox {
    let m = font.glyph_metrics(gid, ctx.font_size);
    let mut b = LayoutBox::empty();
    b.width = m.advance;
    b.ascent = m.ascent;
    b.descent = m.descent;
    b.italic_correction = m.italic_correction;
    b.items.push(BoxItem::Glyph {
        font_id: None,
        glyph_id: gid,
        font_size: ctx.font_size,
        x: 0.0,
        y: 0.0,
        color: ctx.color.clone(),
    });
    b
}

fn build_horizontal_assembly(
    asm: &crate::font::GlyphAssembly,
    target_em: f32,
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    let min_overlap = font.constants().min_connector_overlap;
    let (chosen_parts, overlaps) = choose_assembly_parts(asm, target_em, min_overlap, diags);
    let size = ctx.font_size;

    let mut cur_x = 0.0_f32;
    let mut out = LayoutBox::empty();

    for (i, part) in chosen_parts.iter().enumerate() {
        let m = font.glyph_metrics(part.glyph, size);
        out.ascent = out.ascent.max(m.ascent);
        out.descent = out.descent.max(m.descent);
        out.items.push(BoxItem::Glyph {
            font_id: None,
            glyph_id: part.glyph,
            font_size: size,
            x: cur_x,
            y: 0.0,
            color: ctx.color.clone(),
        });
        if i + 1 < chosen_parts.len() {
            cur_x += (part.full_advance - overlaps[i]) * size;
        } else {
            cur_x += part.full_advance * size;
        }
    }
    out.width = cur_x;
    out.italic_correction = asm.italic_correction * size;
    out
}

fn single_glyph_in_box(b: &LayoutBox) -> Option<GlyphId> {
    let mut non_bg = b
        .items
        .iter()
        .filter(|item| !matches!(item, BoxItem::BgRect { .. }));
    let first = non_bg.next()?;
    if non_bg.next().is_some() {
        return None;
    }
    match first {
        BoxItem::Glyph {
            font_id: None,
            glyph_id,
            ..
        } => Some(*glyph_id),
        BoxItem::SubBox { inner, .. } => single_glyph_in_box(inner),
        _ => None,
    }
}

fn replace_single_glyph_in_box(b: &mut LayoutBox, new_gid: GlyphId) -> bool {
    for item in &mut b.items {
        match item {
            BoxItem::Glyph {
                font_id: None,
                glyph_id,
                ..
            } => {
                *glyph_id = new_gid;
                return true;
            }
            BoxItem::SubBox { inner, .. } => {
                if replace_single_glyph_in_box(inner, new_gid) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn layout_accent(
    base: &Node,
    kind: &AccentKind,
    stretchy: bool,
    paint: &crate::ir::VisualPaint,
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    let c = font.constants();
    let size = ctx.font_size;
    let accent_ctx = ctx_with_paint(ctx, paint);

    match kind {
        AccentKind::Overbar => {
            let base_box = layout_node(base, font, &ctx.cramped(), diags);
            let gap = c.overbar_vertical_gap * size;
            let thick = c.overbar_rule_thickness * size;
            let extra = c.overbar_extra_ascender * size;
            let bar_y = -(base_box.ascent + gap + thick);
            let w = base_box.width;
            let mut out = LayoutBox::empty();
            out.push_box(0.0, 0.0, base_box);
            if let Some(bg) = &paint.background {
                let bg_h = thick + extra + gap * 0.5;
                if w > 0.0 && bg_h > 0.0 {
                    out.items.push(BoxItem::Rect {
                        x: 0.0,
                        y: bar_y - extra,
                        width: w,
                        height: bg_h,
                        color: Some(bg.clone()),
                    });
                }
            }
            out.push_rect(0.0, bar_y, w, thick, accent_ctx.color.clone());
            out.ascent = out.ascent.max(-bar_y + extra);
            out.width = w;
            out
        }
        AccentKind::Underbar => {
            let base_box = layout_node(base, font, ctx, diags);
            let gap = c.underbar_vertical_gap * size;
            let thick = c.underbar_rule_thickness * size;
            let extra = c.underbar_extra_descender * size;
            let bar_y = base_box.descent + gap;
            let w = base_box.width;
            let mut out = LayoutBox::empty();
            out.push_box(0.0, 0.0, base_box);
            if let Some(bg) = &paint.background {
                let bg_h = thick + extra + gap * 0.5;
                if w > 0.0 && bg_h > 0.0 {
                    out.items.push(BoxItem::Rect {
                        x: 0.0,
                        y: bar_y - extra,
                        width: w,
                        height: bg_h,
                        color: Some(bg.clone()),
                    });
                }
            }
            out.push_rect(0.0, bar_y, w, thick, accent_ctx.color.clone());
            out.descent = out.descent.max(bar_y + thick + extra);
            out.width = w;
            out
        }
        AccentKind::WavyUnderbar => {
            let base_box = layout_node(base, font, ctx, diags);
            let gap = c.underbar_vertical_gap * size;
            let thick = (c.underbar_rule_thickness * size).max(0.6);
            let amp = (size * 0.055).max(0.9);
            let half_period = (size * 0.16).max(2.4);
            let extra = c.underbar_extra_descender * size;
            let center_y = base_box.descent + gap + amp + thick * 0.5;
            let w = base_box.width;
            let mut out = LayoutBox::empty();
            out.push_box(0.0, 0.0, base_box);
            if w > 0.0 {
                out.items.push(BoxItem::WavyLine {
                    x: 0.0,
                    y: center_y,
                    width: w,
                    amp,
                    half_period,
                    thickness: thick,
                    color: accent_ctx.color.clone(),
                });
            }
            out.descent = out.descent.max(center_y + amp + thick * 0.5 + extra);
            out.width = w;
            out
        }
        AccentKind::UnderGlyph(ch) => {
            let base_box = layout_node(base, font, ctx, diags);
            let base_w = base_box.width;
            let base_desc = base_box.descent;
            let base_ic = base_box.italic_correction;

            let accent_box = if stretchy {
                layout_horizontal_stretchy(*ch, base_w, font, &accent_ctx, diags)
            } else if let Some(gid) = font.glyph_index(*ch) {
                single_glyph_box(gid, font, &accent_ctx)
            } else {
                diags.push(Diagnostic::unsupported(
                    format!("missing under-accent glyph U+{:04X}", *ch as u32),
                    None,
                ));
                return base_box;
            };
            let accent_box = wrap_box_with_bg(accent_box, paint);

            let accent_x = (base_w - accent_box.width) * 0.5;
            let gap = c.underbar_vertical_gap * size;
            let accent_y = base_desc + gap + accent_box.ascent;
            let left_pad = (-accent_x).max(0.0);
            let mut out = LayoutBox::empty();
            out.push_box(left_pad, 0.0, base_box);
            out.push_box(left_pad + accent_x, accent_y, accent_box);
            out.width = (left_pad + base_w).max(out.width);
            out.italic_correction = base_ic;
            out
        }
        AccentKind::Glyph(ch) => {
            let mut base_box = layout_node(base, font, &ctx.cramped(), diags);
            // Apply OpenType `dtls` (dotless) substitution when base is a single glyph (e.g. i, j).
            if let Some(gid) = single_glyph_in_box(&base_box) {
                if let Some(dotless_gid) = font.substitute_single_feature(gid, *b"dtls") {
                    replace_single_glyph_in_box(&mut base_box, dotless_gid);
                    let dm = font.glyph_metrics(dotless_gid, size);
                    base_box.ascent = dm.ascent;
                    base_box.descent = dm.descent;
                    base_box.width = dm.advance;
                    base_box.italic_correction = dm.italic_correction;
                }
            }

            let base_w = base_box.width;
            let base_asc = base_box.ascent;
            let base_ic = base_box.italic_correction;
            let use_flattened = base_asc >= c.flattened_accent_base_height * size - 1e-3;

            let accent_box = if stretchy {
                layout_horizontal_stretchy(*ch, base_w, font, &accent_ctx, diags)
            } else if let Some(mut gid) = font.glyph_index(*ch) {
                if use_flattened {
                    if let Some(flat_gid) = font.substitute_single_feature(gid, *b"flac") {
                        gid = flat_gid;
                    }
                }
                single_glyph_box(gid, font, &accent_ctx)
            } else {
                diags.push(Diagnostic::unsupported(
                    format!("missing accent glyph U+{:04X}", *ch as u32),
                    None,
                ));
                return base_box;
            };

            let base_attach = single_glyph_in_box(&base_box)
                .and_then(|gid| font.top_accent_attachment(gid, size))
                .unwrap_or(base_w * 0.5);
            let accent_attach = single_glyph_in_box(&accent_box)
                .and_then(|gid| font.top_accent_attachment(gid, size))
                .unwrap_or(accent_box.width * 0.5);

            let accent_x = base_attach - accent_attach;
            let shift_up = base_asc - base_asc.min(c.accent_base_height * size);
            // Combining accents sit at accentBaseHeight in the font; non-combining glyphs
            // (e.g. `←` used as an over-accent) sit on the baseline and must be raised above base_asc.
            let is_combining = matches!(*ch as u32, 0x0300..=0x036F | 0x20D0..=0x20FF);
            let accent_y = if is_combining {
                -shift_up
            } else {
                let gap = c.overbar_vertical_gap * size;
                -(base_asc + gap + accent_box.descent)
            };

            // Compute actual ink bounds of the accent so accents whose ink fits inside
            // [0, base_w] do not inflate the base's advance width or shift following scripts.
            let (ink_left, ink_right) = if let Some(agid) = single_glyph_in_box(&accent_box) {
                let am = font.glyph_metrics(agid, size);
                (accent_x + am.x_min, accent_x + am.x_max)
            } else {
                (accent_x, accent_x + accent_box.width)
            };

            let accent_box = wrap_box_with_bg(accent_box, paint);

            let left_pad = (-ink_left).max(0.0);
            let mut out = LayoutBox::empty();
            out.push_box(left_pad, 0.0, base_box);
            out.push_box(left_pad + accent_x, accent_y, accent_box);
            out.width = (left_pad + base_w).max(left_pad + ink_right);
            out.italic_correction = base_ic;
            out
        }
    }
}

fn layout_stretchy_op(
    op: &OperatorNode,
    over: Option<&Node>,
    under: Option<&Node>,
    accent: bool,
    accentunder: bool,
    paint: &crate::ir::VisualPaint,
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    let c = font.constants();
    let size = ctx.font_size;
    let over_ctx = if accent {
        ctx.cramped()
    } else {
        ctx.for_script(font, false)
    };
    let under_ctx = if accentunder {
        ctx.cramped()
    } else {
        ctx.for_script(font, true)
    };
    let over_box = over.map(|n| layout_node(n, font, &over_ctx, diags));
    let under_box = under.map(|n| layout_node(n, font, &under_ctx, diags));

    let label_w = over_box
        .as_ref()
        .map_or(0.0, |b| b.width)
        .max(under_box.as_ref().map_or(0.0, |b| b.width));
    let target_w = (label_w + 0.6 * size).max(1.2 * size);

    let op_ch = op.text.trim().chars().next().unwrap_or('\u{2192}');
    let arrow_ctx = ctx_with_paint(ctx, paint);
    let arrow = wrap_box_with_bg(
        layout_horizontal_stretchy(op_ch, target_w, font, &arrow_ctx, diags),
        paint,
    );
    let max_w = arrow.width.max(label_w);
    let arrow_asc = arrow.ascent;
    let arrow_desc = arrow.descent;

    let mut out = LayoutBox::empty();
    out.push_box((max_w - arrow.width) * 0.5, 0.0, arrow);

    if let Some(ob) = over_box {
        let shift = (c.stretch_stack_top_shift_up * size)
            .max(c.stretch_stack_gap_below_min * size + ob.descent);
        let y = -(arrow_asc + shift);
        out.push_box((max_w - ob.width) * 0.5, y, ob);
    }
    if let Some(ub) = under_box {
        let shift = (c.stretch_stack_bottom_shift_down * size)
            .max(c.stretch_stack_gap_above_min * size + ub.ascent);
        let y = arrow_desc + shift;
        out.push_box((max_w - ub.width) * 0.5, y, ub);
    }
    out.width = max_w;
    out
}

fn effective_font_size(node: &Node, font: &FontFace<'_>, ctx: &LayoutContext) -> f32 {
    match node {
        Node::Styled {
            content,
            display_style,
            variant,
            color,
            font_size,
            script_level,
            ..
        } => {
            let next = ctx.with_style(
                font,
                *display_style,
                *variant,
                color.as_deref(),
                *font_size,
                *script_level,
                None,
                None,
            );
            effective_font_size(content, font, &next)
        }
        Node::Padded { content, .. }
        | Node::Phantom { content, .. }
        | Node::Background { content, .. } => {
            effective_font_size(content, font, ctx)
        }
        Node::Row(children) => {
            let mut non_space = children.iter().filter(|c| !is_space_like(c));
            if let (Some(first), None) = (non_space.next(), non_space.next()) {
                effective_font_size(first, font, ctx)
            } else {
                ctx.font_size
            }
        }
        _ => ctx.font_size,
    }
}

#[allow(clippy::too_many_arguments)]
fn layout_table(
    rows: &[Vec<TableCell>],
    col_aligns: &[ColumnAlign],
    row_col_aligns: &[Vec<ColumnAlign>],
    row_aligns: &[RowAlign],
    row_backgrounds: &[Option<String>],
    hlines: &[usize],
    is_aligned: bool,
    display_cells: bool,
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    if rows.is_empty() {
        return LayoutBox::empty();
    }
    let cell_ctx = LayoutContext {
        display_style: if display_cells {
            DisplayStyle::Display
        } else {
            DisplayStyle::Inline
        },
        ..ctx.clone()
    };

    struct PlacedCell {
        row: usize,
        col: usize,
        rowspan: usize,
        colspan: usize,
        col_align: Option<ColumnAlign>,
        row_align: RowAlign,
        cell_axis: f32,
        background: Option<String>,
        box_: LayoutBox,
    }

    let num_rows = rows.len();
    let row_axis = font.constants().axis_height * ctx.font_size;
    let mut occupied: Vec<Vec<bool>> = vec![Vec::new(); num_rows];
    let mut placed: Vec<PlacedCell> = Vec::new();
    let mut num_cols = 0_usize;

    for (r_idx, row) in rows.iter().enumerate() {
        let mut c_idx = 0_usize;
        for cell in row {
            let eff_colspan = cell.colspan.max(1);
            let eff_rowspan = cell.rowspan.max(1).min(num_rows - r_idx);

            // Advance c_idx until the entire (eff_rowspan x eff_colspan) rectangle is free.
            loop {
                let mut conflict = false;
                for r in r_idx..(r_idx + eff_rowspan) {
                    for c in c_idx..(c_idx + eff_colspan) {
                        if c < occupied[r].len() && occupied[r][c] {
                            conflict = true;
                            break;
                        }
                    }
                    if conflict {
                        break;
                    }
                }
                if !conflict {
                    break;
                }
                c_idx += 1;
            }

            let end_col = c_idx + eff_colspan;
            num_cols = num_cols.max(end_col);

            for occ_row in occupied.iter_mut().skip(r_idx).take(eff_rowspan) {
                if occ_row.len() < end_col {
                    occ_row.resize(end_col, false);
                }
                for slot in occ_row.iter_mut().skip(c_idx).take(eff_colspan) {
                    *slot = true;
                }
            }

            let cb = if is_aligned && c_idx % 2 == 1 {
                // Prepend an implicit empty Ord so `&=` and `&+` receive TeX relation/binary spacing.
                let wrapped = match &cell.content {
                    Node::Row(items) => {
                        let mut v = Vec::with_capacity(items.len() + 1);
                        v.push(Node::Row(Vec::new()));
                        v.extend(items.iter().cloned());
                        Node::Row(v)
                    }
                    other => Node::Row(vec![Node::Row(Vec::new()), other.clone()]),
                };
                layout_node(&wrapped, font, &cell_ctx, diags)
            } else {
                layout_node(&cell.content, font, &cell_ctx, diags)
            };

            let r_align = cell
                .row_align
                .or_else(|| row_aligns.get(r_idx).or_else(|| row_aligns.last()).copied())
                .unwrap_or(RowAlign::Baseline);
            let cell_axis =
                font.constants().axis_height * effective_font_size(&cell.content, font, &cell_ctx);

            placed.push(PlacedCell {
                row: r_idx,
                col: c_idx,
                rowspan: eff_rowspan,
                colspan: eff_colspan,
                col_align: cell.col_align,
                row_align: r_align,
                cell_axis,
                background: cell.background.clone(),
                box_: cb,
            });
            c_idx = end_col;
        }
    }

    let col_gap_after = |c_idx: usize| -> f32 {
        if c_idx + 1 >= num_cols {
            0.0
        } else if is_aligned {
            // Alternating r/l pairs: 0 gap within a pair (even -> odd), 1em between pairs.
            if c_idx % 2 == 0 {
                0.0
            } else {
                1.0 * ctx.font_size
            }
        } else {
            0.8 * ctx.font_size
        }
    };
    let row_gap = 0.35 * ctx.font_size;

    // Pass 1: single-column widths and single-row ascents/descents.
    let mut col_widths = vec![0.0_f32; num_cols];
    let mut row_ascents = vec![ctx.font_size * 0.7; num_rows];
    let mut row_descents = vec![ctx.font_size * 0.25; num_rows];

    for pc in &placed {
        if pc.colspan == 1 {
            col_widths[pc.col] = col_widths[pc.col].max(pc.box_.width);
        }
        if pc.rowspan == 1 {
            match pc.row_align {
                RowAlign::Axis => {
                    let eff_asc = (pc.box_.ascent - pc.cell_axis + row_axis).max(0.0);
                    let eff_desc = (pc.box_.descent + pc.cell_axis - row_axis).max(0.0);
                    row_ascents[pc.row] = row_ascents[pc.row].max(eff_asc);
                    row_descents[pc.row] = row_descents[pc.row].max(eff_desc);
                }
                _ => {
                    row_ascents[pc.row] = row_ascents[pc.row].max(pc.box_.ascent);
                    row_descents[pc.row] = row_descents[pc.row].max(pc.box_.descent);
                }
            }
        }
    }

    // Pass 2: distribute extra width/height for spanning cells.
    for pc in &placed {
        if pc.colspan > 1 {
            let mut span_w = 0.0_f32;
            for c in pc.col..(pc.col + pc.colspan) {
                span_w += col_widths[c];
                if c + 1 < pc.col + pc.colspan {
                    span_w += col_gap_after(c);
                }
            }
            if pc.box_.width > span_w {
                let extra = (pc.box_.width - span_w) / pc.colspan as f32;
                for w in col_widths.iter_mut().skip(pc.col).take(pc.colspan) {
                    *w += extra;
                }
            }
        }
        if pc.rowspan > 1 {
            match pc.row_align {
                RowAlign::Baseline | RowAlign::Axis => {
                    let (req_asc, req_desc) = if pc.row_align == RowAlign::Axis {
                        (
                            (pc.box_.ascent - pc.cell_axis + row_axis).max(0.0),
                            (pc.box_.descent + pc.cell_axis - row_axis).max(0.0),
                        )
                    } else {
                        (pc.box_.ascent, pc.box_.descent)
                    };
                    // Ensure top of cell does not intrude above row `pc.row`.
                    row_ascents[pc.row] = row_ascents[pc.row].max(req_asc);
                    // Available space below row `pc.row`'s baseline across the spanned rows.
                    let mut avail_below = row_descents[pc.row];
                    for r in (pc.row + 1)..(pc.row + pc.rowspan) {
                        avail_below += row_gap + row_ascents[r] + row_descents[r];
                    }
                    if req_desc > avail_below {
                        let extra = (req_desc - avail_below) / pc.rowspan as f32;
                        for d in row_descents.iter_mut().skip(pc.row).take(pc.rowspan) {
                            *d += extra;
                        }
                    }
                }
                RowAlign::Top | RowAlign::Bottom | RowAlign::Center => {
                    let cell_h = pc.box_.ascent + pc.box_.descent;
                    let mut span_h = 0.0_f32;
                    for r in pc.row..(pc.row + pc.rowspan) {
                        span_h += row_ascents[r] + row_descents[r];
                        if r + 1 < pc.row + pc.rowspan {
                            span_h += row_gap;
                        }
                    }
                    if cell_h > span_h {
                        let extra = (cell_h - span_h) / pc.rowspan as f32;
                        for d in row_descents.iter_mut().skip(pc.row).take(pc.rowspan) {
                            *d += extra;
                        }
                    }
                }
            }
        }
    }

    let mut col_x = vec![0.0_f32; num_cols];
    let mut cur_x = 0.0_f32;
    for c in 0..num_cols {
        col_x[c] = cur_x;
        cur_x += col_widths[c] + col_gap_after(c);
    }
    let total_w = cur_x;

    let rule_t = (font.constants().fraction_rule_thickness * ctx.font_size).max(0.5);
    let dup_gap = 2.0 * rule_t;
    let mut hline_counts = vec![0_usize; num_rows + 1];
    for &row_boundary in hlines {
        hline_counts[row_boundary.min(num_rows)] += 1;
    }
    let hline_stack_h = |count: usize| -> f32 {
        if count == 0 {
            0.0
        } else {
            rule_t + (count - 1) as f32 * dup_gap
        }
    };
    let row_gap_after = |r: usize| -> f32 {
        if r + 1 >= num_rows {
            0.0
        } else {
            let count = hline_counts[r + 1];
            if count == 0 {
                row_gap
            } else {
                row_gap.max(hline_stack_h(count) + 2.0 * rule_t)
            }
        }
    };
    let top_hline_pad = if hline_counts[0] > 0 {
        hline_stack_h(hline_counts[0]) + row_gap * 0.35
    } else {
        0.0
    };
    let bottom_hline_pad = if hline_counts[num_rows] > 0 {
        hline_stack_h(hline_counts[num_rows]) + row_gap * 0.35
    } else {
        0.0
    };

    let total_h: f32 = top_hline_pad
        + (0..num_rows)
            .map(|i| row_ascents[i] + row_descents[i] + row_gap_after(i))
            .sum::<f32>()
        + bottom_hline_pad;

    let mut row_y = vec![0.0_f32; num_rows];
    let mut cur_y = -(total_h * 0.5 + row_axis) + top_hline_pad;
    for r in 0..num_rows {
        row_y[r] = cur_y;
        cur_y += row_ascents[r] + row_descents[r] + row_gap_after(r);
    }

    let mut out = LayoutBox::empty();

    // Paint row backgrounds first (full row width x row height, ink-only without inflating logical bounds).
    if total_w > 0.0 {
        for r in 0..num_rows {
            if let Some(bg) = row_backgrounds.get(r).and_then(|b| b.as_deref()) {
                let rh = row_ascents[r] + row_descents[r];
                if rh > 0.0 {
                    out.items.push(BoxItem::Rect {
                        x: 0.0,
                        y: row_y[r],
                        width: total_w,
                        height: rh,
                        color: Some(bg.to_string()),
                    });
                }
            }
        }
    }

    // Paint cell backgrounds second (full cell box, including empty cells, ink-only).
    for pc in &placed {
        if let Some(bg) = &pc.background {
            let mut span_w = 0.0_f32;
            for c in pc.col..(pc.col + pc.colspan) {
                span_w += col_widths[c];
                if c + 1 < pc.col + pc.colspan {
                    span_w += col_gap_after(c);
                }
            }
            let mut span_h = 0.0_f32;
            for r in pc.row..(pc.row + pc.rowspan) {
                span_h += row_ascents[r] + row_descents[r];
                if r + 1 < pc.row + pc.rowspan {
                    span_h += row_gap_after(r);
                }
            }
            if span_w > 0.0 && span_h > 0.0 {
                out.items.push(BoxItem::Rect {
                    x: col_x[pc.col],
                    y: row_y[pc.row],
                    width: span_w,
                    height: span_h,
                    color: Some(bg.clone()),
                });
            }
        }
    }

    for pc in placed {
        let mut span_w = 0.0_f32;
        for c in pc.col..(pc.col + pc.colspan) {
            span_w += col_widths[c];
            if c + 1 < pc.col + pc.colspan {
                span_w += col_gap_after(c);
            }
        }
        let mut span_h = 0.0_f32;
        for r in pc.row..(pc.row + pc.rowspan) {
            span_h += row_ascents[r] + row_descents[r];
            if r + 1 < pc.row + pc.rowspan {
                span_h += row_gap_after(r);
            }
        }

        let align = if is_aligned {
            if pc.col % 2 == 0 {
                ColumnAlign::Right
            } else {
                ColumnAlign::Left
            }
        } else {
            let row_level = row_col_aligns.get(pc.row).and_then(|v| {
                if v.is_empty() {
                    None
                } else {
                    v.get(pc.col).or_else(|| v.last()).copied()
                }
            });
            pc.col_align
                .or(row_level)
                .or_else(|| col_aligns.get(pc.col).or_else(|| col_aligns.last()).copied())
                .unwrap_or(ColumnAlign::Center)
        };
        let cell_x = match align {
            ColumnAlign::Left => col_x[pc.col],
            ColumnAlign::Center => col_x[pc.col] + (span_w - pc.box_.width) * 0.5,
            ColumnAlign::Right => col_x[pc.col] + (span_w - pc.box_.width),
        };

        let cell_y = match pc.row_align {
            RowAlign::Baseline => row_y[pc.row] + row_ascents[pc.row],
            RowAlign::Axis => row_y[pc.row] + row_ascents[pc.row] - row_axis + pc.cell_axis,
            RowAlign::Top => row_y[pc.row] + pc.box_.ascent,
            RowAlign::Bottom => row_y[pc.row] + span_h - pc.box_.descent,
            RowAlign::Center => {
                row_y[pc.row]
                    + (span_h - (pc.box_.ascent + pc.box_.descent)) * 0.5
                    + pc.box_.ascent
            }
        };

        out.push_box(cell_x, cell_y, pc.box_);
    }

    if !hlines.is_empty() && total_w > 0.0 {
        for (boundary, &count) in hline_counts.iter().enumerate() {
            if count == 0 {
                continue;
            }
            let stack_h = hline_stack_h(count);
            let start_y = if boundary == 0 {
                row_y[0] - row_gap * 0.35 - stack_h
            } else if boundary >= num_rows {
                row_y[num_rows - 1]
                    + row_ascents[num_rows - 1]
                    + row_descents[num_rows - 1]
                    + row_gap * 0.35
            } else {
                let gap = row_gap_after(boundary - 1);
                let prev_bottom =
                    row_y[boundary - 1] + row_ascents[boundary - 1] + row_descents[boundary - 1];
                prev_bottom + (gap - stack_h) * 0.5
            };
            for idx in 0..count {
                let y = start_y + idx as f32 * dup_gap;
                out.push_rect(0.0, y, total_w, rule_t, ctx.color.clone());
            }
        }
    }

    out.width = total_w;
    out
}

fn layout_enclose(
    content: &Node,
    notations: &[EncloseNotation],
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    let inner = layout_node(content, font, ctx, diags);
    if notations.is_empty() {
        return inner;
    }
    let size = ctx.font_size;
    let t = (font.constants().fraction_rule_thickness.max(0.067) * size).max(0.5);
    let pad = 0.2 * size;

    let has_left = notations
        .iter()
        .any(|n| matches!(n, EncloseNotation::Box | EncloseNotation::Left));
    let has_right = notations.iter().any(|n| {
        matches!(
            n,
            EncloseNotation::Box | EncloseNotation::Right | EncloseNotation::Actuarial
        )
    });
    let has_top = notations.iter().any(|n| {
        matches!(
            n,
            EncloseNotation::Box | EncloseNotation::Top | EncloseNotation::Actuarial
        )
    });
    let has_bottom = notations
        .iter()
        .any(|n| matches!(n, EncloseNotation::Box | EncloseNotation::Bottom));
    let has_diag = notations.iter().any(|n| {
        matches!(
            n,
            EncloseNotation::UpDiagonalStrike | EncloseNotation::DownDiagonalStrike
        )
    });

    let left_pad = if has_left {
        pad + t
    } else if has_diag {
        pad
    } else {
        0.0
    };
    let right_pad = if has_right {
        pad + t
    } else if has_diag {
        pad
    } else {
        0.0
    };
    let top_pad = if has_top {
        pad + t
    } else if has_diag {
        pad
    } else {
        0.0
    };
    let bottom_pad = if has_bottom {
        pad + t
    } else if has_diag {
        pad
    } else {
        0.0
    };

    let total_w = left_pad + inner.width + right_pad;
    let total_asc = inner.ascent + top_pad;
    let total_desc = inner.descent + bottom_pad;

    let mut out = LayoutBox::empty();
    out.push_box(left_pad, 0.0, inner);

    if has_top {
        out.push_rect(0.0, -total_asc, total_w, t, ctx.color.clone());
    }
    if has_bottom {
        out.push_rect(0.0, total_desc - t, total_w, t, ctx.color.clone());
    }
    if has_left {
        out.push_rect(0.0, -total_asc, t, total_asc + total_desc, ctx.color.clone());
    }
    if has_right {
        out.push_rect(
            total_w - t,
            -total_asc,
            t,
            total_asc + total_desc,
            ctx.color.clone(),
        );
    }

    for n in notations {
        match n {
            EncloseNotation::HorizontalStrike => {
                let y = (total_desc - total_asc) * 0.5 - t * 0.5;
                out.push_rect(0.0, y, total_w, t, ctx.color.clone());
            }
            EncloseNotation::UpDiagonalStrike => {
                out.items.push(BoxItem::DiagonalLine {
                    x1: 0.0,
                    y1: total_desc,
                    x2: total_w,
                    y2: -total_asc,
                    thickness: t,
                    color: ctx.color.clone(),
                });
            }
            EncloseNotation::DownDiagonalStrike => {
                out.items.push(BoxItem::DiagonalLine {
                    x1: 0.0,
                    y1: -total_asc,
                    x2: total_w,
                    y2: total_desc,
                    thickness: t,
                    color: ctx.color.clone(),
                });
            }
            _ => {}
        }
    }

    out.width = total_w;
    out.ascent = total_asc;
    out.descent = total_desc;
    out
}

#[allow(clippy::too_many_arguments)]
fn layout_padded(
    content: &Node,
    width: Option<PaddedDim>,
    height: Option<PaddedDim>,
    depth: Option<PaddedDim>,
    lspace: Length,
    voffset: Length,
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    let inner = layout_node(content, font, ctx, diags);
    let size = ctx.font_size;
    let mut resolve_dim = |name: &str, dim: Option<PaddedDim>, base: f32| -> f32 {
        match dim {
            Some(PaddedDim::Set(v)) => {
                let px = v.to_px(size);
                if px.is_finite() {
                    px.max(0.0)
                } else {
                    diags.push(Diagnostic::unsupported(
                        format!("non-finite <mpadded> {name} value"),
                        None,
                    ));
                    base
                }
            }
            Some(PaddedDim::Add(dv)) => {
                let sum = base + dv.to_px(size);
                if sum.is_finite() {
                    sum.max(0.0)
                } else {
                    diags.push(Diagnostic::unsupported(
                        format!("non-finite <mpadded> {name} value"),
                        None,
                    ));
                    base
                }
            }
            None => base,
        }
    };
    let target_w = resolve_dim("width", width, inner.width);
    let target_asc = resolve_dim("height", height, inner.ascent);
    let target_desc = resolve_dim("depth", depth, inner.descent);

    let lspace_raw = lspace.to_px(size);
    let lspace_px = if lspace_raw.is_finite() {
        lspace_raw
    } else {
        diags.push(Diagnostic::unsupported(
            "non-finite <mpadded> lspace value",
            None,
        ));
        0.0
    };
    let voffset_raw = voffset.to_px(size);
    let voffset_px = if voffset_raw.is_finite() {
        voffset_raw
    } else {
        diags.push(Diagnostic::unsupported(
            "non-finite <mpadded> voffset value",
            None,
        ));
        0.0
    };

    let mut out = LayoutBox::empty();
    out.push_box(lspace_px, -voffset_px, inner);
    out.width = target_w;
    out.ascent = target_asc;
    out.descent = target_desc;
    out
}

fn layout_multiscripts(
    base: &Node,
    postscripts: &[(Option<Node>, Option<Node>)],
    prescripts: &[(Option<Node>, Option<Node>)],
    font: &FontFace<'_>,
    ctx: &LayoutContext,
    diags: &mut Vec<Diagnostic>,
) -> LayoutBox {
    let base_box = layout_node(base, font, ctx, diags);
    let c = font.constants();
    let size = ctx.font_size;
    let sup_ctx = ctx.for_script(font, false);
    let sub_ctx = ctx.for_script(font, true);
    let space_after = c.space_after_script * size;

    let base_asc = base_box.ascent;
    let base_desc = base_box.descent;
    let base_ic = base_box.italic_correction;

    // Lay out all prescript and postscript pairs first so we can compute a single
    // shared subscript baseline and a single shared superscript baseline (MathML Core §3.4.3).
    let laid_pre: Vec<(Option<LayoutBox>, Option<LayoutBox>)> = prescripts
        .iter()
        .map(|(sub, sup)| {
            (
                sub.as_ref().map(|n| layout_node(n, font, &sub_ctx, diags)),
                sup.as_ref().map(|n| layout_node(n, font, &sup_ctx, diags)),
            )
        })
        .collect();
    let laid_post: Vec<(Option<LayoutBox>, Option<LayoutBox>)> = postscripts
        .iter()
        .map(|(sub, sup)| {
            (
                sub.as_ref().map(|n| layout_node(n, font, &sub_ctx, diags)),
                sup.as_ref().map(|n| layout_node(n, font, &sup_ctx, diags)),
            )
        })
        .collect();

    let mut sup_shift = 0.0_f32;
    let mut sub_shift = 0.0_f32;

    for (sub_b, sup_b) in laid_pre.iter().chain(laid_post.iter()) {
        let mut pair_sup = if let Some(sp) = sup_b {
            let min_shift = if ctx.cramped {
                c.superscript_shift_up_cramped
            } else {
                c.superscript_shift_up
            } * size;
            let from_base = base_asc - c.superscript_baseline_drop_max * size;
            let from_min = c.superscript_bottom_min * size + sp.descent;
            min_shift.max(from_base).max(from_min)
        } else {
            0.0
        };
        let mut pair_sub = if let Some(sb) = sub_b {
            let min_shift = c.subscript_shift_down * size;
            let from_base = base_desc + c.subscript_baseline_drop_min * size;
            let from_max = sb.ascent - c.subscript_top_max * size;
            min_shift.max(from_base).max(from_max)
        } else {
            0.0
        };
        if let (Some(sp), Some(sb)) = (sup_b, sub_b) {
            let gap = (pair_sup - sp.descent) - (sb.ascent - pair_sub);
            let min_gap = c.sub_superscript_gap_min * size;
            if gap < min_gap {
                let needed = min_gap - gap;
                let max_sup_bot = c.superscript_bottom_max_with_subscript * size;
                let sup_bot = pair_sup - sp.descent;
                let can_raise = (max_sup_bot - sup_bot).max(0.0);
                let raise = needed.min(can_raise);
                pair_sup += raise;
                pair_sub += needed - raise;
            }
        }
        sup_shift = sup_shift.max(pair_sup);
        sub_shift = sub_shift.max(pair_sub);
    }

    let mut out = LayoutBox::empty();
    let mut cursor_x = 0.0_f32;

    // Prescripts (right-aligned within each column).
    for (sub_b, sup_b) in laid_pre {
        let col_w = sub_b
            .as_ref()
            .map_or(0.0, |b| b.width)
            .max(sup_b.as_ref().map_or(0.0, |b| b.width));
        if let Some(sb) = sub_b {
            out.push_box(cursor_x + (col_w - sb.width), sub_shift, sb);
        }
        if let Some(sp) = sup_b {
            out.push_box(cursor_x + (col_w - sp.width), -sup_shift, sp);
        }
        cursor_x += col_w + space_after;
    }

    // Base.
    let base_w = base_box.width;
    out.push_box(cursor_x, 0.0, base_box);
    cursor_x += base_w;

    // Postscripts (left-aligned within each column).
    for (idx, (sub_b, sup_b)) in laid_post.into_iter().enumerate() {
        let ic = if idx == 0 { base_ic } else { 0.0 };
        let col_w = sub_b
            .as_ref()
            .map_or(0.0, |b| b.width)
            .max(sup_b.as_ref().map_or(0.0, |b| b.width + ic));
        if let Some(sb) = sub_b {
            out.push_box(cursor_x, sub_shift, sb);
        }
        if let Some(sp) = sup_b {
            out.push_box(cursor_x + ic, -sup_shift, sp);
        }
        cursor_x += col_w + space_after;
    }

    out.width = cursor_x;
    out
}
