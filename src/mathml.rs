use roxmltree::{Document, Node as XmlNode, ParsingOptions};

use crate::error::{Diagnostic, Error, Span};
use crate::ir::{
    AccentKind, ColumnAlign, DisplayStyle, EncloseNotation, Formula, InputKind, Length, LimitsMode,
    MathVariant, Node, OperatorForm, OperatorNode, PaddedDim, RowAlign, ScriptLevelChange,
    TableCell, VisualPaint,
};

const MAX_INPUT_BYTES: usize = 256 * 1024;
const MAX_DEPTH: usize = 128;

pub(crate) fn parse_mathml(input: &str) -> Result<Formula, Error> {
    if input.len() > MAX_INPUT_BYTES {
        return Err(Error::ResourceLimitExceeded(format!(
            "MathML input exceeds {MAX_INPUT_BYTES} bytes"
        )));
    }
    let doc = Document::parse_with_options(
        input,
        ParsingOptions {
            allow_dtd: false,
            nodes_limit: 8192,
            ..ParsingOptions::default()
        },
    )
    .map_err(|e| Error::ParseError {
        message: e.to_string(),
        span: None,
    })?;

    let root_el = doc.root_element();
    let mut diagnostics = Vec::new();
    let display_style_hint = match root_el.attribute("display") {
        Some("block") => Some(DisplayStyle::Display),
        Some("inline") => Some(DisplayStyle::Inline),
        _ => None,
    };
    let alt_text = root_el.attribute("alttext").map(str::to_string);

    let root = lower_element(root_el, 0, &mut diagnostics)?;
    Ok(Formula {
        root,
        input_kind: InputKind::MathMl,
        display_style_hint,
        alt_text,
        diagnostics,
    })
}

fn xml_span(el: XmlNode<'_, '_>) -> Span {
    let r = el.range();
    Span::new(r.start, r.end)
}

fn child_elements<'a, 'd>(el: XmlNode<'a, 'd>) -> Vec<XmlNode<'a, 'd>> {
    el.children().filter(|c| c.is_element()).collect()
}

fn collect_text(el: XmlNode<'_, '_>) -> String {
    let mut out = String::new();
    for c in el.descendants() {
        if c.is_text() {
            if let Some(t) = c.text() {
                out.push_str(t);
            }
        }
    }
    out.trim().to_string()
}

fn parse_variant(s: &str) -> Option<MathVariant> {
    match s.trim() {
        "normal" => Some(MathVariant::Normal),
        "italic" => Some(MathVariant::Italic),
        "bold" => Some(MathVariant::Bold),
        "bold-italic" => Some(MathVariant::BoldItalic),
        "double-struck" => Some(MathVariant::DoubleStruck),
        "fraktur" => Some(MathVariant::Fraktur),
        "script" => Some(MathVariant::Script),
        "sans-serif" => Some(MathVariant::SansSerif),
        "monospace" => Some(MathVariant::Monospace),
        _ => None,
    }
}

fn parse_length_em(s: &str) -> Option<f32> {
    let s = s.trim();
    let v = if let Some(v) = s.strip_suffix("em") {
        v.trim().parse::<f32>().ok()
    } else if let Some(v) = s.strip_suffix("mu") {
        v.trim().parse::<f32>().ok().map(|m| m / 18.0)
    } else if let Some(v) = s.strip_suffix("px") {
        v.trim().parse::<f32>().ok().map(|p| p / 16.0)
    } else if s == "0" {
        Some(0.0)
    } else {
        match s {
            "veryverythinmathspace" => Some(1.0 / 18.0),
            "verythinmathspace" => Some(2.0 / 18.0),
            "thinmathspace" => Some(3.0 / 18.0),
            "mediummathspace" => Some(4.0 / 18.0),
            "thickmathspace" => Some(5.0 / 18.0),
            "verythickmathspace" => Some(6.0 / 18.0),
            "veryverythickmathspace" => Some(7.0 / 18.0),
            _ => None,
        }
    }?;
    v.is_finite().then_some(v)
}

fn parse_bool(s: &str) -> Option<bool> {
    let trimmed = s.trim();
    if trimmed.eq_ignore_ascii_case("true") {
        Some(true)
    } else if trimmed.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    }
}

fn parse_length(s: &str) -> Option<Length> {
    let s = s.trim();
    let len = if let Some(v) = s.strip_suffix("em") {
        v.trim().parse::<f32>().ok().map(Length::Em)
    } else if let Some(v) = s.strip_suffix("mu") {
        v.trim().parse::<f32>().ok().map(|m| Length::Em(m / 18.0))
    } else if let Some(v) = s.strip_suffix("px") {
        v.trim().parse::<f32>().ok().map(Length::Px)
    } else if let Some(v) = s.strip_suffix("pt") {
        v.trim()
            .parse::<f32>()
            .ok()
            .map(|p| Length::Px(p * (96.0 / 72.0)))
    } else if s == "0" {
        Some(Length::Px(0.0))
    } else {
        parse_length_em(s).map(Length::Em)
    }?;
    match len {
        Length::Em(v) | Length::Px(v) if v.is_finite() => Some(len),
        _ => None,
    }
}

fn parse_col_align(tok: &str) -> ColumnAlign {
    match tok.trim() {
        "left" => ColumnAlign::Left,
        "right" => ColumnAlign::Right,
        _ => ColumnAlign::Center,
    }
}

fn parse_row_align(tok: &str) -> RowAlign {
    match tok.trim() {
        "top" => RowAlign::Top,
        "bottom" => RowAlign::Bottom,
        "center" => RowAlign::Center,
        "axis" => RowAlign::Axis,
        _ => RowAlign::Baseline,
    }
}

fn parse_span_count(s: &str) -> usize {
    s.trim()
        .parse::<usize>()
        .ok()
        .filter(|&n| n >= 1)
        .unwrap_or(1)
        .min(64)
}

fn parse_script_level(s: &str) -> Option<ScriptLevelChange> {
    let t = s.trim();
    if let Some(rest) = t.strip_prefix('+') {
        rest.parse::<i8>().ok().map(ScriptLevelChange::Delta)
    } else if let Some(rest) = t.strip_prefix('-') {
        rest.parse::<i8>()
            .ok()
            .and_then(|v| v.checked_neg())
            .map(ScriptLevelChange::Delta)
    } else {
        t.parse::<u8>().ok().map(ScriptLevelChange::Absolute)
    }
}

fn parse_mathsize(s: &str) -> Option<Length> {
    let t = s.trim();
    match t {
        "small" => Some(Length::Em(0.75)),
        "normal" => Some(Length::Em(1.0)),
        "big" => Some(Length::Em(1.5)),
        _ => {
            if let Some(pct) = t.strip_suffix('%') {
                let v = pct.trim().parse::<f32>().ok()?;
                (v.is_finite() && v > 0.0).then_some(Length::Em(v / 100.0))
            } else {
                parse_length(t).filter(|len| match *len {
                    Length::Em(v) | Length::Px(v) => v.is_finite() && v > 0.0,
                })
            }
        }
    }
}

fn parse_padded_dim(
    attr_name: &str,
    s: &str,
    span: Option<Span>,
    diags: &mut Vec<Diagnostic>,
) -> Option<PaddedDim> {
    let t = s.trim();
    let parsed = if let Some(rest) = t.strip_prefix('+') {
        parse_length(rest).map(PaddedDim::Add)
    } else if let Some(rest) = t.strip_prefix('-') {
        parse_length(rest).map(|len| match len {
            Length::Em(v) => PaddedDim::Add(Length::Em(-v)),
            Length::Px(v) => PaddedDim::Add(Length::Px(-v)),
        })
    } else {
        parse_length(t).map(PaddedDim::Set)
    };
    if parsed.is_none() && !t.is_empty() {
        diags.push(Diagnostic::unsupported(
            format!("unsupported <mpadded> {attr_name} value '{t}'"),
            span,
        ));
    }
    parsed
}

fn parse_padded_offset(
    attr_name: &str,
    s: &str,
    span: Option<Span>,
    diags: &mut Vec<Diagnostic>,
) -> Length {
    let t = s.trim();
    if let Some(len) = parse_length(t) {
        len
    } else {
        if !t.is_empty() {
            diags.push(Diagnostic::unsupported(
                format!("unsupported <mpadded> {attr_name} value '{t}'"),
                span,
            ));
        }
        Length::Px(0.0)
    }
}

fn lower_element(
    el: XmlNode<'_, '_>,
    depth: usize,
    diags: &mut Vec<Diagnostic>,
) -> Result<Node, Error> {
    if depth > MAX_DEPTH {
        return Err(Error::ResourceLimitExceeded(format!(
            "MathML nesting depth exceeds {MAX_DEPTH}"
        )));
    }
    let span = Some(xml_span(el));
    let tag = el.tag_name().name();

    let mut node = lower_element_inner(el, depth, diags)?;
    if tag != "mstyle" {
        if let Some(color) = el.attribute("mathcolor").map(str::to_string) {
            node = Node::Styled {
                content: Box::new(node),
                display_style: None,
                variant: None,
                color: Some(color),
                font_size: None,
                script_level: None,
                tex_class: None,
                span,
            };
        }
    }
    if let Some(bg) = el.attribute("mathbackground").map(str::to_string) {
        node = Node::Background {
            content: Box::new(node),
            color: bg,
            span,
        };
    }
    Ok(node)
}

fn lower_element_inner(
    el: XmlNode<'_, '_>,
    depth: usize,
    diags: &mut Vec<Diagnostic>,
) -> Result<Node, Error> {
    let span = Some(xml_span(el));
    let tag = el.tag_name().name();

    match tag {
        "math" | "mrow" => lower_row_elements(&child_elements(el), depth + 1, diags),
        "mi" => Ok(Node::Ident {
            text: collect_text(el),
            variant: el.attribute("mathvariant").and_then(parse_variant),
            span,
        }),
        "mn" => Ok(Node::Number {
            text: collect_text(el),
            span,
        }),
        "mtext" => Ok(Node::Text {
            text: collect_text(el),
            span,
        }),
        "mo" => {
            let text = collect_text(el);
            let form = match el.attribute("form") {
                Some("prefix") => Some(OperatorForm::Prefix),
                Some("infix") => Some(OperatorForm::Infix),
                Some("postfix") => Some(OperatorForm::Postfix),
                _ => None,
            };
            Ok(Node::Operator(OperatorNode {
                text,
                form,
                tex_class: None,
                lspace_em: el.attribute("lspace").and_then(parse_length_em),
                rspace_em: el.attribute("rspace").and_then(parse_length_em),
                stretchy: el.attribute("stretchy").and_then(parse_bool),
                largeop: el.attribute("largeop").and_then(parse_bool),
                movablelimits: el.attribute("movablelimits").and_then(parse_bool),
                span,
            }))
        }
        "mfrac" => {
            let children = child_elements(el);
            if children.len() < 2 {
                return Err(Error::ParseError {
                    message: "<mfrac> requires 2 children".to_string(),
                    span,
                });
            }
            let num = lower_element(children[0], depth + 1, diags)?;
            let den = lower_element(children[1], depth + 1, diags)?;
            let line_thickness_em = el.attribute("linethickness").and_then(parse_length_em);
            Ok(Node::Fraction {
                num: Box::new(num),
                den: Box::new(den),
                line_thickness_em,
                span,
            })
        }
        "msqrt" => {
            let inner = lower_row_elements(&child_elements(el), depth + 1, diags)?;
            Ok(Node::Radical {
                radicand: Box::new(inner),
                index: None,
                span,
            })
        }
        "mroot" => {
            let children = child_elements(el);
            if children.len() < 2 {
                return Err(Error::ParseError {
                    message: "<mroot> requires 2 children".to_string(),
                    span,
                });
            }
            let radicand = lower_element(children[0], depth + 1, diags)?;
            let index = lower_element(children[1], depth + 1, diags)?;
            Ok(Node::Radical {
                radicand: Box::new(radicand),
                index: Some(Box::new(index)),
                span,
            })
        }
        "msub" => {
            let children = child_elements(el);
            if children.len() < 2 {
                return Err(Error::ParseError {
                    message: "<msub> requires 2 children".to_string(),
                    span,
                });
            }
            Ok(Node::Scripts {
                base: Box::new(lower_element(children[0], depth + 1, diags)?),
                sub: Some(Box::new(lower_element(children[1], depth + 1, diags)?)),
                sup: None,
                limits: LimitsMode::Side,
                accent: false,
                accentunder: false,
                span,
            })
        }
        "msup" => {
            let children = child_elements(el);
            if children.len() < 2 {
                return Err(Error::ParseError {
                    message: "<msup> requires 2 children".to_string(),
                    span,
                });
            }
            Ok(Node::Scripts {
                base: Box::new(lower_element(children[0], depth + 1, diags)?),
                sub: None,
                sup: Some(Box::new(lower_element(children[1], depth + 1, diags)?)),
                limits: LimitsMode::Side,
                accent: false,
                accentunder: false,
                span,
            })
        }
        "msubsup" => {
            let children = child_elements(el);
            if children.len() < 3 {
                return Err(Error::ParseError {
                    message: "<msubsup> requires 3 children".to_string(),
                    span,
                });
            }
            Ok(Node::Scripts {
                base: Box::new(lower_element(children[0], depth + 1, diags)?),
                sub: Some(Box::new(lower_element(children[1], depth + 1, diags)?)),
                sup: Some(Box::new(lower_element(children[2], depth + 1, diags)?)),
                limits: LimitsMode::Side,
                accent: false,
                accentunder: false,
                span,
            })
        }
        "munder" => {
            let children = child_elements(el);
            if children.len() < 2 {
                return Err(Error::ParseError {
                    message: "<munder> requires 2 children".to_string(),
                    span,
                });
            }
            let base = lower_element(children[0], depth + 1, diags)?;
            let under = lower_element(children[1], depth + 1, diags)?;
            let accentunder = el.attribute("accentunder").and_then(parse_bool);
            if let Some((op_node, paint)) = stretchy_horizontal_base(&base) {
                return Ok(Node::StretchyOp {
                    op: op_node,
                    over: None,
                    under: Some(Box::new(under)),
                    accent: false,
                    accentunder: accentunder.unwrap_or(false),
                    paint,
                    span,
                });
            }
            if let Some((kind, stretchy, paint)) = extract_under_accent(&under, accentunder) {
                return Ok(Node::Accent {
                    base: Box::new(base),
                    kind,
                    stretchy,
                    paint,
                    span,
                });
            }
            let limits = infer_underover_limits(&base);
            Ok(Node::Scripts {
                base: Box::new(base),
                sub: Some(Box::new(under)),
                sup: None,
                limits,
                accent: false,
                accentunder: accentunder.unwrap_or(false),
                span,
            })
        }
        "mover" => {
            let children = child_elements(el);
            if children.len() < 2 {
                return Err(Error::ParseError {
                    message: "<mover> requires 2 children".to_string(),
                    span,
                });
            }
            let base = lower_element(children[0], depth + 1, diags)?;
            let over = lower_element(children[1], depth + 1, diags)?;
            let accent_attr = el.attribute("accent").and_then(parse_bool);
            if let Some((op_node, paint)) = stretchy_horizontal_base(&base) {
                return Ok(Node::StretchyOp {
                    op: op_node,
                    over: Some(Box::new(over)),
                    under: None,
                    accent: accent_attr.unwrap_or(false),
                    accentunder: false,
                    paint,
                    span,
                });
            }
            if let Some((kind, stretchy, paint)) = extract_over_accent(&over, accent_attr) {
                return Ok(Node::Accent {
                    base: Box::new(base),
                    kind,
                    stretchy,
                    paint,
                    span,
                });
            }
            let limits = infer_underover_limits(&base);
            Ok(Node::Scripts {
                base: Box::new(base),
                sub: None,
                sup: Some(Box::new(over)),
                limits,
                accent: accent_attr.unwrap_or(false),
                accentunder: false,
                span,
            })
        }
        "munderover" => {
            let children = child_elements(el);
            if children.len() < 3 {
                return Err(Error::ParseError {
                    message: "<munderover> requires 3 children".to_string(),
                    span,
                });
            }
            let base = lower_element(children[0], depth + 1, diags)?;
            let under = lower_element(children[1], depth + 1, diags)?;
            let over = lower_element(children[2], depth + 1, diags)?;
            let accent_attr = el.attribute("accent").and_then(parse_bool);
            let accentunder_attr = el.attribute("accentunder").and_then(parse_bool);
            if let Some((op_node, paint)) = stretchy_horizontal_base(&base) {
                return Ok(Node::StretchyOp {
                    op: op_node,
                    over: Some(Box::new(over)),
                    under: Some(Box::new(under)),
                    accent: accent_attr.unwrap_or(false),
                    accentunder: accentunder_attr.unwrap_or(false),
                    paint,
                    span,
                });
            }
            let over_acc = extract_over_accent(&over, accent_attr);
            let under_acc = extract_under_accent(&under, accentunder_attr);
            match (under_acc, over_acc) {
                (Some((uk, us, upaint)), Some((ok, os, opaint))) => {
                    // Apply over-accent to the original base first so dtls & topAccentAttachment
                    // see the bare base glyph, then attach the under-accent.
                    let inner = Node::Accent {
                        base: Box::new(base),
                        kind: ok,
                        stretchy: os,
                        paint: opaint,
                        span,
                    };
                    return Ok(Node::Accent {
                        base: Box::new(inner),
                        kind: uk,
                        stretchy: us,
                        paint: upaint,
                        span,
                    });
                }
                (None, Some((ok, os, opaint))) => {
                    // Apply over-accent directly to base so dtls & topAccentAttachment work,
                    // then attach the underscript below.
                    let limits = infer_underover_limits(&base);
                    let accented = Node::Accent {
                        base: Box::new(base),
                        kind: ok,
                        stretchy: os,
                        paint: opaint,
                        span,
                    };
                    return Ok(Node::Scripts {
                        base: Box::new(accented),
                        sub: Some(Box::new(under)),
                        sup: None,
                        limits,
                        accent: false,
                        accentunder: accentunder_attr.unwrap_or(false),
                        span,
                    });
                }
                (Some((uk, us, upaint)), None) => {
                    let limits = infer_underover_limits(&base);
                    let accented = Node::Accent {
                        base: Box::new(base),
                        kind: uk,
                        stretchy: us,
                        paint: upaint,
                        span,
                    };
                    return Ok(Node::Scripts {
                        base: Box::new(accented),
                        sub: None,
                        sup: Some(Box::new(over)),
                        limits,
                        accent: accent_attr.unwrap_or(false),
                        accentunder: false,
                        span,
                    });
                }
                (None, None) => {}
            }
            let limits = infer_underover_limits(&base);
            Ok(Node::Scripts {
                base: Box::new(base),
                sub: Some(Box::new(under)),
                sup: Some(Box::new(over)),
                limits,
                accent: accent_attr.unwrap_or(false),
                accentunder: accentunder_attr.unwrap_or(false),
                span,
            })
        }
        "mfenced" => {
            let open = el.attribute("open").unwrap_or("(").to_string();
            let close = el.attribute("close").unwrap_or(")").to_string();
            let seps: Vec<char> = el
                .attribute("separators")
                .unwrap_or(",")
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect();
            let children = child_elements(el);
            let mut items = Vec::new();
            for (i, child) in children.into_iter().enumerate() {
                if i > 0 && !seps.is_empty() {
                    let sep_ch = seps.get(i - 1).or_else(|| seps.last()).copied().unwrap_or(',');
                    items.push(Node::Operator(OperatorNode::simple(
                        sep_ch.to_string(),
                        span,
                    )));
                }
                items.push(lower_element(child, depth + 1, diags)?);
            }
            Ok(Node::Fenced {
                open: Some(open),
                close: Some(close),
                open_paint: VisualPaint::default(),
                close_paint: VisualPaint::default(),
                content: Box::new(Node::Row(items)),
                span,
            })
        }
        "mtable" => {
            let col_aligns: Vec<ColumnAlign> = el
                .attribute("columnalign")
                .map(|s| s.split_whitespace().map(parse_col_align).collect())
                .unwrap_or_default();
            let row_aligns: Vec<RowAlign> = el
                .attribute("rowalign")
                .map(|s| s.split_whitespace().map(parse_row_align).collect())
                .unwrap_or_default();
            let mut rows = Vec::new();
            let mut row_col_aligns = Vec::new();
            let mut row_backgrounds = Vec::new();
            for row_el in child_elements(el) {
                if row_el.tag_name().name() == "mtr" {
                    let r_col_aligns: Vec<ColumnAlign> = row_el
                        .attribute("columnalign")
                        .map(|s| s.split_whitespace().map(parse_col_align).collect())
                        .unwrap_or_default();
                    let row_align_override = row_el.attribute("rowalign").map(parse_row_align);
                    let row_color = row_el.attribute("mathcolor").map(str::to_string);
                    let row_bg = row_el
                        .attribute("mathbackground")
                        .filter(|s| !s.trim().eq_ignore_ascii_case("transparent"))
                        .map(str::to_string);
                    let mut cells = Vec::new();
                    for cell_el in child_elements(row_el)
                        .into_iter()
                        .filter(|e| e.tag_name().name() == "mtd")
                    {
                        let cell_span = Some(xml_span(cell_el));
                        let mut content =
                            lower_row_elements(&child_elements(cell_el), depth + 2, diags)?;
                        if let Some(color) = cell_el
                            .attribute("mathcolor")
                            .map(str::to_string)
                            .or_else(|| row_color.clone())
                        {
                            content = Node::Styled {
                                content: Box::new(content),
                                display_style: None,
                                variant: None,
                                color: Some(color),
                                font_size: None,
                                script_level: None,
                                tex_class: None,
                                span: cell_span,
                            };
                        }
                        let cell_bg = cell_el
                            .attribute("mathbackground")
                            .filter(|s| !s.trim().eq_ignore_ascii_case("transparent"))
                            .map(str::to_string);
                        let col_align = cell_el.attribute("columnalign").map(parse_col_align);
                        let row_align = cell_el
                            .attribute("rowalign")
                            .map(parse_row_align)
                            .or(row_align_override);
                        let colspan = cell_el
                            .attribute("columnspan")
                            .map(parse_span_count)
                            .unwrap_or(1);
                        let rowspan = cell_el
                            .attribute("rowspan")
                            .map(parse_span_count)
                            .unwrap_or(1);
                        cells.push(TableCell {
                            content,
                            col_align,
                            row_align,
                            colspan,
                            rowspan,
                            background: cell_bg,
                        });
                    }
                    rows.push(cells);
                    row_col_aligns.push(r_col_aligns);
                    row_backgrounds.push(row_bg);
                }
            }
            Ok(Node::Table {
                rows,
                col_aligns,
                row_col_aligns,
                row_aligns,
                row_backgrounds,
                hlines: Vec::new(),
                is_aligned: false,
                display_cells: false,
                span,
            })
        }
        "mspace" => Ok(Node::Space {
            width: el
                .attribute("width")
                .and_then(parse_length)
                .unwrap_or(Length::Px(0.0)),
            height: el
                .attribute("height")
                .and_then(parse_length)
                .unwrap_or(Length::Px(0.0)),
            depth: el
                .attribute("depth")
                .and_then(parse_length)
                .unwrap_or(Length::Px(0.0)),
            span,
        }),
        "mphantom" => Ok(Node::Phantom {
            content: Box::new(lower_row_elements(&child_elements(el), depth + 1, diags)?),
            span,
        }),
        "mstyle" => {
            let display_style = el.attribute("displaystyle").and_then(parse_bool).map(|b| {
                if b {
                    DisplayStyle::Display
                } else {
                    DisplayStyle::Inline
                }
            });
            let variant = el.attribute("mathvariant").and_then(parse_variant);
            let color = el.attribute("mathcolor").map(str::to_string);
            let font_size = el
                .attribute("mathsize")
                .or_else(|| el.attribute("fontsize"))
                .and_then(parse_mathsize);
            let script_level = el.attribute("scriptlevel").and_then(parse_script_level);
            Ok(Node::Styled {
                content: Box::new(lower_row_elements(&child_elements(el), depth + 1, diags)?),
                display_style,
                variant,
                color,
                font_size,
                script_level,
                tex_class: None,
                span,
            })
        }
        "semantics" => {
            let children = child_elements(el);
            if let Some(first) = children.first() {
                lower_element(*first, depth + 1, diags)
            } else {
                Ok(Node::Row(Vec::new()))
            }
        }
        "mpadded" => {
            let content = lower_row_elements(&child_elements(el), depth + 1, diags)?;
            Ok(Node::Padded {
                content: Box::new(content),
                width: el
                    .attribute("width")
                    .and_then(|v| parse_padded_dim("width", v, span, diags)),
                height: el
                    .attribute("height")
                    .and_then(|v| parse_padded_dim("height", v, span, diags)),
                depth: el
                    .attribute("depth")
                    .and_then(|v| parse_padded_dim("depth", v, span, diags)),
                lspace: el
                    .attribute("lspace")
                    .map(|v| parse_padded_offset("lspace", v, span, diags))
                    .unwrap_or(Length::Px(0.0)),
                voffset: el
                    .attribute("voffset")
                    .map(|v| parse_padded_offset("voffset", v, span, diags))
                    .unwrap_or(Length::Px(0.0)),
                span,
            })
        }
        "menclose" => {
            let content = lower_row_elements(&child_elements(el), depth + 1, diags)?;
            let notation_attr = el.attribute("notation").unwrap_or("longdiv");
            let mut notations = Vec::new();
            let mut has_radical = false;
            for tok in notation_attr.split_whitespace() {
                match tok {
                    "box" => notations.push(EncloseNotation::Box),
                    "roundedbox" => {
                        diags.push(Diagnostic::approximate(
                            "<menclose notation='roundedbox'> rendered as rectangular box",
                            span,
                        ));
                        notations.push(EncloseNotation::Box);
                    }
                    "top" => notations.push(EncloseNotation::Top),
                    "bottom" => notations.push(EncloseNotation::Bottom),
                    "left" => notations.push(EncloseNotation::Left),
                    "right" => notations.push(EncloseNotation::Right),
                    "horizontalstrike" => notations.push(EncloseNotation::HorizontalStrike),
                    "updiagonalstrike" => notations.push(EncloseNotation::UpDiagonalStrike),
                    "downdiagonalstrike" => notations.push(EncloseNotation::DownDiagonalStrike),
                    "actuarial" => notations.push(EncloseNotation::Actuarial),
                    "radical" => has_radical = true,
                    other => {
                        diags.push(Diagnostic::unsupported(
                            format!("unsupported <menclose> notation '{other}'"),
                            span,
                        ));
                    }
                }
            }
            if has_radical && notations.is_empty() {
                Ok(Node::Radical {
                    radicand: Box::new(content),
                    index: None,
                    span,
                })
            } else {
                let inner = if has_radical {
                    Node::Radical {
                        radicand: Box::new(content),
                        index: None,
                        span,
                    }
                } else {
                    content
                };
                Ok(Node::Enclose {
                    content: Box::new(inner),
                    notations,
                    span,
                })
            }
        }
        "mmultiscripts" => {
            let children = child_elements(el);
            if children.is_empty() || children[0].tag_name().name() == "mprescripts" {
                diags.push(Diagnostic::unsupported(
                    "malformed <mmultiscripts>: missing base child",
                    span,
                ));
                return lower_row_elements(&children, depth + 1, diags);
            }
            // Validate <mmultiscripts> structure per MathML Core §3.4.3:
            // at most one <mprescripts/>, and both postscripts and prescripts must have even count.
            let prescript_positions: Vec<usize> = children[1..]
                .iter()
                .enumerate()
                .filter_map(|(idx, c)| (c.tag_name().name() == "mprescripts").then_some(idx + 1))
                .collect();
            let (post_slice, pre_slice) = match prescript_positions.as_slice() {
                [] => (&children[1..], &[][..]),
                [pos] => (&children[1..*pos], &children[*pos + 1..]),
                _ => {
                    diags.push(Diagnostic::unsupported(
                        "malformed <mmultiscripts>: multiple <mprescripts/> elements",
                        span,
                    ));
                    return lower_row_elements(&children, depth + 1, diags);
                }
            };
            if post_slice.len() % 2 != 0 || pre_slice.len() % 2 != 0 {
                diags.push(Diagnostic::unsupported(
                    "malformed <mmultiscripts>: odd number of script children",
                    span,
                ));
                return lower_row_elements(&children, depth + 1, diags);
            }

            let base = lower_element(children[0], depth + 1, diags)?;
            let mut lower_pairs = |slice: &[XmlNode<'_, '_>]| -> Result<Vec<(Option<Node>, Option<Node>)>, Error> {
                let mut pairs = Vec::with_capacity(slice.len() / 2);
                for pair in slice.chunks_exact(2) {
                    let sub = if pair[0].tag_name().name() == "none" {
                        None
                    } else {
                        Some(lower_element(pair[0], depth + 1, diags)?)
                    };
                    let sup = if pair[1].tag_name().name() == "none" {
                        None
                    } else {
                        Some(lower_element(pair[1], depth + 1, diags)?)
                    };
                    pairs.push((sub, sup));
                }
                Ok(pairs)
            };
            let postscripts = lower_pairs(post_slice)?;
            let prescripts = lower_pairs(pre_slice)?;
            Ok(Node::Multiscripts {
                base: Box::new(base),
                postscripts,
                prescripts,
                span,
            })
        }
        "none" => Ok(Node::Row(Vec::new())),
        other => {
            diags.push(Diagnostic::unsupported(
                format!("unsupported MathML element <{other}>"),
                span,
            ));
            lower_row_elements(&child_elements(el), depth + 1, diags)
        }
    }
}

fn unwrap_visual_wrappers(mut node: &Node) -> &Node {
    loop {
        match node {
            Node::Styled {
                content,
                display_style: None,
                variant: None,
                font_size: None,
                script_level: None,
                ..
            }
            | Node::Background { content, .. } => node = content,
            _ => return node,
        }
    }
}

fn unwrap_visual_paint(mut node: &Node) -> (&Node, VisualPaint) {
    let mut paint = VisualPaint::default();
    loop {
        match node {
            Node::Styled {
                content,
                display_style: None,
                variant: None,
                font_size: None,
                script_level: None,
                color,
                ..
            } => {
                if let Some(c) = color {
                    paint.color = Some(c.clone());
                }
                node = content;
            }
            Node::Background { content, color, .. } => {
                paint.background = Some(color.clone());
                node = content;
            }
            _ => return (node, paint),
        }
    }
}

fn infer_underover_limits(base: &Node) -> LimitsMode {
    if let Node::Operator(op) = unwrap_visual_wrappers(base) {
        if let Some(movable) = op.movablelimits {
            return if movable {
                LimitsMode::Movable
            } else {
                LimitsMode::AboveBelow
            };
        }
        if matches!(op.text.as_str(), "\u{2211}" | "\u{220F}") {
            return LimitsMode::Movable;
        }
    }
    LimitsMode::AboveBelow
}

fn is_stretchy_fence_open(node: &Node) -> Option<(String, VisualPaint)> {
    let (inner, paint) = unwrap_visual_paint(node);
    if let Node::Operator(op) = inner {
        if op.stretchy != Some(false)
            && matches!(op.text.as_str(), "(" | "[" | "{" | "|" | "\u{27E8}")
        {
            return Some((op.text.clone(), paint));
        }
    }
    None
}

fn is_stretchy_fence_close(node: &Node) -> Option<(String, VisualPaint)> {
    let (inner, paint) = unwrap_visual_paint(node);
    if let Node::Operator(op) = inner {
        if op.stretchy != Some(false)
            && matches!(op.text.as_str(), ")" | "]" | "}" | "|" | "\u{27E9}")
        {
            return Some((op.text.clone(), paint));
        }
    }
    None
}

fn lower_row_elements(
    children: &[XmlNode<'_, '_>],
    depth: usize,
    diags: &mut Vec<Diagnostic>,
) -> Result<Node, Error> {
    let mut nodes = Vec::with_capacity(children.len());
    for c in children {
        nodes.push(lower_element(*c, depth, diags)?);
    }
    // Recognize MathML Core fenced mrow: <mrow><mo>(</mo> ... <mo>)</mo></mrow>
    if nodes.len() >= 3 {
        if let (Some((open, open_paint)), Some((close, close_paint))) = (
            is_stretchy_fence_open(&nodes[0]),
            is_stretchy_fence_close(&nodes[nodes.len() - 1]),
        ) {
            let middle = nodes[1..nodes.len() - 1].to_vec();
            return Ok(Node::Fenced {
                open: Some(open),
                close: Some(close),
                open_paint,
                close_paint,
                content: Box::new(Node::Row(middle)),
                span: None,
            });
        }
    }
    if nodes.len() == 1 {
        Ok(nodes.into_iter().next().unwrap())
    } else {
        Ok(Node::Row(nodes))
    }
}

fn stretchy_horizontal_base(node: &Node) -> Option<(OperatorNode, VisualPaint)> {
    let (inner, paint) = unwrap_visual_paint(node);
    if let Node::Operator(op) = inner {
        if op.stretchy != Some(false) {
            let mut chars = op.text.trim().chars();
            if let (Some(ch), None) = (chars.next(), chars.next()) {
                if matches!(
                    ch,
                    '\u{2192}'
                        | '\u{2190}'
                        | '\u{2194}'
                        | '\u{21D2}'
                        | '\u{21D0}'
                        | '\u{21D4}'
                        | '\u{27F6}'
                        | '\u{27F5}'
                        | '\u{27F7}'
                ) {
                    return Some((op.clone(), paint));
                }
            }
        }
    }
    None
}

fn extract_under_accent(
    node: &Node,
    accentunder_attr: Option<bool>,
) -> Option<(AccentKind, bool, VisualPaint)> {
    if accentunder_attr == Some(false) {
        return None;
    }
    let (inner, paint) = unwrap_visual_paint(node);
    let Node::Operator(op) = inner else {
        return None;
    };
    let text = op.text.trim();
    match text {
        "_" | "\u{0332}" | "\u{2017}" => {
            if op.stretchy == Some(false) {
                Some((AccentKind::UnderGlyph('_'), false, paint))
            } else {
                Some((AccentKind::Underbar, true, paint))
            }
        }
        _ if accentunder_attr == Some(true) => {
            let mut chars = text.chars();
            if let (Some(ch), None) = (chars.next(), chars.next()) {
                Some((
                    AccentKind::UnderGlyph(ch),
                    op.stretchy.unwrap_or(false),
                    paint,
                ))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn extract_over_accent(
    node: &Node,
    accent_attr: Option<bool>,
) -> Option<(AccentKind, bool, VisualPaint)> {
    if accent_attr == Some(false) {
        return None;
    }
    let (inner, paint) = unwrap_visual_paint(node);
    let Node::Operator(op) = inner else {
        return None;
    };
    let text = op.text.trim();
    match text {
        "\u{00AF}" | "\u{203E}" | "\u{0305}" => {
            if op.stretchy == Some(false) {
                Some((AccentKind::Glyph('\u{0304}'), false, paint))
            } else {
                Some((AccentKind::Overbar, true, paint))
            }
        }
        "^" | "\u{02C6}" | "\u{0302}" => {
            let stretchy = op.stretchy.unwrap_or(false);
            Some((AccentKind::Glyph('\u{0302}'), stretchy, paint))
        }
        "~" | "\u{02DC}" | "\u{0303}" => {
            let stretchy = op.stretchy.unwrap_or(false);
            Some((AccentKind::Glyph('\u{0303}'), stretchy, paint))
        }
        "\u{0304}" => Some((AccentKind::Glyph('\u{0304}'), op.stretchy.unwrap_or(false), paint)),
        "\u{02D9}" | "\u{0307}" => Some((AccentKind::Glyph('\u{0307}'), false, paint)),
        "\u{2192}" | "\u{20D7}" if accent_attr == Some(true) => {
            Some((AccentKind::Glyph('\u{20D7}'), op.stretchy.unwrap_or(false), paint))
        }
        _ if accent_attr == Some(true) => {
            let mut chars = text.chars();
            if let (Some(ch), None) = (chars.next(), chars.next()) {
                Some((AccentKind::Glyph(ch), op.stretchy.unwrap_or(false), paint))
            } else {
                None
            }
        }
        _ => None,
    }
}
