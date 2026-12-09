use std::fs;
use std::path::Path;

use mathrax::{render, DisplayStyle, FontFace, MathInput, RenderOptions};

fn load_both_fonts() -> (FontFace<'static>, Vec<u8>) {
    let newcm = FontFace::default_math().expect("bundled NewCMMath");
    let stix_bytes = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fonts/STIXTwoMath.otf"),
    )
    .expect("read STIXTwoMath.otf");
    (newcm, stix_bytes)
}

#[test]
fn wpt_mathml_space_like_elements_for_operator_form() {
    let (newcm, stix_bytes) = load_both_fonts();
    let stix = FontFace::from_slice(&stix_bytes, 0).unwrap();

    for font in [&newcm, &stix] {
        let opts = RenderOptions {
            font_size: 18.0,
            display_style: DisplayStyle::Inline,
            ..Default::default()
        };
        let bare_prefix = render(
            MathInput::MathMl("<math><mo>&#x2212;</mo><mi>x</mi></math>"),
            font,
            &opts,
        )
        .unwrap();

        // 1. Leading <mspace> is space-like -> `-` stays prefix.
        let with_mspace = render(
            MathInput::MathMl(
                r#"<math><mspace width="0.5em"/><mo>&#x2212;</mo><mi>x</mi></math>"#,
            ),
            font,
            &opts,
        )
        .unwrap();
        let diff_mspace = with_mspace.metrics.advance_width - bare_prefix.metrics.advance_width;
        assert!(
            (diff_mspace - 9.0).abs() < 0.1,
            "expected exactly 9px difference (prefix form preserved), got {diff_mspace}"
        );

        // 2. Per MathML Core, ALL <mtext> are space-like -> `-` stays prefix.
        let with_mtext = render(
            MathInput::MathMl("<math><mtext>A</mtext><mo>&#x2212;</mo><mi>x</mi></math>"),
            font,
            &opts,
        )
        .unwrap();
        let with_mtext_explicit_prefix = render(
            MathInput::MathMl(
                r#"<math><mtext>A</mtext><mo form="prefix">&#x2212;</mo><mi>x</mi></math>"#,
            ),
            font,
            &opts,
        )
        .unwrap();
        assert!(
            (with_mtext.metrics.advance_width - with_mtext_explicit_prefix.metrics.advance_width)
                .abs()
                < 1e-3,
            "<mtext>A</mtext> is space-like so following `-` must be prefix"
        );

        // 3. <mphantom><mi>a</mi></mphantom> is NOT space-like -> `-` becomes infix.
        let with_phantom_ident = render(
            MathInput::MathMl(
                "<math><mphantom><mi>a</mi></mphantom><mo>&#x2212;</mo><mi>x</mi></math>",
            ),
            font,
            &opts,
        )
        .unwrap();
        let with_phantom_explicit_infix = render(
            MathInput::MathMl(
                r#"<math><mphantom><mi>a</mi></mphantom><mo form="infix">&#x2212;</mo><mi>x</mi></math>"#,
            ),
            font,
            &opts,
        )
        .unwrap();
        assert!(
            (with_phantom_ident.metrics.advance_width
                - with_phantom_explicit_infix.metrics.advance_width)
                .abs()
                < 1e-3,
            "<mphantom><mi>a</mi></mphantom> is not space-like so following `-` must be infix"
        );
    }
}

#[test]
fn wpt_mathml_embellished_operator_no_double_spacing_and_fraction_wrapper() {
    let (newcm, stix_bytes) = load_both_fonts();
    let stix = FontFace::from_slice(&stix_bytes, 0).unwrap();

    for font in [&newcm, &stix] {
        let opts = RenderOptions {
            font_size: 18.0,
            display_style: DisplayStyle::Inline,
            ..Default::default()
        };
        let bare = render(
            MathInput::MathMl(
                r#"<math><mi>a</mi><mo lspace="0.5em" rspace="0.5em">+</mo><mi>b</mi></math>"#,
            ),
            font,
            &opts,
        )
        .unwrap();

        // 1. Two-level nested <mrow> with zero-width <mspace>: must NOT double-add lspace/rspace!
        let wrapped_two_levels = render(
            MathInput::MathMl(
                r#"<math><mi>a</mi><mrow><mspace width="0em"/><mrow><mspace width="0em"/><mo lspace="0.5em" rspace="0.5em">+</mo></mrow></mrow><mi>b</mi></math>"#,
            ),
            font,
            &opts,
        )
        .unwrap();
        assert!(
            (bare.metrics.advance_width - wrapped_two_levels.metrics.advance_width).abs() < 1e-3,
            "2-level nested embellished <mrow> must not double-add spacing: bare={} wrapped={}",
            bare.metrics.advance_width,
            wrapped_two_levels.metrics.advance_width
        );

        // 2. Inline <mfrac> with <mo> numerator: `em` resolves at the core <mo>'s scaled font size (18 * 0.7 = 12.6px).
        let frac_zero = render(
            MathInput::MathMl(
                r#"<math><mi>a</mi><mfrac><mo lspace="0em" rspace="0em">+</mo><mn>1</mn></mfrac><mi>b</mi></math>"#,
            ),
            font,
            &opts,
        )
        .unwrap();
        let frac_half = render(
            MathInput::MathMl(
                r#"<math><mi>a</mi><mfrac><mo lspace="0.5em" rspace="0.5em">+</mo><mn>1</mn></mfrac><mi>b</mi></math>"#,
            ),
            font,
            &opts,
        )
        .unwrap();
        let expected_delta = 18.0 * font.constants().script_scale_down;
        let actual_delta = frac_half.metrics.advance_width - frac_zero.metrics.advance_width;
        assert!(
            (actual_delta - expected_delta).abs() < 0.05,
            "inline <mfrac> numerator <mo> em spacing should be {expected_delta}px, got {actual_delta}px"
        );

        // 3. Display <mfrac> with <mo> numerator must NOT suppress independent operator spacing in denominator!
        let display_opts = RenderOptions {
            font_size: 18.0,
            display_style: DisplayStyle::Display,
            ..Default::default()
        };
        let den_narrow = render(
            MathInput::MathMl(
                r#"<math><mi>a</mi><mfrac><mo>+</mo><mrow><mi>x</mi><mo lspace="0em" rspace="0em">=</mo><mi>y</mi></mrow></mfrac><mi>b</mi></math>"#,
            ),
            font,
            &display_opts,
        )
        .unwrap();
        let den_wide = render(
            MathInput::MathMl(
                r#"<math><mi>a</mi><mfrac><mo>+</mo><mrow><mi>x</mi><mo lspace="0.5em" rspace="0.5em">=</mo><mi>y</mi></mrow></mfrac><mi>b</mi></math>"#,
            ),
            font,
            &display_opts,
        )
        .unwrap();
        let den_delta = den_wide.metrics.advance_width - den_narrow.metrics.advance_width;
        assert!(
            (den_delta - 18.0).abs() < 0.05,
            "denominator operator spacing must not be suppressed (expected 18px, got {den_delta}px)"
        );
    }
}

#[test]
fn wpt_mathml_invisible_operators_zero_ink_and_zero_spacing() {
    let (newcm, stix_bytes) = load_both_fonts();
    let stix = FontFace::from_slice(&stix_bytes, 0).unwrap();
    let opts = RenderOptions::default();

    for font in [&newcm, &stix] {
        let baseline =
            render(MathInput::MathMl("<math><mi>f</mi><mi>x</mi></math>"), font, &opts).unwrap();
        for op in ["&#x2061;", "&#x2062;", "&#x2063;", "&#x2064;"] {
            let mml = format!("<math><mi>f</mi><mo>{op}</mo><mi>x</mi></math>");
            let dl = render(MathInput::MathMl(&mml), font, &opts).unwrap();
            assert!(
                dl.diagnostics.is_empty(),
                "invisible operator {op} should not emit diagnostics: {:?}",
                dl.diagnostics
            );
            assert_eq!(
                dl.items, baseline.items,
                "invisible operator {op} must produce zero ink"
            );
            assert!(
                (dl.metrics.advance_width - baseline.metrics.advance_width).abs() < 1e-3,
                "invisible operator {op} must have zero default spacing"
            );
        }
    }
}

#[test]
fn latex_explicit_spaces_and_integral_limits() {
    let (newcm, stix_bytes) = load_both_fonts();
    let stix = FontFace::from_slice(&stix_bytes, 0).unwrap();

    for font in [&newcm, &stix] {
        let opts = RenderOptions {
            font_size: 18.0,
            display_style: DisplayStyle::Display,
            ..Default::default()
        };

        // 1. Explicit positive thin space (\, = 3/18 em = 3px) ADDS to relation spacing, never replaces it.
        let rel = render(MathInput::Latex("a=b"), font, &opts).unwrap();
        let rel_plus_thin = render(MathInput::Latex(r"a\,=b"), font, &opts).unwrap();
        let diff_thin = rel_plus_thin.metrics.advance_width - rel.metrics.advance_width;
        assert!(
            (diff_thin - 3.0).abs() < 0.05,
            "a\\,=b should be 3px wider than a=b, got {diff_thin}"
        );

        // 2. Negative thin space inside braces a{\!\!}b (-6/18 em = -6px) must not be clamped to 0.
        let ab = render(MathInput::Latex("ab"), font, &opts).unwrap();
        let ab_tight = render(MathInput::Latex(r"a{\!\!}b"), font, &opts).unwrap();
        let diff_neg = ab.metrics.advance_width - ab_tight.metrics.advance_width;
        assert!(
            (diff_neg - 6.0).abs() < 0.05,
            "a{{\\!\\!}}b should be 6px narrower than ab, got {diff_neg}"
        );

        // 3. \int_0^1 vs \int\limits_0^1
        let side = render(MathInput::Latex(r"\int_0^1 f(x)\,dx"), font, &opts).unwrap();
        let stacked = render(MathInput::Latex(r"\int\limits_0^1 f(x)\,dx"), font, &opts).unwrap();
        let side_h = side.metrics.ascent + side.metrics.descent;
        let stacked_h = stacked.metrics.ascent + stacked.metrics.descent;
        assert!(
            stacked_h > side_h * 1.15,
            "\\int\\limits ({stacked_h}) should be taller than side-script \\int ({side_h})"
        );
    }
}
