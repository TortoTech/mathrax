use std::path::Path;

use mathrax::{
    layout, parse, render, to_svg, DisplayItem, DisplayStyle, FontFace, MathInput, RenderOptions,
};

fn load_stix_font() -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/fonts/STIXTwoMath.otf");
    std::fs::read(path).expect("bundled STIXTwoMath.otf test font should exist")
}

#[test]
fn fraction_mathml_and_latex_equivalence() {
    let bytes = load_stix_font();
    let font = FontFace::from_slice(&bytes, 0).expect("valid OpenType MATH font");
    let opts = RenderOptions {
        font_size: 20.0,
        display_style: DisplayStyle::Display,
        ..Default::default()
    };

    let mml = render(
        MathInput::MathMl("<math><mfrac><mi>a</mi><mi>b</mi></mfrac></math>"),
        &font,
        &opts,
    )
    .unwrap();
    let tex = render(MathInput::Latex(r"\frac{a}{b}"), &font, &opts).unwrap();

    assert!((mml.metrics.advance_width - tex.metrics.advance_width).abs() < 1e-3);
    assert!((mml.metrics.ascent - tex.metrics.ascent).abs() < 1e-3);
    assert!((mml.metrics.descent - tex.metrics.descent).abs() < 1e-3);
    assert_eq!(
        mml.items
            .iter()
            .filter(|i| matches!(i, DisplayItem::Rect { .. }))
            .count(),
        1
    );

    let svg = to_svg(&mml, &font);
    assert!(svg.starts_with("<svg "));
    assert!(svg.contains("<rect "));
    assert!(svg.contains("<path "));
}

#[test]
fn indexed_radical_equivalence() {
    let bytes = load_stix_font();
    let font = FontFace::from_slice(&bytes, 0).unwrap();
    let opts = RenderOptions {
        font_size: 20.0,
        display_style: DisplayStyle::Display,
        ..Default::default()
    };

    let mml = render(
        MathInput::MathMl("<math><mroot><mi>x</mi><mn>3</mn></mroot></math>"),
        &font,
        &opts,
    )
    .unwrap();
    let tex = render(MathInput::Latex(r"\sqrt[3]{x}"), &font, &opts).unwrap();

    assert!((mml.metrics.advance_width - tex.metrics.advance_width).abs() < 1e-3);
    assert!((mml.metrics.ascent - tex.metrics.ascent).abs() < 1e-3);
    assert!((mml.metrics.descent - tex.metrics.descent).abs() < 1e-3);
}

#[test]
fn prefix_vs_infix_minus_spacing() {
    let bytes = load_stix_font();
    let font = FontFace::from_slice(&bytes, 0).unwrap();
    let opts = RenderOptions {
        font_size: 20.0,
        display_style: DisplayStyle::Inline,
        ..Default::default()
    };

    let tex_prefix = render(MathInput::Latex("-x"), &font, &opts).unwrap();
    let tex_infix = render(MathInput::Latex("a-b"), &font, &opts).unwrap();
    let single_a = render(MathInput::Latex("a"), &font, &opts).unwrap();

    // Infix `a - b` has medium spaces around `-`, so it must be noticeably wider than `a` + `-x`.
    assert!(tex_infix.metrics.advance_width > tex_prefix.metrics.advance_width + single_a.metrics.advance_width * 0.5);

    // Explicit MathML lspace/rspace overrides dictionary defaults.
    let mml_default = render(
        MathInput::MathMl("<math><mi>a</mi><mo>+</mo><mi>b</mi></math>"),
        &font,
        &opts,
    )
    .unwrap();
    let mml_wide = render(
        MathInput::MathMl(r#"<math><mi>a</mi><mo lspace="1em" rspace="1em">+</mo><mi>b</mi></math>"#),
        &font,
        &opts,
    )
    .unwrap();
    assert!(mml_wide.metrics.advance_width > mml_default.metrics.advance_width + 20.0);
}

#[test]
fn sum_movable_limits_inline_vs_display() {
    let bytes = load_stix_font();
    let font = FontFace::from_slice(&bytes, 0).unwrap();

    let formula = parse(MathInput::Latex(r"\sum_{i=1}^{n} x_i")).unwrap();
    let inline = layout(
        &formula,
        &font,
        &RenderOptions {
            font_size: 20.0,
            display_style: DisplayStyle::Inline,
            ..Default::default()
        },
    )
    .unwrap();
    let display = layout(
        &formula,
        &font,
        &RenderOptions {
            font_size: 20.0,
            display_style: DisplayStyle::Display,
            ..Default::default()
        },
    )
    .unwrap();

    let inline_h = inline.metrics.ascent + inline.metrics.descent;
    let display_h = display.metrics.ascent + display.metrics.descent;
    assert!(
        display_h > inline_h * 1.2,
        "display sum ({display_h}) should be taller than inline sum ({inline_h})"
    );
}

#[test]
fn tall_pmatrix_triggers_vertical_assembly() {
    let bytes = load_stix_font();
    let font = FontFace::from_slice(&bytes, 0).unwrap();
    let opts = RenderOptions {
        font_size: 20.0,
        display_style: DisplayStyle::Display,
        ..Default::default()
    };

    let tall = render(
        MathInput::Latex(r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \\ 5 & 6 \\ 7 & 8 \end{pmatrix}"),
        &font,
        &opts,
    )
    .unwrap();

    let glyph_count: usize = tall
        .items
        .iter()
        .map(|item| match item {
            DisplayItem::GlyphRun { glyphs, .. } => glyphs.len(),
            _ => 0,
        })
        .sum();
    // 8 digits + multi-part assembled left/right parens (> 2 glyphs for parens).
    assert!(
        glyph_count > 10,
        "expected assembled parentheses (>10 total glyphs), got {glyph_count}"
    );
}

#[test]
fn mtable_column_alignment_changes_cell_positions() {
    let bytes = load_stix_font();
    let font = FontFace::from_slice(&bytes, 0).unwrap();
    let opts = RenderOptions {
        font_size: 20.0,
        display_style: DisplayStyle::Display,
        ..Default::default()
    };

    let left_right = render(
        MathInput::MathMl(
            r#"<math><mtable columnalign="left right">
                <mtr><mtd><mn>1</mn></mtd><mtd><mn>1000</mn></mtd></mtr>
                <mtr><mtd><mn>1000</mn></mtd><mtd><mn>1</mn></mtd></mtr>
            </mtable></math>"#,
        ),
        &font,
        &opts,
    )
    .unwrap();

    let right_left = render(
        MathInput::MathMl(
            r#"<math><mtable columnalign="right left">
                <mtr><mtd><mn>1</mn></mtd><mtd><mn>1000</mn></mtd></mtr>
                <mtr><mtd><mn>1000</mn></mtd><mtd><mn>1</mn></mtd></mtr>
            </mtable></math>"#,
        ),
        &font,
        &opts,
    )
    .unwrap();

    let first_x = |dl: &mathrax::DisplayList| -> f32 {
        dl.items
            .iter()
            .find_map(|item| match item {
                DisplayItem::GlyphRun { glyphs, .. } => glyphs.first().map(|g| g.x),
                _ => None,
            })
            .unwrap()
    };

    // In `left right`, top-left `1` is at x=0; in `right left`, it is right-aligned to `1000`'s width.
    assert!(first_x(&right_left) > first_x(&left_right) + 10.0);
}

#[test]
fn quadratic_formula_svg_end_to_end() {
    let bytes = load_stix_font();
    let font = FontFace::from_slice(&bytes, 0).unwrap();
    let opts = RenderOptions {
        font_size: 24.0,
        display_style: DisplayStyle::Display,
        color: Some("#111".to_string()),
    };

    let dl = render(
        MathInput::Latex(r"\frac{-b \pm \sqrt{b^2 - 4ac}}{2a}"),
        &font,
        &opts,
    )
    .unwrap();
    assert!(dl.metrics.advance_width > 50.0);
    assert!(dl.metrics.ascent > 10.0);
    assert!(dl.metrics.descent > 5.0);
    assert!(dl.ink_bounds.width() > 50.0);

    let svg = to_svg(&dl, &font);
    assert!(svg.contains(r##"fill="#111""##));
}
