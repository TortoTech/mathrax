use crate::error::{Diagnostic, Error, Span};
use crate::ir::{
    AccentKind, ColumnAlign, DisplayStyle, EncloseNotation, Formula, InputKind, Length, LimitsMode,
    MathVariant, Node, OperatorNode, TableCell, TexAtomClass,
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
            nodes.push(self.parse_scripted(depth)?);
        }
        if nodes.len() == 1 {
            Ok(nodes.into_iter().next().unwrap())
        } else {
            Ok(Node::Row(nodes))
        }
    }

    fn parse_scripted(&mut self, depth: usize) -> Result<Node, Error> {
        let start = self.pos;
        let base = self.parse_atom(depth)?;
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

    fn parse_arg(&mut self, depth: usize) -> Result<Node, Error> {
        self.skip_ws();
        if self.peek() == Some('{') {
            self.bump();
            let node = self.parse_sequence(depth + 1, Some("}"))?;
            self.skip_ws();
            if self.peek() == Some('}') {
                self.bump();
            }
            Ok(node)
        } else {
            self.parse_atom(depth + 1)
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

    fn parse_atom(&mut self, depth: usize) -> Result<Node, Error> {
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
            return Ok(inner);
        }

        if ch == '\\' {
            return self.parse_command(depth);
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
        let Some(ch) = self.peek() else {
            return Ok(None);
        };
        if ch == '.' {
            self.bump();
            return Ok(None);
        }
        if ch == '\\' {
            self.bump();
            let start = self.pos;
            if let Some(c) = self.peek() {
                if c.is_ascii_alphabetic() {
                    while let Some(k) = self.peek() {
                        if k.is_ascii_alphabetic() {
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    let name = &self.src[start..self.pos];
                    return Ok(match name {
                        "langle" => Some("\u{27E8}".to_string()),
                        "rangle" => Some("\u{27E9}".to_string()),
                        "lvert" | "rvert" | "vert" => Some("|".to_string()),
                        _ => None,
                    });
                } else {
                    self.bump();
                    return Ok(Some(c.to_string()));
                }
            }
        }
        self.bump();
        Ok(Some(ch.to_string()))
    }

    fn parse_command(&mut self, depth: usize) -> Result<Node, Error> {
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
                    is_aligned: false,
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
                    base: Box::new(base),
                    kind: AccentKind::Glyph('\u{0302}'),
                    stretchy: false,
                    span,
                })
            }
            "widehat" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    base: Box::new(base),
                    kind: AccentKind::Glyph('\u{0302}'),
                    stretchy: true,
                    span,
                })
            }
            "tilde" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    base: Box::new(base),
                    kind: AccentKind::Glyph('\u{0303}'),
                    stretchy: false,
                    span,
                })
            }
            "widetilde" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    base: Box::new(base),
                    kind: AccentKind::Glyph('\u{0303}'),
                    stretchy: true,
                    span,
                })
            }
            "bar" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    base: Box::new(base),
                    kind: AccentKind::Glyph('\u{0304}'),
                    stretchy: false,
                    span,
                })
            }
            "dot" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    base: Box::new(base),
                    kind: AccentKind::Glyph('\u{0307}'),
                    stretchy: false,
                    span,
                })
            }
            "vec" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    base: Box::new(base),
                    kind: AccentKind::Glyph('\u{20D7}'),
                    stretchy: false,
                    span,
                })
            }
            "overline" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    base: Box::new(base),
                    kind: AccentKind::Overbar,
                    stretchy: true,
                    span,
                })
            }
            "underline" => {
                let base = self.parse_arg(depth + 1)?;
                Ok(Node::Accent {
                    base: Box::new(base),
                    kind: AccentKind::Underbar,
                    stretchy: true,
                    span,
                })
            }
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
                span,
            }),
            "mathbf" => Ok(Node::Styled {
                content: Box::new(self.parse_arg(depth + 1)?),
                display_style: None,
                variant: Some(MathVariant::Bold),
                color: None,
                font_size: None,
                script_level: None,
                span,
            }),
            "mathbb" => Ok(Node::Styled {
                content: Box::new(self.parse_arg(depth + 1)?),
                display_style: None,
                variant: Some(MathVariant::DoubleStruck),
                color: None,
                font_size: None,
                script_level: None,
                span,
            }),
            "displaystyle" => Ok(Node::Styled {
                content: Box::new(self.parse_sequence(depth + 1, Some("}"))?),
                display_style: Some(DisplayStyle::Display),
                variant: None,
                color: None,
                font_size: None,
                script_level: None,
                span,
            }),
            "textstyle" => Ok(Node::Styled {
                content: Box::new(self.parse_sequence(depth + 1, Some("}"))?),
                display_style: Some(DisplayStyle::Inline),
                variant: None,
                color: None,
                font_size: None,
                script_level: None,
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
            "quad" => Ok(Node::Space {
                width: Length::Em(1.0),
                height: Length::Px(0.0),
                depth: Length::Px(0.0),
                span,
            }),
            "sum" => Ok(large_op("\u{2211}", true, span)),
            "prod" => Ok(large_op("\u{220F}", true, span)),
            "int" => Ok(large_op("\u{222B}", false, span)),
            "pm" => Ok(bin_op("\u{00B1}", span)),
            "mp" => Ok(bin_op("\u{2213}", span)),
            "times" => Ok(bin_op("\u{00D7}", span)),
            "cdot" => Ok(bin_op("\u{00B7}", span)),
            "leq" | "le" => Ok(rel_op("\u{2264}", span)),
            "geq" | "ge" => Ok(rel_op("\u{2265}", span)),
            "neq" | "ne" => Ok(rel_op("\u{2260}", span)),
            "approx" => Ok(rel_op("\u{2248}", span)),
            "to" | "rightarrow" => Ok(rel_op("\u{2192}", span)),
            "infty" => Ok(Node::Ident {
                text: "\u{221E}".to_string(),
                variant: Some(MathVariant::Normal),
                span,
            }),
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
        let is_aligned = matches!(env.as_str(), "aligned" | "align" | "align*");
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
        let mut current_row = Vec::new();
        loop {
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
        let table = Node::Table {
            rows,
            col_aligns,
            row_col_aligns: Vec::new(),
            row_aligns: Vec::new(),
            is_aligned,
            span,
        };
        match env.as_str() {
            "pmatrix" => Ok(Node::Fenced {
                open: Some("(".to_string()),
                close: Some(")".to_string()),
                content: Box::new(table),
                span,
            }),
            "bmatrix" => Ok(Node::Fenced {
                open: Some("[".to_string()),
                close: Some("]".to_string()),
                content: Box::new(table),
                span,
            }),
            "Bmatrix" => Ok(Node::Fenced {
                open: Some("{".to_string()),
                close: Some("}".to_string()),
                content: Box::new(table),
                span,
            }),
            "vmatrix" => Ok(Node::Fenced {
                open: Some("|".to_string()),
                close: Some("|".to_string()),
                content: Box::new(table),
                span,
            }),
            "Vmatrix" => Ok(Node::Fenced {
                open: Some("\u{2016}".to_string()),
                close: Some("\u{2016}".to_string()),
                content: Box::new(table),
                span,
            }),
            "cases" => Ok(Node::Fenced {
                open: Some("{".to_string()),
                close: None,
                content: Box::new(table),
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

fn lookup_greek(name: &str) -> Option<&'static str> {
    Some(match name {
        "alpha" => "\u{03B1}",
        "beta" => "\u{03B2}",
        "gamma" => "\u{03B3}",
        "delta" => "\u{03B4}",
        "epsilon" => "\u{03B5}",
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
