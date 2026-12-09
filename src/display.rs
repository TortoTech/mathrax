use crate::error::Diagnostic;
use crate::font::FontId;

/// Typographic metrics relative to the baseline (`y = 0`, `y` increases downward).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Metrics {
    pub advance_width: f32,
    /// Distance above the baseline (positive).
    pub ascent: f32,
    /// Distance below the baseline (positive).
    pub descent: f32,
}

/// Visual ink bounding box in logical units (`y = 0` is baseline, `y` increases downward).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct InkBounds {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

impl InkBounds {
    pub fn empty() -> Self {
        Self {
            min_x: f32::INFINITY,
            min_y: f32::INFINITY,
            max_x: f32::NEG_INFINITY,
            max_y: f32::NEG_INFINITY,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.min_x > self.max_x || self.min_y > self.max_y
    }

    pub fn include_rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.min_x = self.min_x.min(x0);
        self.min_y = self.min_y.min(y0);
        self.max_x = self.max_x.max(x1);
        self.max_y = self.max_y.max(y1);
    }

    pub fn normalized(self) -> Self {
        if self.is_empty() {
            Self::default()
        } else {
            self
        }
    }

    pub fn width(&self) -> f32 {
        (self.max_x - self.min_x).max(0.0)
    }

    pub fn height(&self) -> f32 {
        (self.max_y - self.min_y).max(0.0)
    }
}

/// A single positioned glyph within a `GlyphRun`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PositionedGlyph {
    pub glyph_id: u16,
    pub x: f32,
    pub y: f32,
}

/// Renderer-agnostic drawing primitives.
#[derive(Debug, Clone, PartialEq)]
pub enum DisplayItem {
    GlyphRun {
        font_id: FontId,
        font_size: f32,
        color: Option<String>,
        glyphs: Vec<PositionedGlyph>,
    },
    Rect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        color: Option<String>,
    },
    Path {
        d: String,
        color: Option<String>,
    },
}

/// Complete laid-out mathematical formula ready for any rendering backend.
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayList {
    pub metrics: Metrics,
    pub ink_bounds: InkBounds,
    pub items: Vec<DisplayItem>,
    pub diagnostics: Vec<Diagnostic>,
}
