use std::sync::atomic::{AtomicU64, Ordering};

use ttf_parser::{math::MathValue, Face, GlyphId, OutlineBuilder};

use crate::error::Error;

static NEXT_FONT_ID: AtomicU64 = AtomicU64::new(1);

/// Opaque identifier for a loaded font face, referenced by `DisplayItem::GlyphRun`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FontId(pub u64);

/// OpenType `MATH` table constants normalized to `em` units (or ratios for percentages).
#[derive(Debug, Clone, Copy)]
pub struct MathConstants {
    pub script_scale_down: f32,
    pub script_script_scale_down: f32,
    pub axis_height: f32,
    pub display_operator_min_height: f32,
    pub min_connector_overlap: f32,

    pub fraction_numerator_shift_up: f32,
    pub fraction_numerator_display_style_shift_up: f32,
    pub fraction_denominator_shift_down: f32,
    pub fraction_denominator_display_style_shift_down: f32,
    pub fraction_numerator_gap_min: f32,
    pub fraction_num_display_style_gap_min: f32,
    pub fraction_denominator_gap_min: f32,
    pub fraction_denom_display_style_gap_min: f32,
    pub fraction_rule_thickness: f32,

    pub stack_top_shift_up: f32,
    pub stack_top_display_style_shift_up: f32,
    pub stack_bottom_shift_down: f32,
    pub stack_bottom_display_style_shift_down: f32,
    pub stack_gap_min: f32,
    pub stack_display_style_gap_min: f32,

    pub superscript_shift_up: f32,
    pub superscript_shift_up_cramped: f32,
    pub superscript_bottom_min: f32,
    pub superscript_baseline_drop_max: f32,
    pub subscript_shift_down: f32,
    pub subscript_top_max: f32,
    pub subscript_baseline_drop_min: f32,
    pub sub_superscript_gap_min: f32,
    pub superscript_bottom_max_with_subscript: f32,
    pub space_after_script: f32,

    pub upper_limit_gap_min: f32,
    pub upper_limit_baseline_rise_min: f32,
    pub lower_limit_gap_min: f32,
    pub lower_limit_baseline_drop_min: f32,

    pub radical_vertical_gap: f32,
    pub radical_display_style_vertical_gap: f32,
    pub radical_rule_thickness: f32,
    pub radical_extra_ascender: f32,
    pub radical_kern_before_degree: f32,
    pub radical_kern_after_degree: f32,
    pub radical_degree_bottom_raise_percent: f32,

    pub accent_base_height: f32,
    pub flattened_accent_base_height: f32,
    pub overbar_vertical_gap: f32,
    pub overbar_rule_thickness: f32,
    pub overbar_extra_ascender: f32,
    pub underbar_vertical_gap: f32,
    pub underbar_rule_thickness: f32,
    pub underbar_extra_descender: f32,

    pub stretch_stack_top_shift_up: f32,
    pub stretch_stack_bottom_shift_down: f32,
    pub stretch_stack_gap_above_min: f32,
    pub stretch_stack_gap_below_min: f32,
}

/// Scaled metrics of a single glyph at a given font size (in logical units).
#[derive(Debug, Clone, Copy, Default)]
pub struct GlyphMetrics {
    pub advance: f32,
    pub ascent: f32,
    pub descent: f32,
    pub x_min: f32,
    pub x_max: f32,
    pub italic_correction: f32,
}

/// One part of an OpenType `MATH` glyph assembly (in `em` units).
#[derive(Debug, Clone, Copy)]
pub struct AssemblyPart {
    pub glyph: GlyphId,
    pub start_connector_length: f32,
    pub end_connector_length: f32,
    pub full_advance: f32,
    pub is_extender: bool,
}

/// Vertical glyph assembly recipe from the OpenType `MATH` table.
#[derive(Debug, Clone)]
pub struct GlyphAssembly {
    pub parts: Vec<AssemblyPart>,
    pub italic_correction: f32,
}

/// A loaded OpenType math font face backed by `ttf-parser`.
pub struct FontFace<'a> {
    id: FontId,
    face: Face<'a>,
    units_per_em: f32,
    constants: MathConstants,
}

#[cfg(feature = "bundled-font")]
const BUNDLED_NEWCM_MATH: &[u8] = include_bytes!("../assets/fonts/NewCMMath-Book.otf");

#[cfg(feature = "bundled-font")]
impl FontFace<'static> {
    /// Load the default bundled OpenType `MATH` font (`NewCMMath-Book.otf`),
    /// matching MathJax v4's default New Computer Modern Book math font family.
    pub fn default_math() -> Result<Self, Error> {
        Self::new_computer_modern()
    }

    /// Load the bundled New Computer Modern Math Book font (`NewCMMath-Book.otf`).
    pub fn new_computer_modern() -> Result<Self, Error> {
        Self::from_slice(BUNDLED_NEWCM_MATH, 0)
    }
}

impl<'a> FontFace<'a> {
    /// Load a regular OpenType/TrueType text font (no `MATH` table required) for use as a
    /// fallback font in `<mtext>` / `\text{...}` (e.g. CJK or body text fonts).
    pub fn from_text_slice(data: &'a [u8], face_index: u32) -> Result<Self, Error> {
        let face = Face::parse(data, face_index).map_err(|e| Error::InvalidFont(e.to_string()))?;
        let upem = f32::from(face.units_per_em()).max(1.0);
        let constants = MathConstants {
            script_scale_down: 0.7,
            script_script_scale_down: 0.5,
            axis_height: 0.25,
            display_operator_min_height: 1.3,
            min_connector_overlap: 0.05,
            fraction_numerator_shift_up: 0.4,
            fraction_numerator_display_style_shift_up: 0.68,
            fraction_denominator_shift_down: 0.35,
            fraction_denominator_display_style_shift_down: 0.69,
            fraction_numerator_gap_min: 0.04,
            fraction_num_display_style_gap_min: 0.12,
            fraction_denominator_gap_min: 0.04,
            fraction_denom_display_style_gap_min: 0.12,
            fraction_rule_thickness: 0.04,
            stack_top_shift_up: 0.44,
            stack_top_display_style_shift_up: 0.68,
            stack_bottom_shift_down: 0.35,
            stack_bottom_display_style_shift_down: 0.69,
            stack_gap_min: 0.12,
            stack_display_style_gap_min: 0.28,
            superscript_shift_up: 0.36,
            superscript_shift_up_cramped: 0.29,
            superscript_bottom_min: 0.11,
            superscript_baseline_drop_max: 0.39,
            subscript_shift_down: 0.25,
            subscript_top_max: 0.34,
            subscript_baseline_drop_min: 0.05,
            sub_superscript_gap_min: 0.16,
            superscript_bottom_max_with_subscript: 0.34,
            space_after_script: 0.05,
            upper_limit_gap_min: 0.2,
            upper_limit_baseline_rise_min: 0.11,
            lower_limit_gap_min: 0.2,
            lower_limit_baseline_drop_min: 0.6,
            radical_vertical_gap: 0.05,
            radical_display_style_vertical_gap: 0.05,
            radical_rule_thickness: 0.04,
            radical_extra_ascender: 0.04,
            radical_kern_before_degree: 0.28,
            radical_kern_after_degree: -0.56,
            radical_degree_bottom_raise_percent: 0.6,
            accent_base_height: 0.45,
            flattened_accent_base_height: 0.66,
            overbar_vertical_gap: 0.12,
            overbar_rule_thickness: 0.04,
            overbar_extra_ascender: 0.04,
            underbar_vertical_gap: 0.12,
            underbar_rule_thickness: 0.04,
            underbar_extra_descender: 0.04,
            stretch_stack_top_shift_up: 0.11,
            stretch_stack_bottom_shift_down: 0.6,
            stretch_stack_gap_above_min: 0.2,
            stretch_stack_gap_below_min: 0.2,
        };
        Ok(Self {
            id: FontId(NEXT_FONT_ID.fetch_add(1, Ordering::Relaxed)),
            face,
            units_per_em: upem,
            constants,
        })
    }

    /// Parse an OpenType font from bytes and load its `MATH` table.
    pub fn from_slice(data: &'a [u8], face_index: u32) -> Result<Self, Error> {
        let face = Face::parse(data, face_index).map_err(|e| Error::InvalidFont(e.to_string()))?;
        let math = face.tables().math.ok_or(Error::MissingMathTable)?;
        let upem = f32::from(face.units_per_em()).max(1.0);
        let mv = |v: MathValue<'_>| f32::from(v.value) / upem;

        let c = math.constants.ok_or(Error::MissingMathTable)?;
        let min_connector_overlap = math
            .variants
            .map(|v| f32::from(v.min_connector_overlap) / upem)
            .unwrap_or(0.05);

        let constants = MathConstants {
            script_scale_down: (f32::from(c.script_percent_scale_down()) / 100.0).clamp(0.4, 0.9),
            script_script_scale_down: (f32::from(c.script_script_percent_scale_down()) / 100.0)
                .clamp(0.3, 0.8),
            axis_height: mv(c.axis_height()),
            display_operator_min_height: f32::from(c.display_operator_min_height()) / upem,
            min_connector_overlap,

            fraction_numerator_shift_up: mv(c.fraction_numerator_shift_up()),
            fraction_numerator_display_style_shift_up: mv(
                c.fraction_numerator_display_style_shift_up(),
            ),
            fraction_denominator_shift_down: mv(c.fraction_denominator_shift_down()),
            fraction_denominator_display_style_shift_down: mv(
                c.fraction_denominator_display_style_shift_down(),
            ),
            fraction_numerator_gap_min: mv(c.fraction_numerator_gap_min()),
            fraction_num_display_style_gap_min: mv(c.fraction_num_display_style_gap_min()),
            fraction_denominator_gap_min: mv(c.fraction_denominator_gap_min()),
            fraction_denom_display_style_gap_min: mv(c.fraction_denom_display_style_gap_min()),
            fraction_rule_thickness: mv(c.fraction_rule_thickness()).max(0.03),

            stack_top_shift_up: mv(c.stack_top_shift_up()),
            stack_top_display_style_shift_up: mv(c.stack_top_display_style_shift_up()),
            stack_bottom_shift_down: mv(c.stack_bottom_shift_down()),
            stack_bottom_display_style_shift_down: mv(c.stack_bottom_display_style_shift_down()),
            stack_gap_min: mv(c.stack_gap_min()),
            stack_display_style_gap_min: mv(c.stack_display_style_gap_min()),

            superscript_shift_up: mv(c.superscript_shift_up()),
            superscript_shift_up_cramped: mv(c.superscript_shift_up_cramped()),
            superscript_bottom_min: mv(c.superscript_bottom_min()),
            superscript_baseline_drop_max: mv(c.superscript_baseline_drop_max()),
            subscript_shift_down: mv(c.subscript_shift_down()),
            subscript_top_max: mv(c.subscript_top_max()),
            subscript_baseline_drop_min: mv(c.subscript_baseline_drop_min()),
            sub_superscript_gap_min: mv(c.sub_superscript_gap_min()),
            superscript_bottom_max_with_subscript: mv(c.superscript_bottom_max_with_subscript()),
            space_after_script: mv(c.space_after_script()),

            upper_limit_gap_min: mv(c.upper_limit_gap_min()),
            upper_limit_baseline_rise_min: mv(c.upper_limit_baseline_rise_min()),
            lower_limit_gap_min: mv(c.lower_limit_gap_min()),
            lower_limit_baseline_drop_min: mv(c.lower_limit_baseline_drop_min()),

            radical_vertical_gap: mv(c.radical_vertical_gap()),
            radical_display_style_vertical_gap: mv(c.radical_display_style_vertical_gap()),
            radical_rule_thickness: mv(c.radical_rule_thickness()).max(0.03),
            radical_extra_ascender: mv(c.radical_extra_ascender()),
            radical_kern_before_degree: mv(c.radical_kern_before_degree()),
            radical_kern_after_degree: mv(c.radical_kern_after_degree()),
            radical_degree_bottom_raise_percent: f32::from(
                c.radical_degree_bottom_raise_percent(),
            ) / 100.0,

            accent_base_height: mv(c.accent_base_height()),
            flattened_accent_base_height: mv(c.flattened_accent_base_height()),
            overbar_vertical_gap: mv(c.overbar_vertical_gap()),
            overbar_rule_thickness: mv(c.overbar_rule_thickness()).max(0.03),
            overbar_extra_ascender: mv(c.overbar_extra_ascender()),
            underbar_vertical_gap: mv(c.underbar_vertical_gap()),
            underbar_rule_thickness: mv(c.underbar_rule_thickness()).max(0.03),
            underbar_extra_descender: mv(c.underbar_extra_descender()),
            stretch_stack_top_shift_up: mv(c.stretch_stack_top_shift_up()),
            stretch_stack_bottom_shift_down: mv(c.stretch_stack_bottom_shift_down()),
            stretch_stack_gap_above_min: mv(c.stretch_stack_gap_above_min()),
            stretch_stack_gap_below_min: mv(c.stretch_stack_gap_below_min()),
        };

        Ok(Self {
            id: FontId(NEXT_FONT_ID.fetch_add(1, Ordering::Relaxed)),
            face,
            units_per_em: upem,
            constants,
        })
    }

    pub fn id(&self) -> FontId {
        self.id
    }

    pub fn constants(&self) -> &MathConstants {
        &self.constants
    }

    pub fn units_per_em(&self) -> f32 {
        self.units_per_em
    }

    pub fn glyph_index(&self, ch: char) -> Option<GlyphId> {
        self.face.glyph_index(ch)
    }

    pub fn italic_correction(&self, glyph: GlyphId, font_size: f32) -> f32 {
        self.face
            .tables()
            .math
            .and_then(|m| m.glyph_info)
            .and_then(|gi| gi.italic_corrections)
            .and_then(|ic| ic.get(glyph))
            .map(|v| (f32::from(v.value) / self.units_per_em) * font_size)
            .unwrap_or(0.0)
    }

    /// Top accent attachment horizontal coordinate from the OpenType `MATH` table, if present.
    pub fn top_accent_attachment(&self, glyph: GlyphId, font_size: f32) -> Option<f32> {
        self.face
            .tables()
            .math
            .and_then(|m| m.glyph_info)
            .and_then(|gi| gi.top_accent_attachments)
            .and_then(|ta| ta.get(glyph))
            .map(|v| (f32::from(v.value) / self.units_per_em) * font_size)
    }

    /// Apply a GSUB Single Substitution feature (e.g. `flac` for flattened accents, `dtls` for dotless forms).
    pub fn substitute_single_feature(&self, glyph: GlyphId, tag_bytes: [u8; 4]) -> Option<GlyphId> {
        use ttf_parser::gsub::{SingleSubstitution, SubstitutionSubtable};
        use ttf_parser::Tag;

        let gsub = self.face.tables().gsub?;
        let target_tag = Tag::from_bytes(&tag_bytes);
        for feature in gsub.features.into_iter() {
            if feature.tag != target_tag {
                continue;
            }
            for lookup_index in feature.lookup_indices.into_iter() {
                let Some(lookup) = gsub.lookups.get(lookup_index) else {
                    continue;
                };
                for subtable in lookup.subtables.into_iter::<SubstitutionSubtable<'_>>() {
                    if let SubstitutionSubtable::Single(single) = subtable {
                        let mapped = match single {
                            SingleSubstitution::Format1 { coverage, delta } => {
                                coverage.get(glyph).map(|_| {
                                    GlyphId(glyph.0.wrapping_add_signed(delta))
                                })
                            }
                            SingleSubstitution::Format2 {
                                coverage,
                                substitutes,
                            } => coverage.get(glyph).and_then(|idx| substitutes.get(idx)),
                        };
                        if let Some(out) = mapped {
                            return Some(out);
                        }
                    }
                }
            }
        }
        None
    }

    pub fn glyph_metrics(&self, glyph: GlyphId, font_size: f32) -> GlyphMetrics {
        let scale = font_size / self.units_per_em;
        let advance = self
            .face
            .glyph_hor_advance(glyph)
            .map(|a| f32::from(a) * scale)
            .unwrap_or(0.0);
        let (ascent, descent, x_min, x_max) =
            if let Some(bb) = self.face.glyph_bounding_box(glyph) {
                (
                    (f32::from(bb.y_max) * scale).max(0.0),
                    (f32::from(-bb.y_min) * scale).max(0.0),
                    f32::from(bb.x_min) * scale,
                    f32::from(bb.x_max) * scale,
                )
            } else {
                (0.0, 0.0, 0.0, advance)
            };
        let italic_correction = self.italic_correction(glyph, font_size);
        GlyphMetrics {
            advance,
            ascent,
            descent,
            x_min,
            x_max,
            italic_correction,
        }
    }

    /// Precomposed vertical size variants for a glyph, returning `(GlyphId, advance_em)`.
    pub fn vertical_variants(&self, glyph: GlyphId) -> Vec<(GlyphId, f32)> {
        let Some(variants) = self.face.tables().math.and_then(|m| m.variants) else {
            return Vec::new();
        };
        let Some(construction) = variants.vertical_constructions.get(glyph) else {
            return Vec::new();
        };
        construction
            .variants
            .into_iter()
            .map(|v| (v.variant_glyph, f32::from(v.advance_measurement) / self.units_per_em))
            .collect()
    }

    /// Vertical multi-part glyph assembly recipe, if present in the `MATH` table.
    pub fn vertical_assembly(&self, glyph: GlyphId) -> Option<GlyphAssembly> {
        let variants = self.face.tables().math.and_then(|m| m.variants)?;
        let construction = variants.vertical_constructions.get(glyph)?;
        let assembly = construction.assembly?;
        let parts = assembly
            .parts
            .into_iter()
            .map(|p| AssemblyPart {
                glyph: p.glyph_id,
                start_connector_length: f32::from(p.start_connector_length) / self.units_per_em,
                end_connector_length: f32::from(p.end_connector_length) / self.units_per_em,
                full_advance: f32::from(p.full_advance) / self.units_per_em,
                is_extender: p.part_flags.extender(),
            })
            .collect();
        let italic_correction =
            f32::from(assembly.italics_correction.value) / self.units_per_em;
        Some(GlyphAssembly {
            parts,
            italic_correction,
        })
    }

    /// Precomposed horizontal size variants for a glyph, returning `(GlyphId, advance_em)`.
    pub fn horizontal_variants(&self, glyph: GlyphId) -> Vec<(GlyphId, f32)> {
        let Some(variants) = self.face.tables().math.and_then(|m| m.variants) else {
            return Vec::new();
        };
        let Some(construction) = variants.horizontal_constructions.get(glyph) else {
            return Vec::new();
        };
        construction
            .variants
            .into_iter()
            .map(|v| (v.variant_glyph, f32::from(v.advance_measurement) / self.units_per_em))
            .collect()
    }

    /// Horizontal multi-part glyph assembly recipe, if present in the `MATH` table.
    pub fn horizontal_assembly(&self, glyph: GlyphId) -> Option<GlyphAssembly> {
        let variants = self.face.tables().math.and_then(|m| m.variants)?;
        let construction = variants.horizontal_constructions.get(glyph)?;
        let assembly = construction.assembly?;
        let parts = assembly
            .parts
            .into_iter()
            .map(|p| AssemblyPart {
                glyph: p.glyph_id,
                start_connector_length: f32::from(p.start_connector_length) / self.units_per_em,
                end_connector_length: f32::from(p.end_connector_length) / self.units_per_em,
                full_advance: f32::from(p.full_advance) / self.units_per_em,
                is_extender: p.part_flags.extender(),
            })
            .collect();
        let italic_correction =
            f32::from(assembly.italics_correction.value) / self.units_per_em;
        Some(GlyphAssembly {
            parts,
            italic_correction,
        })
    }

    /// Build an SVG path `d` string for a glyph at logical position `(x, y)` (baseline origin, y-down).
    pub fn outline_svg_path(
        &self,
        glyph: GlyphId,
        font_size: f32,
        x: f32,
        y: f32,
    ) -> Option<String> {
        let scale = font_size / self.units_per_em;
        let mut builder = SvgPathBuilder {
            out: String::new(),
            scale,
            ox: x,
            oy: y,
        };
        self.face.outline_glyph(glyph, &mut builder)?;
        if builder.out.is_empty() {
            None
        } else {
            Some(builder.out)
        }
    }
}

struct SvgPathBuilder {
    out: String,
    scale: f32,
    ox: f32,
    oy: f32,
}

impl SvgPathBuilder {
    fn tx(&self, x: f32) -> f32 {
        self.ox + x * self.scale
    }
    fn ty(&self, y: f32) -> f32 {
        self.oy - y * self.scale
    }
}

impl OutlineBuilder for SvgPathBuilder {
    fn move_to(&mut self, x: f32, y: f32) {
        use std::fmt::Write;
        let _ = write!(self.out, "M{:.3} {:.3}", self.tx(x), self.ty(y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        use std::fmt::Write;
        let _ = write!(self.out, "L{:.3} {:.3}", self.tx(x), self.ty(y));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        use std::fmt::Write;
        let _ = write!(
            self.out,
            "Q{:.3} {:.3} {:.3} {:.3}",
            self.tx(x1),
            self.ty(y1),
            self.tx(x),
            self.ty(y)
        );
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        use std::fmt::Write;
        let _ = write!(
            self.out,
            "C{:.3} {:.3} {:.3} {:.3} {:.3} {:.3}",
            self.tx(x1),
            self.ty(y1),
            self.tx(x2),
            self.ty(y2),
            self.tx(x),
            self.ty(y)
        );
    }

    fn close(&mut self) {
        self.out.push('Z');
    }
}
