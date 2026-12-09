//! Mathrax: A native Rust mathematical processing and OpenType `MATH` typesetting engine.

mod display;
mod error;
mod font;
mod ir;
#[cfg(feature = "latex")]
mod latex;
mod layout;
#[cfg(feature = "mathml")]
mod mathml;
#[cfg(feature = "svg")]
mod svg;
mod unicode_math;

pub use display::{DisplayItem, DisplayList, InkBounds, Metrics, PositionedGlyph};
pub use error::{Diagnostic, DiagnosticLevel, Error, Span};
pub use font::{FontFace, FontId, GlyphMetrics, MathConstants};
pub use ir::{DisplayStyle, Formula, MathVariant};
pub use layout::{layout, RenderOptions};
#[cfg(feature = "svg")]
pub use svg::to_svg;

/// Mathematical markup input supported by Mathrax.
#[cfg(any(feature = "mathml", feature = "latex"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MathInput<'a> {
    #[cfg(feature = "mathml")]
    MathMl(&'a str),
    #[cfg(feature = "latex")]
    Latex(&'a str),
}

/// Parse mathematical markup into a reusable `Formula`.
#[cfg(any(feature = "mathml", feature = "latex"))]
pub fn parse(input: MathInput<'_>) -> Result<Formula, Error> {
    match input {
        #[cfg(feature = "mathml")]
        MathInput::MathMl(src) => mathml::parse_mathml(src),
        #[cfg(feature = "latex")]
        MathInput::Latex(src) => latex::parse_latex(src),
    }
}

/// Convenience one-shot helper: parse and lay out a formula into a `DisplayList`.
#[cfg(any(feature = "mathml", feature = "latex"))]
pub fn render(
    input: MathInput<'_>,
    font: &FontFace<'_>,
    options: &RenderOptions,
) -> Result<DisplayList, Error> {
    let formula = parse(input)?;
    layout(&formula, font, options)
}
