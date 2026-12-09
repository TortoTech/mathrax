use crate::error::{Diagnostic, Span};

/// Display style (block vs inline).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DisplayStyle {
    #[default]
    Inline,
    Display,
}

/// Origin format of a parsed formula, used to select input-specific spacing rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InputKind {
    MathMl,
    Latex,
    #[allow(dead_code)]
    Programmatic,
}

/// Mathematical font variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MathVariant {
    Normal,
    Italic,
    Bold,
    BoldItalic,
    DoubleStruck,
    Fraktur,
    Script,
    SansSerif,
    Monospace,
}

/// MathML operator form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OperatorForm {
    Prefix,
    Infix,
    Postfix,
}

/// TeX math atom class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TexAtomClass {
    Ord,
    Op,
    Bin,
    Rel,
    Open,
    Close,
    Punct,
    Inner,
}

/// How sub/superscripts or under/over scripts are positioned relative to their base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LimitsMode {
    /// Always side scripts (`msub`/`msup`/`msubsup`, or `\nolimits`).
    Side,
    /// Always stacked above/below (`munder`/`mover`/`munderover` without movablelimits, or `\limits`).
    AboveBelow,
    /// Stacked in Display style, side scripts in Inline/Script styles (e.g. `\sum`, `movablelimits="true"`).
    Movable,
}

/// Column alignment in a matrix/table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ColumnAlign {
    Left,
    #[default]
    Center,
    Right,
}

/// Kind of accent or bar applied to a base expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AccentKind {
    /// Glyph accent above the base (e.g. `\hat`, `\bar`, `\vec`, `\widehat`, `\widetilde`).
    Glyph(char),
    /// Glyph accent below the base (e.g. MathML `<munder accentunder="true">`).
    UnderGlyph(char),
    /// Solid horizontal bar above the base (`\overline`, MathML overbar).
    Overbar,
    /// Solid horizontal bar below the base (`\underline`, MathML underbar).
    Underbar,
}

/// Operator node preserving both MathML and TeX layout intent.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) struct OperatorNode {
    pub text: String,
    pub form: Option<OperatorForm>,
    pub tex_class: Option<TexAtomClass>,
    pub lspace_em: Option<f32>,
    pub rspace_em: Option<f32>,
    pub stretchy: Option<bool>,
    pub largeop: Option<bool>,
    pub movablelimits: Option<bool>,
    pub span: Option<Span>,
}

impl OperatorNode {
    pub fn simple(text: impl Into<String>, span: Option<Span>) -> Self {
        Self {
            text: text.into(),
            form: None,
            tex_class: None,
            lspace_em: None,
            rspace_em: None,
            stretchy: None,
            largeop: None,
            movablelimits: None,
            span,
        }
    }
}

/// Presentation IR node shared across MathML and LaTeX inputs.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) enum Node {
    Row(Vec<Node>),
    Ident {
        text: String,
        variant: Option<MathVariant>,
        span: Option<Span>,
    },
    Number {
        text: String,
        span: Option<Span>,
    },
    Text {
        text: String,
        span: Option<Span>,
    },
    Operator(OperatorNode),
    Fraction {
        num: Box<Node>,
        den: Box<Node>,
        /// Explicit rule thickness in `em` (None = font default; Some(0.0) = no bar).
        line_thickness_em: Option<f32>,
        span: Option<Span>,
    },
    Radical {
        radicand: Box<Node>,
        index: Option<Box<Node>>,
        span: Option<Span>,
    },
    Scripts {
        base: Box<Node>,
        sub: Option<Box<Node>>,
        sup: Option<Box<Node>>,
        limits: LimitsMode,
        accent: bool,
        accentunder: bool,
        span: Option<Span>,
    },
    Fenced {
        open: Option<String>,
        close: Option<String>,
        content: Box<Node>,
        span: Option<Span>,
    },
    Table {
        rows: Vec<Vec<Node>>,
        col_aligns: Vec<ColumnAlign>,
        span: Option<Span>,
    },
    Space {
        width_em: f32,
        span: Option<Span>,
    },
    Phantom {
        content: Box<Node>,
        span: Option<Span>,
    },
    Styled {
        content: Box<Node>,
        display_style: Option<DisplayStyle>,
        variant: Option<MathVariant>,
        color: Option<String>,
        span: Option<Span>,
    },
    Accent {
        base: Box<Node>,
        kind: AccentKind,
        stretchy: bool,
        span: Option<Span>,
    },
    StretchyOp {
        op: OperatorNode,
        over: Option<Box<Node>>,
        under: Option<Box<Node>>,
        accent: bool,
        accentunder: bool,
        span: Option<Span>,
    },
}

/// Opaque parsed mathematical formula that can be cached and re-laid out with different fonts or sizes.
#[derive(Debug, Clone)]
pub struct Formula {
    pub(crate) root: Node,
    pub(crate) input_kind: InputKind,
    pub(crate) display_style_hint: Option<DisplayStyle>,
    pub(crate) alt_text: Option<String>,
    pub(crate) diagnostics: Vec<Diagnostic>,
}

impl Formula {
    /// Diagnostics emitted during parsing.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Optional `alttext` preserved from the input (e.g. `<math alttext="...">`).
    pub fn alt_text(&self) -> Option<&str> {
        self.alt_text.as_deref()
    }

    /// Optional display style hint from the input (e.g. `<math display="block">`).
    pub fn display_style_hint(&self) -> Option<DisplayStyle> {
        self.display_style_hint
    }
}
