use mathrax::{render, to_svg, DisplayItem, DisplayStyle, FontFace, MathInput, RenderOptions};

const STIX_FONT: &[u8] = include_bytes!("fixtures/fonts/STIXTwoMath.otf");

fn both_fonts() -> [(&'static str, FontFace<'static>); 2] {
    [
        ("NewCMMath", FontFace::default_math().expect("bundled NewCMMath")),
        (
            "STIXTwoMath",
            FontFace::from_slice(STIX_FONT, 0).expect("STIXTwoMath"),
        ),
    ]
}

fn opts() -> RenderOptions {
    RenderOptions {
        font_size: 18.0,
        display_style: DisplayStyle::Display,
        ..Default::default()
    }
}

#[test]
fn latex_cases_aligned_binom_and_matrix_variants_both_fonts() {
    for (name, font) in both_fonts() {
        let cases = render(
            MathInput::Latex(r"|x| = \begin{cases} x & x \ge 0 \\ -x & x < 0 \end{cases}"),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(cases.diagnostics.is_empty(), "{name}: cases diags: {:?}", cases.diagnostics);
        assert!(cases.metrics.ascent + cases.metrics.descent > 30.0, "{name}: cases height");

        let aligned = render(
            MathInput::Latex(r"\begin{aligned} a + b &= c \\ x &= y + z \end{aligned}"),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(aligned.diagnostics.is_empty(), "{name}: aligned diags");

        let binom = render(MathInput::Latex(r"\binom{n}{k}"), &font, &opts()).unwrap();
        assert!(binom.diagnostics.is_empty(), "{name}: binom diags");
        assert!(
            !binom.items.iter().any(|it| matches!(it, DisplayItem::Rect { .. })),
            "{name}: \\binom should not emit a fraction bar"
        );

        for env in ["vmatrix", "Vmatrix", "Bmatrix"] {
            let tex = format!(r"\begin{{{env}}} a & b \\ c & d \end{{{env}}}");
            let dl = render(MathInput::Latex(&tex), &font, &opts()).unwrap();
            assert!(dl.diagnostics.is_empty(), "{name} {env} diags: {:?}", dl.diagnostics);
        }

        let substack = render(
            MathInput::Latex(r"\sum_{\substack{1 \le i \le n \\ i \ne j}} a_{ij}"),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(substack.diagnostics.is_empty(), "{name}: substack diags");
    }
}

#[test]
fn latex_boxed_and_cancel_emit_rects_and_diagonal_paths_both_fonts() {
    for (name, font) in both_fonts() {
        let boxed = render(MathInput::Latex(r"\boxed{E = mc^2}"), &font, &opts()).unwrap();
        assert!(boxed.diagnostics.is_empty(), "{name}: boxed diags");
        let rect_count = boxed
            .items
            .iter()
            .filter(|it| matches!(it, DisplayItem::Rect { .. }))
            .count();
        assert_eq!(rect_count, 4, "{name}: \\boxed should emit 4 border rects");

        let cancel = render(MathInput::Latex(r"\cancel{x + y}"), &font, &opts()).unwrap();
        assert!(cancel.diagnostics.is_empty(), "{name}: cancel diags");
        assert!(
            cancel.items.iter().any(|it| matches!(it, DisplayItem::Path { .. })),
            "{name}: \\cancel should emit diagonal strike path"
        );
        let svg = to_svg(&cancel, &font);
        assert!(svg.contains("<path "), "{name}: cancel SVG should contain <path>");
    }
}

#[test]
fn mathml_mpadded_adjusts_dimensions_and_offsets_both_fonts() {
    for (name, font) in both_fonts() {
        let plain = render(MathInput::MathMl("<math><mi>x</mi></math>"), &font, &opts()).unwrap();
        let padded = render(
            MathInput::MathMl(
                r#"<math><mpadded width="+1em" height="+0.5em" depth="+0.5em" lspace="0.5em" voffset="0.25em"><mi>x</mi></mpadded></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(padded.diagnostics.is_empty(), "{name}: mpadded diags");
        assert!(
            (padded.metrics.advance_width - (plain.metrics.advance_width + 18.0)).abs() < 0.05,
            "{name}: mpadded width +1em"
        );
        assert!(
            (padded.metrics.ascent - (plain.metrics.ascent + 9.0)).abs() < 0.05,
            "{name}: mpadded height +0.5em"
        );
        assert!(
            (padded.metrics.descent - (plain.metrics.descent + 9.0)).abs() < 0.05,
            "{name}: mpadded depth +0.5em"
        );
    }
}

#[test]
fn mathml_mmultiscripts_places_prescripts_before_base_and_postscripts_after_both_fonts() {
    for (name, font) in both_fonts() {
        let dl = render(
            MathInput::MathMl(
                r#"<math display="block"><mmultiscripts><mi>X</mi><mi>a</mi><mi>b</mi><mprescripts/><mn>1</mn><mn>2</mn></mmultiscripts></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(dl.diagnostics.is_empty(), "{name}: mmultiscripts diags");

        let mut xs: Vec<(f32, f32)> = Vec::new();
        for it in &dl.items {
            if let DisplayItem::GlyphRun { glyphs, .. } = it {
                for g in glyphs {
                    xs.push((g.x, g.y));
                }
            }
        }
        // Expect 5 glyphs: pre_sub(1), pre_sup(2), base(X), post_sub(a), post_sup(b).
        assert_eq!(xs.len(), 5, "{name}: expected 5 glyphs in mmultiscripts");
        let base_x = xs[2].0;
        assert!(xs[0].0 < base_x && xs[1].0 < base_x, "{name}: prescripts should be left of base");
        assert!(xs[3].0 > base_x && xs[4].0 > base_x, "{name}: postscripts should be right of base");
    }
}

#[test]
fn mathml_menclose_box_and_strikes_both_fonts() {
    for (name, font) in both_fonts() {
        let mbox = render(
            MathInput::MathMl(r#"<math><menclose notation="box"><mi>x</mi></menclose></math>"#),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(mbox.diagnostics.is_empty(), "{name}: menclose box diags");
        let rect_count = mbox
            .items
            .iter()
            .filter(|it| matches!(it, DisplayItem::Rect { .. }))
            .count();
        assert_eq!(rect_count, 4, "{name}: menclose box should emit 4 rects");

        let strike = render(
            MathInput::MathMl(
                r#"<math><menclose notation="updiagonalstrike downdiagonalstrike"><mi>x</mi></menclose></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(strike.diagnostics.is_empty(), "{name}: menclose strike diags");
        let path_count = strike
            .items
            .iter()
            .filter(|it| matches!(it, DisplayItem::Path { .. }))
            .count();
        assert_eq!(path_count, 2, "{name}: double diagonal strike should emit 2 paths");

        let rounded = render(
            MathInput::MathMl(
                r#"<math><menclose notation="roundedbox"><mi>x</mi></menclose></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        assert_eq!(
            rounded.diagnostics.len(),
            1,
            "{name}: roundedbox should emit Approximate diagnostic"
        );
    }
}

#[test]
fn milestone3_review_edge_cases_both_fonts() {
    for (name, font) in both_fonts() {
        // 1. \substack with nested matrix & accurate diagnostic span
        let nested = render(
            MathInput::Latex(r"\substack{\begin{matrix}a\\b\end{matrix}\\c}"),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(nested.diagnostics.is_empty(), "{name}: nested substack diags");

        let bad_sub = render(MathInput::Latex(r"x+\substack{a\\\unknown}"), &font, &opts()).unwrap();
        assert_eq!(bad_sub.diagnostics.len(), 1);
        let span = bad_sub.diagnostics[0].span.unwrap();
        assert!(
            span.start >= 15,
            "{name}: substack diagnostic span should point into original input, got {:?}",
            span
        );

        // 2. <mmultiscripts> malformed fallback & shared baseline across pairs
        let malformed = render(
            MathInput::MathMl(
                r#"<math><mmultiscripts><mi>X</mi><mi>a</mi><mprescripts/><mn>1</mn><mn>2</mn></mmultiscripts></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(
            !malformed.diagnostics.is_empty(),
            "{name}: odd postscript count before <mprescripts/> should emit diagnostic"
        );

        let multi = render(
            MathInput::MathMl(
                r#"<math display="block"><mmultiscripts><mi>X</mi><mi>a</mi><none/><mfrac><mn>1</mn><mn>2</mn></mfrac><mi>b</mi></mmultiscripts></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(multi.diagnostics.is_empty(), "{name}: multi-pair mmultiscripts diags");
        // Verify first subscript `a` (glyph index 1) is shifted down to share baseline with the fraction subscript.
        let mut glyph_ys = Vec::new();
        for it in &multi.items {
            if let DisplayItem::GlyphRun { glyphs, .. } = it {
                for g in glyphs {
                    glyph_ys.push(g.y);
                }
            }
        }
        let single_sub = render(
            MathInput::MathMl(r#"<math display="block"><msub><mi>X</mi><mi>a</mi></msub></math>"#),
            &font,
            &opts(),
        )
        .unwrap();
        let single_sub_y = single_sub
            .items
            .iter()
            .rev()
            .find_map(|it| match it {
                DisplayItem::GlyphRun { glyphs, .. } => glyphs.last().map(|g| g.y),
                _ => None,
            })
            .unwrap();
        assert!(
            glyph_ys[1] > single_sub_y + 1.0,
            "{name}: first subscript ({}) should share deeper baseline than bare X_a ({})",
            glyph_ys[1],
            single_sub_y
        );

        // 3. <mpadded> px units independent of font_size & pseudo-unit diagnostic
        let big_opts = RenderOptions {
            font_size: 36.0,
            display_style: DisplayStyle::Display,
            ..Default::default()
        };
        let px_pad = render(
            MathInput::MathMl(
                r#"<math><mpadded width="16px" lspace="4px"><mi>x</mi></mpadded></math>"#,
            ),
            &font,
            &big_opts,
        )
        .unwrap();
        assert!(
            (px_pad.metrics.advance_width - 16.0).abs() < 0.05,
            "{name}: 16px mpadded width at 36px font should stay 16px, got {}",
            px_pad.metrics.advance_width
        );
        let pseudo = render(
            MathInput::MathMl(
                r#"<math><mpadded width="+50%width"><mi>x</mi></mpadded></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(
            !pseudo.diagnostics.is_empty(),
            "{name}: unsupported MathML 3 pseudo-unit should emit diagnostic"
        );

        // 4. LaTeX environment trailing \\ & mismatched/unclosed \end
        let cases_one = render(
            MathInput::Latex(r"\begin{cases} a & b \end{cases}"),
            &font,
            &opts(),
        )
        .unwrap();
        let cases_trail = render(
            MathInput::Latex(r"\begin{cases} a & b \\ \end{cases}"),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(
            (cases_one.metrics.ascent + cases_one.metrics.descent
                - (cases_trail.metrics.ascent + cases_trail.metrics.descent))
                .abs()
                < 0.05,
            "{name}: trailing \\\\ before \\end{{cases}} should not add empty row"
        );
        assert!(
            render(MathInput::Latex(r"\begin{cases} a & b \end{matrix}"), &font, &opts()).is_err(),
            "{name}: mismatched \\end should error"
        );
        assert!(
            render(MathInput::Latex(r"\begin{cases} a & b"), &font, &opts()).is_err(),
            "{name}: unclosed environment should error"
        );

        // 5. aligned uses DisplayStyle & inline \boxed uses DisplayStyle
        let aligned_frac = render(
            MathInput::Latex(r"\begin{aligned} x &= \frac{1}{2} \end{aligned}"),
            &font,
            &opts(),
        )
        .unwrap();
        let max_fs = aligned_frac
            .items
            .iter()
            .filter_map(|it| match it {
                DisplayItem::GlyphRun { font_size, .. } => Some(*font_size),
                _ => None,
            })
            .fold(0.0_f32, f32::max);
        assert!(
            (max_fs - 18.0).abs() < 0.01,
            "{name}: aligned should use DisplayStyle (18px)"
        );

        let inline_opts = RenderOptions {
            font_size: 18.0,
            display_style: DisplayStyle::Inline,
            ..Default::default()
        };
        let boxed_frac = render(
            MathInput::Latex(r"\boxed{\frac{1}{2}}"),
            &font,
            &inline_opts,
        )
        .unwrap();
        let inline_frac = render(MathInput::Latex(r"\frac{1}{2}"), &font, &inline_opts).unwrap();
        assert!(
            boxed_frac.metrics.ascent > inline_frac.metrics.ascent + 4.0,
            "{name}: inline \\boxed{{\\frac{{1}}{{2}}}} should use DisplayStyle"
        );

        // 6. aligned &= and &+ preserve TeX operator spacing (equal to &{}= and &{}+)
        let al_eq = render(
            MathInput::Latex(r"\begin{aligned} x &= y \end{aligned}"),
            &font,
            &opts(),
        )
        .unwrap();
        let al_eq_ord = render(
            MathInput::Latex(r"\begin{aligned} x &{}= y \end{aligned}"),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(
            (al_eq.metrics.advance_width - al_eq_ord.metrics.advance_width).abs() < 0.01,
            "{name}: aligned x&=y ({}) should match x&{{}}=y ({})",
            al_eq.metrics.advance_width,
            al_eq_ord.metrics.advance_width
        );

        // 7. \end {cases} with whitespace succeeds
        let spaced_end = render(
            MathInput::Latex(r"\begin{cases} a & b \end {cases}"),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(spaced_end.diagnostics.is_empty(), "{name}: \\end {{cases}} should succeed");

        // 8. <mmultiscripts> single postscript pair matches <msubsup> exact baseline,
        //    and empty / leading-<mprescripts/> fall back to mrow with diagnostic
        let msub_sup = render(
            MathInput::MathMl(
                r#"<math display="block"><msubsup><mi>X</mi><mfrac><mn>1</mn><mn>2</mn></mfrac><mfrac><mn>3</mn><mn>4</mn></mfrac></msubsup></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        let mmulti_one = render(
            MathInput::MathMl(
                r#"<math display="block"><mmultiscripts><mi>X</mi><mfrac><mn>1</mn><mn>2</mn></mfrac><mfrac><mn>3</mn><mn>4</mn></mfrac></mmultiscripts></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(
            (msub_sup.metrics.ascent - mmulti_one.metrics.ascent).abs() < 0.01
                && (msub_sup.metrics.descent - mmulti_one.metrics.descent).abs() < 0.01,
            "{name}: single-pair mmultiscripts should match msubsup exactly"
        );
        let empty_mm = render(MathInput::MathMl("<math><mmultiscripts/></math>"), &font, &opts()).unwrap();
        assert!(!empty_mm.diagnostics.is_empty(), "{name}: empty mmultiscripts should emit diagnostic");
        let lead_pre = render(
            MathInput::MathMl("<math><mmultiscripts><mprescripts/><mn>1</mn><mn>2</mn></mmultiscripts></math>"),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(!lead_pre.diagnostics.is_empty(), "{name}: leading mprescripts should emit diagnostic");

        // 9. <mpadded> rejects non-finite values (inf / NaN) with diagnostic
        let inf_pad = render(
            MathInput::MathMl(r#"<math><mpadded width="1e999px" lspace="NaNpx"><mi>x</mi></mpadded></math>"#),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(
            inf_pad.metrics.advance_width.is_finite(),
            "{name}: non-finite mpadded width must not produce inf"
        );
        assert!(
            inf_pad.diagnostics.len() >= 2,
            "{name}: inf and NaN mpadded attributes should emit diagnostics"
        );
        let em_overflow = render(
            MathInput::MathMl(
                r#"<math><mpadded width="2e38em" lspace="2e38em"><mi>x</mi></mpadded></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(
            em_overflow.metrics.advance_width.is_finite(),
            "{name}: em overflow in layout must stay finite"
        );
        assert!(
            em_overflow.diagnostics.len() >= 2,
            "{name}: em overflow in layout should emit diagnostics"
        );
        // Composed overflow (height+depth, nested lspace, adjacent widths) returns Err.
        for bad_mml in [
            r#"<math><mpadded height="2e38px" depth="2e38px"><mi>x</mi></mpadded></math>"#,
            r#"<math><mpadded lspace="2e38px"><mpadded lspace="2e38px"><mi>x</mi></mpadded></mpadded></math>"#,
            r#"<math><mpadded width="2e38px"><mi>x</mi></mpadded><mpadded width="2e38px"><mi>y</mi></mpadded></math>"#,
        ] {
            assert!(
                render(MathInput::MathMl(bad_mml), &font, &opts()).is_err(),
                "{name}: composed overflow should return Err for {bad_mml}"
            );
        }
        // <mspace width="NaNem"/> inside <menclose notation="updiagonalstrike"> must not produce NaN in SVG.
        let nan_space_strike = render(
            MathInput::MathMl(
                r#"<math><mpadded width="1em"><menclose notation="updiagonalstrike"><mspace width="NaNem"/></menclose></mpadded></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        let svg = to_svg(&nan_space_strike, &font);
        assert!(
            !svg.contains("NaN") && !svg.contains("inf"),
            "{name}: SVG must never contain NaN or inf"
        );
    }
}
