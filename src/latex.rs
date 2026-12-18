use crate::error::{Diagnostic, Error, Span};
use crate::ir::{
    AccentKind, ColumnAlign, DisplayStyle, EncloseNotation, Formula, InputKind, Length, LimitsMode,
    MathVariant, Node, OperatorNode, PaddedDim, ScriptLevelChange, TableCell, VisualPaint, TexAtomClass,
};

const MAX_INPUT_BYTES: usize = 64 * 1024;
const MAX_DEPTH: usize = 64;

pub(crate) fn parse_latex(input: &str) -> Result<Formula, Error> {
    if input.len() > MAX_INPUT_BYTES {
        return Err(Error::ResourceLimitExceeded(format!(
            "LaTeX input exceeds {MAX_INPUT_BYTES} bytes"
        )));
    }
    let mut parser = Parser {
        src: input,
        pos: 0,
        diags: Vec::new(),
    };
    let root = parser.parse_sequence(0, None)?;
    Ok(Formula {
        root,
        input_kind: InputKind::Latex,
        display_style_hint: None,
        alt_text: None,
        diagnostics: parser.diags,
    })
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
    diags: Vec<Diagnostic>,
}

impl<'a> Parser<'a> {
    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn starts_with_end_cmd(&self) -> bool {
        let rest = self.rest();
        if let Some(after) = rest.strip_prefix("\\end") {
            !after.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        } else {
            false
        }
    }

    fn skip_ws(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_whitespace() {
                self.bump();
            } else {
                break;
            }
        }
    }

    fn parse_sequence(&mut self, depth: usize, stop: Option<&str>) -> Result<Node, Error> {
        if depth > MAX_DEPTH {
            return Err(Error::ResourceLimitExceeded(format!(
                "LaTeX nesting depth exceeds {MAX_DEPTH}"
            )));
        }
        let mut nodes = Vec::new();
        loop {
            self.skip_ws();
            let Some(ch) = self.peek() else {
                break;
            };
            if stop == Some("}") && ch == '}' {
                break;
            }
            if stop == Some("]") && ch == ']' {
                break;
            }
            if stop == Some("\\right") && self.rest().starts_with("\\right") {
                break;
            }
            if stop == Some("cell")
                && (ch == '&'
                    || self.rest().starts_with("\\\\")
                    || self.starts_with_end_cmd())
            {
                break;
            }
            if stop == Some("substack") && (ch == '}' || self.rest().starts_with("\\\\")) {
                break;
            }
            nodes.push(self.parse_scripted(depth, stop)?);
        }
        if nodes.len() == 1 {
            Ok(nodes.into_iter().next().unwrap())
        } else {
            Ok(Node::Row(nodes))
        }
    }

    fn parse_scripted(&mut self, depth: usize, stop: Option<&str>) -> Result<Node, Error> {
        let start = self.pos;
        let base = self.parse_atom(depth, stop)?;
        let mut explicit_limits: Option<LimitsMode> = None;
        let mut sub: Option<Node> = None;
        let mut sup: Option<Node> = None;

        loop {
            self.skip_ws();
            if self.rest().starts_with("\\limits") {
                self.pos += "\\limits".len();
                explicit_limits = Some(LimitsMode::AboveBelow);
            } else if self.rest().starts_with("\\nolimits") {
                self.pos += "\\nolimits".len();
                explicit_limits = Some(LimitsMode::Side);
            } else if self.peek() == Some('_') {
                self.bump();
                sub = Some(self.parse_arg(depth + 1)?);
            } else if self.peek() == Some('^') {
                self.bump();
                sup = Some(self.parse_arg(depth + 1)?);
            } else {
                break;
            }
        }

        if sub.is_some() || sup.is_some() {
            let limits = explicit_limits.unwrap_or_else(|| {
                if let Node::Operator(op) = &base {
                    if op.movablelimits == Some(true) {
                        return LimitsMode::Movable;
                    }
                }
                if let Node::Accent {
                    kind: AccentKind::Glyph('\u{23DE}') | AccentKind::UnderGlyph('\u{23DF}'),
                    ..
                } = &base
                {
                    return LimitsMode::AboveBelow;
                }
                LimitsMode::Side
            });
            Ok(Node::Scripts {
                base: Box::new(base),
                sub: sub.map(Box::new),
                sup: sup.map(Box::new),
                limits,
                accent: false,
                accentunder: false,
                span: Some(Span::new(start, self.pos)),
            })
        } else {
            Ok(base)
        }
    }

    fn parse_arrow_accent(
        &mut self,
        depth: usize,
        span: Option<Span>,
        kind: AccentKind,
    ) -> Result<Node, Error> {
        Ok(Node::Accent {
            paint: VisualPaint::default(),
            base: Box::new(self.parse_arg(depth + 1)?),
            kind,
            stretchy: true,
            span,
        })
    }

    fn parse_arg(&mut self, depth: usize) -> Result<Node, Error> {
        self.skip_ws();
        let start = self.pos;
        if self.peek() == Some('{') {
            self.bump();
            let node = self.parse_sequence(depth + 1, Some("}"))?;
            self.skip_ws();
            if self.peek() == Some('}') {
                self.bump();
                Ok(node)
            } else {
                Err(Error::ParseError {
                    message: "unclosed '{'".to_string(),
                    span: Some(Span::new(start, self.pos)),
                })
            }
        } else {
            match self.peek() {
                None => Err(Error::ParseError {
                    message: "expected argument, found end of input".to_string(),
                    span: Some(Span::new(start, self.pos)),
                }),
                Some(ch @ ('}' | '_' | '^' | '&')) => Err(Error::ParseError {
                    message: format!("expected argument, found '{ch}'"),
                    span: Some(Span::new(start, self.pos + ch.len_utf8())),
                }),
                Some(ch) if ch.is_ascii_digit() => {
                    self.bump();
                    Ok(Node::Number {
                        text: ch.to_string(),
                        span: Some(Span::new(start, self.pos)),
                    })
                }
                Some(_) => self.parse_atom(depth + 1, None),
            }
        }
    }

    fn parse_raw_braced(&mut self) -> Result<String, Error> {
        self.skip_ws();
        if self.peek() != Some('{') {
            return Err(Error::ParseError {
                message: "expected '{'".to_string(),
                span: Some(Span::new(self.pos, self.pos)),
            });
        }
        self.bump();
        let start = self.pos;
        let mut depth = 1usize;
        while let Some(c) = self.bump() {
            if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
                if depth == 0 {
                    return Ok(self.src[start..self.pos - 1].to_string());
                }
            }
        }
        Err(Error::ParseError {
            message: "unclosed '{'".to_string(),
            span: Some(Span::new(start, self.pos)),
        })
    }

    fn parse_atom(&mut self, depth: usize, stop: Option<&str>) -> Result<Node, Error> {
        self.skip_ws();
        let start = self.pos;
        let Some(ch) = self.peek() else {
            return Ok(Node::Row(Vec::new()));
        };

        if ch == '{' {
            self.bump();
            let inner = self.parse_sequence(depth + 1, Some("}"))?;
            self.skip_ws();
            if self.peek() == Some('}') {
                self.bump();
            }
            return Ok(Node::Styled {
                content: Box::new(inner),
                display_style: None,
                variant: None,
                color: None,
                font_size: None,
                script_level: None,
                tex_class: Some(TexAtomClass::Ord),
                span: Some(Span::new(start, self.pos)),
            });
        }

        if ch == '\\' {
            return self.parse_command(depth, stop);
        }

        if ch.is_ascii_digit() {
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() || c == '.' {
                    self.bump();
                } else {
                    break;
                }
            }
            return Ok(Node::Number {
                text: self.src[start..self.pos].to_string(),
                span: Some(Span::new(start, self.pos)),
            });
        }

        if ch.is_ascii_alphabetic() {
            self.bump();
            return Ok(Node::Ident {
                text: ch.to_string(),
                variant: None,
                span: Some(Span::new(start, self.pos)),
            });
        }

        self.bump();
        let span = Some(Span::new(start, self.pos));
        let (text, tex_class) = match ch {
            '+' => ("+".to_string(), TexAtomClass::Bin),
            '-' => ("\u{2212}".to_string(), TexAtomClass::Bin),
            '=' | '<' | '>' => (ch.to_string(), TexAtomClass::Rel),
            '(' | '[' => (ch.to_string(), TexAtomClass::Open),
            ')' | ']' => (ch.to_string(), TexAtomClass::Close),
            ',' | ';' => (ch.to_string(), TexAtomClass::Punct),
            _ => (ch.to_string(), TexAtomClass::Ord),
        };
        let mut op = OperatorNode::simple(text, span);
        op.tex_class = Some(tex_class);
        Ok(Node::Operator(op))
    }

    fn parse_delimiter(&mut self) -> Result<Option<String>, Error> {
        self.skip_ws();
        let start = self.pos;
        let Some(ch) = self.peek() else {
            return Err(Error::ParseError {
                message: "expected delimiter".to_string(),
                span: Some(Span::new(start, self.pos)),
            });
        };
        if ch == '.' {
            self.bump();
            return Ok(None);
        }
        if ch == '\\' {
            self.bump();
            let cmd_start = self.pos;
            let Some(c) = self.peek() else {
                return Err(Error::ParseError {
                    message: "expected delimiter after '\\'".to_string(),
                    span: Some(Span::new(start, self.pos)),
                });
            };
            if c.is_ascii_alphabetic() {
                while let Some(k) = self.peek() {
                    if k.is_ascii_alphabetic() {
                        self.bump();
                    } else {
                        break;
                    }
                }
                let name = &self.src[cmd_start..self.pos];
                let delim = match name {
                    "langle" => "\u{27E8}",
                    "rangle" => "\u{27E9}",
                    "lceil" => "\u{2308}",
                    "rceil" => "\u{2309}",
                    "lfloor" => "\u{230A}",
                    "rfloor" => "\u{230B}",
                    "lvert" | "rvert" | "vert" => "|",
                    "lVert" | "rVert" | "Vert" => "\u{2016}",
                    "backslash" => "\\",
                    "lbrace" => "{",
                    "rbrace" => "}",
                    _ => {
                        return Err(Error::ParseError {
                            message: format!("unknown delimiter '\\{name}'"),
                            span: Some(Span::new(start, self.pos)),
                        });
                    }
                };
                return Ok(Some(delim.to_string()));
            } else {
                self.bump();
                let delim = match c {
                    '{' => "{",
                    '}' => "}",
                    '|' => "\u{2016}",
                    _ => {
                        return Err(Error::ParseError {
                            message: format!("invalid delimiter '\\{c}'"),
                            span: Some(Span::new(start, self.pos)),
                        });
                    }
                };
                return Ok(Some(delim.to_string()));
            }
        }
        if matches!(
            ch,
            '(' | ')'
                | '['
                | ']'
                | '|'
                | '/'
                | '<'
                | '>'
                | '\u{27E8}'
                | '\u{27E9}'
                | '\u{2308}'
                | '\u{2309}'
                | '\u{230A}'
                | '\u{230B}'
                | '\u{2016}'
        ) {
            self.bump();
            return Ok(Some(ch.to_string()));
        }
        Err(Error::ParseError {
            message: format!("invalid delimiter '{ch}'"),
            span: Some(Span::new(start, self.pos)),
        })
    }

    fn parse_command(&mut self, depth: usize, stop: Option<&str>) -> Result<Node, Error> {
        let start = self.pos;
        self.bump(); // consume '\'
        let name_start = self.pos;
        if let Some(c) = self.peek() {
            if c.is_ascii_alphabetic() {
                while let Some(k) = self.peek() {
                    if k.is_ascii_alphabetic() {
                        self.bump();
                    } else {
                        break;
                    }
                }
            } else {
                self.bump();
            }
        }
        let name = &self.src[name_start..self.pos];
        let span = Some(Span::new(start, self.pos));

        match name {
            "frac" => {
                let num = self.parse_arg(depth + 1)?;
                let den = self.parse_arg(depth + 1)?;
                Ok(Node::Fraction {
                    num: Box::new(num),
                    den: Box::new(den),
                    line_thickness_em: None,
                    span,
                })
            }
            "binom" => {
                let num = self.parse_arg(depth + 1)?;
                let den = self.parse_arg(depth + 1)?;
                let frac = Node::Fraction {
                    num: Box::new(num),
                    den: Box::new(den),
                    line_thickness_em: Some(0.0),
                    span,
                };
                Ok(Node::Fenced {
                    open: Some("(".to_string()),
                    close: Some(")".to_string()),
                    open_paint: VisualPaint::default(),
                    close_paint: VisualPaint::default(),
                    content: Box::new(frac),
                    span,
                })
            }
            "boxed" => {
                let content = self.parse_arg(depth + 1)?;
                let styled = Node::Styled {
                    content: Box::new(content),
                    display_style: Some(DisplayStyle::Display),
                    variant: None,
                    color: None,
                    font_size: None,
                    script_level: None,
                    tex_class: None,
                    span,
                };
                Ok(Node::Enclose {
                    content: Box::new(styled),
                    notations: vec![EncloseNotation::Box],
                    span,
                })
            }
            "cancel" => {
                let content = self.parse_arg(depth + 1)?;
                Ok(Node::Enclose {
                    content: Box::new(content),
                    notations: vec![EncloseNotation::UpDiagonalStrike],
                    span,
                })
            }
            "substack" => {
                self.skip_ws();
                if self.peek() != Some('{') {
                    return Err(Error::ParseError {
                        message: "\\substack requires '{...}'".to_string(),
                        span,
                    });
                }
                self.bump(); // consume '{'
                let mut rows = Vec::new();
                loop {
                    let row_node = self.parse_sequence(depth + 1, Some("substack"))?;
                    self.skip_ws();
                    if self.rest().starts_with("\\\\") {
                        self.pos += 2;
                        rows.push(vec![row_node]);
                        self.skip_ws();
                        if self.peek() == Some('}') {
                            self.bump();
                            break;
                        }
                    } else if self.peek() == Some('}') {
                        self.bump();
                        rows.push(vec![row_node]);
                        break;
                    } else {
                        return Err(Error::ParseError {
                            message: "unclosed '{' in \\substack".to_string(),
                            span: Some(Span::new(start, self.pos)),
                        });
                    }
                }
                Ok(Node::Table {
                    rows: rows
                        .into_iter()
                        .map(|r| r.into_iter().map(TableCell::simple).collect())
                        .collect(),
                    col_aligns: vec![ColumnAlign::Center],
                    row_col_aligns: Vec::new(),
                    row_aligns: Vec::new(),
                    row_backgrounds: Vec::new(),
                    hlines: Vec::new(),
                    is_aligned: false,
                    display_cells: false,
                    span: Some(Span::new(start, self.pos)),
                })
            }
            "sqrt" => {
                self.skip_ws();
                let index = if self.peek() == Some('[') {
                    self.bump();
                    let idx_start = self.pos;
                    while let Some(c) = self.peek() {
                        if c == ']' {
                            break;
                        }
                        self.bump();
                    }
                    let idx_src = &self.src[idx_start..self.pos];
                    if self.peek() == Some(']') {
                        self.bump();
                    }
                    let mut sub_parser = Parser {
                        src: idx_src,
                        pos: 0,
                        diags: Vec::new(),
                    };
                    let idx_node = sub_parser.parse_sequence(depth + 1, None)?;
                    self.diags.extend(sub_parser.diags);
                    Some(Box::new(idx_node))
                } else {
                    None
                };
                let radicand = self.parse_arg(depth + 1)?;
                Ok(Node::Radical {
                    radicand: Box::new(radicand),
                    index,
                    span,
                })
            }
            "hat" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    paint: VisualPaint::default(),
                    base: Box::new(base),
                    kind: AccentKind::Glyph('\u{0302}'),
                    stretchy: false,
                    span,
                })
            }
            "widehat" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    paint: VisualPaint::default(),
                    base: Box::new(base),
                    kind: AccentKind::Glyph('\u{0302}'),
                    stretchy: true,
                    span,
                })
            }
            "tilde" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    paint: VisualPaint::default(),
                    base: Box::new(base),
                    kind: AccentKind::Glyph('\u{0303}'),
                    stretchy: false,
                    span,
                })
            }
            "widetilde" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    paint: VisualPaint::default(),
                    base: Box::new(base),
                    kind: AccentKind::Glyph('\u{0303}'),
                    stretchy: true,
                    span,
                })
            }
            "bar" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    paint: VisualPaint::default(),
                    base: Box::new(base),
                    kind: AccentKind::Glyph('\u{0304}'),
                    stretchy: false,
                    span,
                })
            }
            "dot" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    paint: VisualPaint::default(),
                    base: Box::new(base),
                    kind: AccentKind::Glyph('\u{0307}'),
                    stretchy: false,
                    span,
                })
            }
            "vec" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    paint: VisualPaint::default(),
                    base: Box::new(base),
                    kind: AccentKind::Glyph('\u{20D7}'),
                    stretchy: false,
                    span,
                })
            }
            "overleftarrow" => {
                self.parse_arrow_accent(depth, span, AccentKind::Glyph('\u{2190}'))
            }
            "overrightarrow" => {
                self.parse_arrow_accent(depth, span, AccentKind::Glyph('\u{2192}'))
            }
            "overleftrightarrow" => {
                self.parse_arrow_accent(depth, span, AccentKind::Glyph('\u{2194}'))
            }
            "underleftarrow" => {
                self.parse_arrow_accent(depth, span, AccentKind::UnderGlyph('\u{2190}'))
            }
            "underrightarrow" => {
                self.parse_arrow_accent(depth, span, AccentKind::UnderGlyph('\u{2192}'))
            }
            "underleftrightarrow" => {
                self.parse_arrow_accent(depth, span, AccentKind::UnderGlyph('\u{2194}'))
            }
            "overline" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    paint: VisualPaint::default(),
                    base: Box::new(base),
                    kind: AccentKind::Overbar,
                    stretchy: true,
                    span,
                })
            }
            "underline" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    paint: VisualPaint::default(),
                    base: Box::new(base),
                    kind: AccentKind::Underbar,
                    stretchy: true,
                    span,
                })
            }
            "uwave" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    paint: VisualPaint::default(),
                    base: Box::new(base),
                    kind: AccentKind::WavyUnderbar,
                    stretchy: true,
                    span,
                })
            }
            "mathring" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    paint: VisualPaint::default(),
                    base: Box::new(base),
                    kind: AccentKind::Glyph('\u{030A}'),
                    stretchy: false,
                    span,
                })
            }
            "overbrace" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    paint: VisualPaint::default(),
                    base: Box::new(base),
                    kind: AccentKind::Glyph('\u{23DE}'),
                    stretchy: true,
                    span,
                })
            }
            "underbrace" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    paint: VisualPaint::default(),
                    base: Box::new(base),
                    kind: AccentKind::UnderGlyph('\u{23DF}'),
                    stretchy: true,
                    span,
                })
            }
            "AA" => Ok(Node::Text {
                text: "\u{00C5}".to_string(),
                span,
            }),
            "vert" => Ok(Node::Operator(OperatorNode {
                stretchy: Some(true),
                ..OperatorNode::simple("|", span)
            })),
            "lvert" => Ok(Node::Operator(OperatorNode {
                tex_class: Some(TexAtomClass::Open),
                stretchy: Some(true),
                ..OperatorNode::simple("|", span)
            })),
            "rvert" => Ok(Node::Operator(OperatorNode {
                tex_class: Some(TexAtomClass::Close),
                stretchy: Some(true),
                ..OperatorNode::simple("|", span)
            })),
            "Vert" => Ok(Node::Operator(OperatorNode {
                stretchy: Some(true),
                ..OperatorNode::simple("\u{2016}", span)
            })),
            "lVert" => Ok(Node::Operator(OperatorNode {
                tex_class: Some(TexAtomClass::Open),
                stretchy: Some(true),
                ..OperatorNode::simple("\u{2016}", span)
            })),
            "rVert" => Ok(Node::Operator(OperatorNode {
                tex_class: Some(TexAtomClass::Close),
                stretchy: Some(true),
                ..OperatorNode::simple("\u{2016}", span)
            })),
            "xrightarrow" | "xleftarrow" => {
                self.skip_ws();
                let under = if self.peek() == Some('[') {
                    let bracket_start = self.pos;
                    self.bump();
                    let under_node = self.parse_sequence(depth + 1, Some("]"))?;
                    if self.peek() == Some(']') {
                        self.bump();
                    } else {
                        return Err(Error::ParseError {
                            message: "unclosed '[' in stretchy arrow optional argument".to_string(),
                            span: Some(Span::new(bracket_start, self.pos)),
                        });
                    }
                    match &under_node {
                        Node::Row(items) if items.is_empty() => None,
                        _ => Some(Box::new(under_node)),
                    }
                } else {
                    None
                };
                self.skip_ws();
                if self.peek().is_none() {
                    return Err(Error::ParseError {
                        message: format!("\\{name} requires an overscript argument"),
                        span,
                    });
                }
                let over_node = self.parse_arg(depth + 1)?;
                let over = match &over_node {
                    Node::Row(items) if items.is_empty() => None,
                    _ => Some(Box::new(over_node)),
                };
                let op_text = if name == "xrightarrow" {
                    "\u{2192}"
                } else {
                    "\u{2190}"
                };
                let mut op = OperatorNode::simple(op_text, span);
                op.tex_class = Some(TexAtomClass::Rel);
                Ok(Node::StretchyOp {
                    paint: VisualPaint::default(),
                    op,
                    over,
                    under,
                    accent: false,
                    accentunder: false,
                    span,
                })
            }
            "left" => {
                let open = self.parse_delimiter()?;
                let content = self.parse_sequence(depth + 1, Some("\\right"))?;
                let close = if self.rest().starts_with("\\right") {
                    self.pos += "\\right".len();
                    self.parse_delimiter()?
                } else {
                    None
                };
                Ok(Node::Fenced {
                    open,
                    close,
                    open_paint: VisualPaint::default(),
                    close_paint: VisualPaint::default(),
                    content: Box::new(content),
                    span: Some(Span::new(start, self.pos)),
                })
            }
            "begin" => self.parse_environment(depth, start),
            "text" => {
                let txt = self.parse_raw_braced()?;
                Ok(Node::Text { text: txt, span })
            }
            "mathrm" => Ok(Node::Styled {
                content: Box::new(self.parse_arg(depth + 1)?),
                display_style: None,
                variant: Some(MathVariant::Normal),
                color: None,
                font_size: None,
                script_level: None,
                tex_class: None,
                span,
            }),
            "operatorname" => Ok(Node::Styled {
                content: Box::new(self.parse_arg(depth + 1)?),
                display_style: None,
                variant: Some(MathVariant::Normal),
                color: None,
                font_size: None,
                script_level: None,
                tex_class: Some(TexAtomClass::Op),
                span,
            }),
            "mathbf" => Ok(Node::Styled {
                content: Box::new(self.parse_arg(depth + 1)?),
                display_style: None,
                variant: Some(MathVariant::Bold),
                color: None,
                font_size: None,
                script_level: None,
                tex_class: None,
                span,
            }),
            "mathit" => Ok(Node::Styled {
                content: Box::new(self.parse_arg(depth + 1)?),
                display_style: None,
                variant: Some(MathVariant::Italic),
                color: None,
                font_size: None,
                script_level: None,
                tex_class: None,
                span,
            }),
            "boldsymbol" | "bm" => Ok(Node::Styled {
                content: Box::new(self.parse_arg(depth + 1)?),
                display_style: None,
                variant: Some(MathVariant::BoldItalic),
                color: None,
                font_size: None,
                script_level: None,
                tex_class: None,
                span,
            }),
            "mathbb" => Ok(Node::Styled {
                content: Box::new(self.parse_arg(depth + 1)?),
                display_style: None,
                variant: Some(MathVariant::DoubleStruck),
                color: None,
                font_size: None,
                script_level: None,
                tex_class: None,
                span,
            }),
            "mathcal" | "mathscr" => Ok(Node::Styled {
                content: Box::new(self.parse_arg(depth + 1)?),
                display_style: None,
                variant: Some(MathVariant::Script),
                color: None,
                font_size: None,
                script_level: None,
                tex_class: None,
                span,
            }),
            "mathfrak" => Ok(Node::Styled {
                content: Box::new(self.parse_arg(depth + 1)?),
                display_style: None,
                variant: Some(MathVariant::Fraktur),
                color: None,
                font_size: None,
                script_level: None,
                tex_class: None,
                span,
            }),
            "mathsf" => Ok(Node::Styled {
                content: Box::new(self.parse_arg(depth + 1)?),
                display_style: None,
                variant: Some(MathVariant::SansSerif),
                color: None,
                font_size: None,
                script_level: None,
                tex_class: None,
                span,
            }),
            "mathtt" => Ok(Node::Styled {
                content: Box::new(self.parse_arg(depth + 1)?),
                display_style: None,
                variant: Some(MathVariant::Monospace),
                color: None,
                font_size: None,
                script_level: None,
                tex_class: None,
                span,
            }),
            "textcolor" => {
                let color = self.parse_raw_braced()?;
                let content = self.parse_arg(depth + 1)?;
                Ok(Node::Styled {
                    content: Box::new(content),
                    display_style: None,
                    variant: None,
                    color: Some(color),
                    font_size: None,
                    script_level: None,
                    tex_class: None,
                    span,
                })
            }
            "color" => {
                let color = self.parse_raw_braced()?;
                let content = self.parse_sequence(depth + 1, stop.or(Some("}")))?;
                Ok(Node::Styled {
                    content: Box::new(content),
                    display_style: None,
                    variant: None,
                    color: Some(color),
                    font_size: None,
                    script_level: None,
                    tex_class: None,
                    span,
                })
            }
            "overset" | "stackrel" => {
                let over = self.parse_arg(depth + 1)?;
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Scripts {
                    base: Box::new(base),
                    sub: None,
                    sup: Some(Box::new(over)),
                    limits: LimitsMode::AboveBelow,
                    accent: false,
                    accentunder: false,
                    span,
                })
            }
            "underset" => {
                let under = self.parse_arg(depth + 1)?;
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Scripts {
                    base: Box::new(base),
                    sub: Some(Box::new(under)),
                    sup: None,
                    limits: LimitsMode::AboveBelow,
                    accent: false,
                    accentunder: false,
                    span,
                })
            }
            "phantom" => {
                let content = self.parse_arg(depth + 1)?;
                Ok(Node::Phantom {
                    content: Box::new(content),
                    span,
                })
            }
            "hphantom" => {
                let content = self.parse_arg(depth + 1)?;
                Ok(Node::Padded {
                    content: Box::new(Node::Phantom {
                        content: Box::new(content),
                        span,
                    }),
                    width: None,
                    height: Some(PaddedDim::Set(Length::Px(0.0))),
                    depth: Some(PaddedDim::Set(Length::Px(0.0))),
                    lspace: Length::Px(0.0),
                    voffset: Length::Px(0.0),
                    span,
                })
            }
            "vphantom" => {
                let content = self.parse_arg(depth + 1)?;
                Ok(Node::Padded {
                    content: Box::new(Node::Phantom {
                        content: Box::new(content),
                        span,
                    }),
                    width: Some(PaddedDim::Set(Length::Px(0.0))),
                    height: None,
                    depth: None,
                    lspace: Length::Px(0.0),
                    voffset: Length::Px(0.0),
                    span,
                })
            }
            "hspace" => {
                let raw = self.parse_raw_braced()?;
                let width = parse_tex_length(&raw).unwrap_or_else(|| {
                    self.diags.push(Diagnostic::unsupported(
                        format!("unsupported \\hspace length '{raw}'"),
                        span,
                    ));
                    Length::Px(0.0)
                });
                Ok(Node::Space {
                    width,
                    height: Length::Px(0.0),
                    depth: Length::Px(0.0),
                    span,
                })
            }
            "big" | "bigl" | "bigr" | "bigm" | "Big" | "Bigl" | "Bigr" | "Bigm" | "bigg"
            | "biggl" | "biggr" | "biggm" | "Bigg" | "Biggl" | "Biggr" | "Biggm" => {
                let target_em = if name.starts_with("Bigg") {
                    2.6
                } else if name.starts_with("bigg") {
                    2.1
                } else if name.starts_with("Big") {
                    1.6
                } else {
                    1.2
                };
                let delim = self.parse_delimiter()?;
                let tc = if name.ends_with('l') {
                    Some(TexAtomClass::Open)
                } else if name.ends_with('r') {
                    Some(TexAtomClass::Close)
                } else if name.ends_with('m') {
                    Some(TexAtomClass::Rel)
                } else {
                    Some(TexAtomClass::Ord)
                };
                let spacer = Node::Space {
                    width: Length::Px(0.0),
                    height: Length::Em(target_em * 0.65),
                    depth: Length::Em(target_em * 0.35),
                    span,
                };
                let fenced = Node::Fenced {
                    open: delim,
                    close: None,
                    open_paint: VisualPaint::default(),
                    close_paint: VisualPaint::default(),
                    content: Box::new(spacer),
                    span,
                };
                Ok(Node::Styled {
                    content: Box::new(fenced),
                    display_style: None,
                    variant: None,
                    color: None,
                    font_size: None,
                    script_level: None,
                    tex_class: tc,
                    span,
                })
            }
            "displaystyle" => Ok(Node::Styled {
                content: Box::new(self.parse_sequence(depth + 1, stop.or(Some("}")))?),
                display_style: Some(DisplayStyle::Display),
                variant: None,
                color: None,
                font_size: None,
                script_level: None,
                tex_class: None,
                span,
            }),
            "textstyle" => Ok(Node::Styled {
                content: Box::new(self.parse_sequence(depth + 1, stop.or(Some("}")))?),
                display_style: Some(DisplayStyle::Inline),
                variant: None,
                color: None,
                font_size: None,
                script_level: None,
                tex_class: None,
                span,
            }),
            "!" => Ok(Node::Space {
                width: Length::Em(-3.0 / 18.0),
                height: Length::Px(0.0),
                depth: Length::Px(0.0),
                span,
            }),
            "," => Ok(Node::Space {
                width: Length::Em(3.0 / 18.0),
                height: Length::Px(0.0),
                depth: Length::Px(0.0),
                span,
            }),
            ":" => Ok(Node::Space {
                width: Length::Em(4.0 / 18.0),
                height: Length::Px(0.0),
                depth: Length::Px(0.0),
                span,
            }),
            ";" => Ok(Node::Space {
                width: Length::Em(5.0 / 18.0),
                height: Length::Px(0.0),
                depth: Length::Px(0.0),
                span,
            }),
            " " => Ok(Node::Space {
                width: Length::Em(0.25),
                height: Length::Px(0.0),
                depth: Length::Px(0.0),
                span,
            }),
            "quad" => Ok(Node::Space {
                width: Length::Em(1.0),
                height: Length::Px(0.0),
                depth: Length::Px(0.0),
                span,
            }),
            "qquad" => Ok(Node::Space {
                width: Length::Em(2.0),
                height: Length::Px(0.0),
                depth: Length::Px(0.0),
                span,
            }),
            "sum" => Ok(large_op("\u{2211}", true, span)),
            "prod" => Ok(large_op("\u{220F}", true, span)),
            "coprod" => Ok(large_op("\u{2210}", true, span)),
            "int" => Ok(large_op("\u{222B}", false, span)),
            "iint" => Ok(large_op("\u{222C}", false, span)),
            "iiint" => Ok(large_op("\u{222D}", false, span)),
            "oint" => Ok(large_op("\u{222E}", false, span)),
            "bigcup" => Ok(large_op("\u{22C3}", true, span)),
            "bigcap" => Ok(large_op("\u{22C2}", true, span)),
            "bigoplus" => Ok(large_op("\u{2A01}", true, span)),
            "bigotimes" => Ok(large_op("\u{2A02}", true, span)),
            "pm" => Ok(bin_op("\u{00B1}", span)),
            "mp" => Ok(bin_op("\u{2213}", span)),
            "times" => Ok(bin_op("\u{00D7}", span)),
            "div" => Ok(bin_op("\u{00F7}", span)),
            "cdot" => Ok(bin_op("\u{00B7}", span)),
            "ast" => Ok(bin_op("\u{2217}", span)),
            "star" => Ok(bin_op("\u{22C6}", span)),
            "circ" => Ok(bin_op("\u{2218}", span)),
            "bullet" => Ok(bin_op("\u{2219}", span)),
            "oplus" => Ok(bin_op("\u{2295}", span)),
            "otimes" => Ok(bin_op("\u{2297}", span)),
            "cup" => Ok(bin_op("\u{222A}", span)),
            "cap" => Ok(bin_op("\u{2229}", span)),
            "setminus" => Ok(bin_op("\u{2216}", span)),
            "wedge" | "land" => Ok(bin_op("\u{2227}", span)),
            "vee" | "lor" => Ok(bin_op("\u{2228}", span)),
            "leq" | "le" => Ok(rel_op("\u{2264}", span)),
            "geq" | "ge" => Ok(rel_op("\u{2265}", span)),
            "neq" | "ne" => Ok(rel_op("\u{2260}", span)),
            "equiv" => Ok(rel_op("\u{2261}", span)),
            "approx" => Ok(rel_op("\u{2248}", span)),
            "sim" => Ok(rel_op("\u{223C}", span)),
            "simeq" => Ok(rel_op("\u{2243}", span)),
            "cong" => Ok(rel_op("\u{2245}", span)),
            "propto" => Ok(rel_op("\u{221D}", span)),
            "ll" => Ok(rel_op("\u{226A}", span)),
            "gg" => Ok(rel_op("\u{226B}", span)),
            "subset" => Ok(rel_op("\u{2282}", span)),
            "supset" => Ok(rel_op("\u{2283}", span)),
            "subseteq" => Ok(rel_op("\u{2286}", span)),
            "supseteq" => Ok(rel_op("\u{2287}", span)),
            "in" => Ok(rel_op("\u{2208}", span)),
            "notin" => Ok(rel_op("\u{2209}", span)),
            "ni" => Ok(rel_op("\u{220B}", span)),
            "perp" => Ok(rel_op("\u{22A5}", span)),
            "parallel" => Ok(rel_op("\u{2225}", span)),
            "mid" => Ok(rel_op("\u{2223}", span)),
            "models" => Ok(rel_op("\u{22A8}", span)),
            "vdash" => Ok(rel_op("\u{22A2}", span)),
            "dashv" => Ok(rel_op("\u{22A3}", span)),
            "to" | "rightarrow" => Ok(rel_op("\u{2192}", span)),
            "leftarrow" | "gets" => Ok(rel_op("\u{2190}", span)),
            "leftrightarrow" => Ok(rel_op("\u{2194}", span)),
            "Rightarrow" | "implies" => Ok(rel_op("\u{21D2}", span)),
            "Leftarrow" => Ok(rel_op("\u{21D0}", span)),
            "Leftrightarrow" | "iff" => Ok(rel_op("\u{21D4}", span)),
            "mapsto" => Ok(rel_op("\u{21A6}", span)),
            "longmapsto" => Ok(rel_op("\u{27FC}", span)),
            "uparrow" => Ok(rel_op("\u{2191}", span)),
            "downarrow" => Ok(rel_op("\u{2193}", span)),
            "updownarrow" => Ok(rel_op("\u{2195}", span)),
            "infty" => Ok(ord_sym("\u{221E}", span)),
            "forall" => Ok(ord_sym("\u{2200}", span)),
            "exists" => Ok(ord_sym("\u{2203}", span)),
            "nexists" => Ok(ord_sym("\u{2204}", span)),
            "neg" | "lnot" => Ok(ord_sym("\u{00AC}", span)),
            "emptyset" | "varnothing" => Ok(ord_sym("\u{2205}", span)),
            "partial" => Ok(ord_sym("\u{2202}", span)),
            "nabla" => Ok(ord_sym("\u{2207}", span)),
            "angle" => Ok(ord_sym("\u{2220}", span)),
            "triangle" => Ok(ord_sym("\u{25B3}", span)),
            "square" => Ok(ord_sym("\u{25A1}", span)),
            "dots" | "ldots" => Ok(ord_sym("\u{2026}", span)),
            "cdots" => Ok(ord_sym("\u{22EF}", span)),
            "vdots" => Ok(ord_sym("\u{22EE}", span)),
            "ddots" => Ok(ord_sym("\u{22F1}", span)),
            "prime" => Ok(ord_sym("\u{2032}", span)),
            "hbar" => Ok(ord_sym("\u{210F}", span)),
            "ell" => Ok(ord_sym("\u{2113}", span)),
            "Re" => Ok(ord_sym("\u{211C}", span)),
            "Im" => Ok(ord_sym("\u{2111}", span)),
            "aleph" => Ok(ord_sym("\u{2135}", span)),
            "top" => Ok(ord_sym("\u{22A4}", span)),
            "bot" => Ok(ord_sym("\u{22A5}", span)),
            "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "arcsin" | "arccos" | "arctan"
            | "sinh" | "cosh" | "tanh" | "log" | "ln" | "lg" | "exp" | "arg" | "deg" | "dim"
            | "hom" | "ker" | "bmod" => {
                let mut op = OperatorNode::simple(name, span);
                op.tex_class = Some(TexAtomClass::Op);
                Ok(Node::Operator(op))
            }
            "lim" | "limsup" | "liminf" | "sup" | "inf" | "max" | "min" | "det" | "gcd"
            | "Pr" => Ok(large_op(name, true, span)),
            "{" => {
                let mut op = OperatorNode::simple("{", span);
                op.tex_class = Some(TexAtomClass::Open);
                Ok(Node::Operator(op))
            }
            "}" => {
                let mut op = OperatorNode::simple("}", span);
                op.tex_class = Some(TexAtomClass::Close);
                Ok(Node::Operator(op))
            }
            _ => {
                if let Some(greek) = lookup_greek(name) {
                    return Ok(Node::Ident {
                        text: greek.to_string(),
                        variant: None,
                        span,
                    });
                }
                self.diags.push(Diagnostic::unsupported(
                    format!("unsupported LaTeX command \\{name}"),
                    span,
                ));
                Ok(Node::Text {
                    text: name.to_string(),
                    span,
                })
            }
        }
    }

    fn parse_environment(&mut self, depth: usize, start: usize) -> Result<Node, Error> {
        let env = self.parse_raw_braced()?;
        let is_aligned = matches!(env.as_str(), "aligned" | "align" | "align*" | "split");
        let col_aligns = if env == "array" {
            let spec = self.parse_raw_braced()?;
            spec.chars()
                .filter_map(|c| match c {
                    'l' => Some(ColumnAlign::Left),
                    'c' => Some(ColumnAlign::Center),
                    'r' => Some(ColumnAlign::Right),
                    _ => None,
                })
                .collect()
        } else if env == "cases" {
            vec![ColumnAlign::Left, ColumnAlign::Left]
        } else {
            Vec::new()
        };

        let mut rows = Vec::new();
        let mut hlines = Vec::new();
        let mut current_row = Vec::new();
        loop {
            if current_row.is_empty() {
                loop {
                    self.skip_ws();
                    if self.rest().starts_with("\\hline")
                        && !self.rest()["\\hline".len()..]
                            .chars()
                            .next()
                            .is_some_and(|c| c.is_ascii_alphabetic())
                    {
                        self.pos += "\\hline".len();
                        hlines.push(rows.len());
                    } else {
                        break;
                    }
                }
            }
            self.skip_ws();
            if current_row.is_empty() && self.starts_with_end_cmd() {
                self.pos += "\\end".len();
                let end_env = self.parse_raw_braced()?;
                if end_env != env {
                    return Err(Error::ParseError {
                        message: format!(
                            "mismatched environment: \\begin{{{env}}} closed by \\end{{{end_env}}}"
                        ),
                        span: Some(Span::new(start, self.pos)),
                    });
                }
                break;
            }
            let cell = self.parse_sequence(depth + 1, Some("cell"))?;
            current_row.push(TableCell::simple(cell));
            self.skip_ws();
            if self.peek() == Some('&') {
                self.bump();
            } else if self.rest().starts_with("\\\\") {
                self.pos += 2;
                rows.push(std::mem::take(&mut current_row));
                self.skip_ws();
                if self.starts_with_end_cmd() {
                    self.pos += "\\end".len();
                    let end_env = self.parse_raw_braced()?;
                    if end_env != env {
                        return Err(Error::ParseError {
                            message: format!(
                                "mismatched environment: \\begin{{{env}}} closed by \\end{{{end_env}}}"
                            ),
                            span: Some(Span::new(start, self.pos)),
                        });
                    }
                    break;
                }
            } else if self.starts_with_end_cmd() {
                self.pos += "\\end".len();
                let end_env = self.parse_raw_braced()?;
                if end_env != env {
                    return Err(Error::ParseError {
                        message: format!(
                            "mismatched environment: \\begin{{{env}}} closed by \\end{{{end_env}}}"
                        ),
                        span: Some(Span::new(start, self.pos)),
                    });
                }
                rows.push(current_row);
                break;
            } else {
                return Err(Error::ParseError {
                    message: format!("unclosed environment \\begin{{{env}}}"),
                    span: Some(Span::new(start, self.pos)),
                });
            }
        }

        let span = Some(Span::new(start, self.pos));
        let display_cells = is_aligned || matches!(env.as_str(), "gather" | "gather*");
        let table = Node::Table {
            row_backgrounds: Vec::new(),
            rows,
            col_aligns,
            row_col_aligns: Vec::new(),
            row_aligns: Vec::new(),
            hlines,
            is_aligned,
            display_cells,
            span,
        };
        match env.as_str() {
            "pmatrix" => Ok(Node::Fenced {
                open: Some("(".to_string()),
                close: Some(")".to_string()),
                open_paint: VisualPaint::default(),
                    close_paint: VisualPaint::default(),
                    content: Box::new(table),
                span,
            }),
            "bmatrix" => Ok(Node::Fenced {
                open: Some("[".to_string()),
                close: Some("]".to_string()),
                open_paint: VisualPaint::default(),
                    close_paint: VisualPaint::default(),
                    content: Box::new(table),
                span,
            }),
            "Bmatrix" => Ok(Node::Fenced {
                open_paint: VisualPaint::default(),
                close_paint: VisualPaint::default(),
                open: Some("{".to_string()),
                close: Some("}".to_string()),
                content: Box::new(table),
                span,
            }),
            "vmatrix" => Ok(Node::Fenced {
                open: Some("|".to_string()),
                close: Some("|".to_string()),
                open_paint: VisualPaint::default(),
                    close_paint: VisualPaint::default(),
                    content: Box::new(table),
                span,
            }),
            "Vmatrix" => Ok(Node::Fenced {
                open_paint: VisualPaint::default(),
                close_paint: VisualPaint::default(),
                open: Some("\u{2016}".to_string()),
                close: Some("\u{2016}".to_string()),
                content: Box::new(table),
                span,
            }),
            "cases" => Ok(Node::Fenced {
                open: Some("{".to_string()),
                close: None,
                open_paint: VisualPaint::default(),
                    close_paint: VisualPaint::default(),
                    content: Box::new(table),
                span,
            }),
            "smallmatrix" => Ok(Node::Styled {
                content: Box::new(table),
                display_style: Some(DisplayStyle::Inline),
                variant: None,
                color: None,
                font_size: None,
                script_level: Some(ScriptLevelChange::Absolute(1)),
                tex_class: None,
                span,
            }),
            "gather" | "gather*" => Ok(Node::Styled {
                content: Box::new(table),
                display_style: Some(DisplayStyle::Display),
                variant: None,
                color: None,
                font_size: None,
                script_level: None,
                tex_class: None,
                span,
            }),
            _ => Ok(table),
        }
    }
}

fn large_op(text: &str, movablelimits: bool, span: Option<Span>) -> Node {
    let mut op = OperatorNode::simple(text, span);
    op.tex_class = Some(TexAtomClass::Op);
    op.largeop = Some(true);
    op.movablelimits = Some(movablelimits);
    Node::Operator(op)
}

fn bin_op(text: &str, span: Option<Span>) -> Node {
    let mut op = OperatorNode::simple(text, span);
    op.tex_class = Some(TexAtomClass::Bin);
    Node::Operator(op)
}

fn rel_op(text: &str, span: Option<Span>) -> Node {
    let mut op = OperatorNode::simple(text, span);
    op.tex_class = Some(TexAtomClass::Rel);
    Node::Operator(op)
}

fn ord_sym(text: &str, span: Option<Span>) -> Node {
    Node::Ident {
        text: text.to_string(),
        variant: Some(MathVariant::Normal),
        span,
    }
}

fn parse_tex_length(s: &str) -> Option<Length> {
    let t = s.trim();
    let len = if let Some(v) = t.strip_suffix("em") {
        v.trim().parse::<f32>().ok().map(Length::Em)
    } else if let Some(v) = t.strip_suffix("mu") {
        v.trim().parse::<f32>().ok().map(|m| Length::Em(m / 18.0))
    } else if let Some(v) = t.strip_suffix("px") {
        v.trim().parse::<f32>().ok().map(Length::Px)
    } else if let Some(v) = t.strip_suffix("pt") {
        v.trim()
            .parse::<f32>()
            .ok()
            .map(|p| Length::Px(p * (96.0 / 72.0)))
    } else if t == "0" {
        Some(Length::Px(0.0))
    } else {
        None
    }?;
    match len {
        Length::Em(v) | Length::Px(v) if v.is_finite() => Some(len),
        _ => None,
    }
}

fn lookup_greek(name: &str) -> Option<&'static str> {
    Some(match name {
        "alpha" => "\u{03B1}",
        "beta" => "\u{03B2}",
        "gamma" => "\u{03B3}",
        "delta" => "\u{03B4}",
        "epsilon" => "\u{03F5}",
        "varepsilon" => "\u{03B5}",
        "theta" => "\u{03B8}",
        "lambda" => "\u{03BB}",
        "mu" => "\u{03BC}",
        "pi" => "\u{03C0}",
        "sigma" => "\u{03C3}",
        "phi" => "\u{03C6}",
        "omega" => "\u{03C9}",
        "Gamma" => "\u{0393}",
        "Delta" => "\u{0394}",
        "Theta" => "\u{0398}",
        "Lambda" => "\u{039B}",
        "Pi" => "\u{03A0}",
        "Sigma" => "\u{03A3}",
        "Omega" => "\u{03A9}",
        _ => return None,
    })
}
