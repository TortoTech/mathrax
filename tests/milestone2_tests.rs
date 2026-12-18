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
fn fixed_accents_increase_ascent_and_render_glyphs_both_fonts() {
    for (name, font) in both_fonts() {
        let plain = render(MathInput::Latex("x"), &font, &opts()).expect("plain x");
        for tex in [r"\hat{x}", r"\bar{x}", r"\tilde{x}", r"\vec{x}", r"\dot{x}"] {
            let acc = render(MathInput::Latex(tex), &font, &opts()).expect(tex);
            assert!(
                acc.diagnostics.is_empty(),
                "{name} {tex} had diagnostics: {:?}",
                acc.diagnostics
            );
            assert!(
                acc.metrics.ascent > plain.metrics.ascent,
                "{name} {tex} should have greater ascent than plain x: {} vs {}",
                acc.metrics.ascent,
                plain.metrics.ascent
            );
            let glyph_count: usize = acc
                .items
                .iter()
                .map(|it| match it {
                    DisplayItem::GlyphRun { glyphs, .. } => glyphs.len(),
                    _ => 0,
                })
                .sum();
            assert!(
                glyph_count >= 2,
                "{name} {tex} should emit base + accent glyphs, got {glyph_count}"
            );
        }
    }
}

#[test]
fn overline_and_underline_emit_rules_and_expand_bounds_both_fonts() {
    for (name, font) in both_fonts() {
        let plain = render(MathInput::Latex("a+b"), &font, &opts()).expect("plain");
        let over = render(MathInput::Latex(r"\overline{a+b}"), &font, &opts()).expect("overline");
        let under =
            render(MathInput::Latex(r"\underline{a+b}"), &font, &opts()).expect("underline");

        assert!(over.metrics.ascent > plain.metrics.ascent, "{name}: overline ascent");
        assert!(under.metrics.descent > plain.metrics.descent, "{name}: underline descent");
        assert!(
            over.items.iter().any(|it| matches!(it, DisplayItem::Rect { .. })),
            "{name}: overline should emit a rect"
        );
        assert!(
            under.items.iter().any(|it| matches!(it, DisplayItem::Rect { .. })),
            "{name}: underline should emit a rect"
        );

        let svg = to_svg(&over, &font);
        assert!(svg.contains("<rect "), "{name}: overline SVG should contain <rect>");
    }
}

#[test]
fn wide_accents_stretch_for_wider_bases_both_fonts() {
    for (name, font) in both_fonts() {
        for cmd in [r"\widehat", r"\widetilde"] {
            let narrow =
                render(MathInput::Latex(&format!("{cmd}{{x}}")), &font, &opts()).expect("narrow");
            let wide = render(
                MathInput::Latex(&format!("{cmd}{{x+y+z}}")),
                &font,
                &opts(),
            )
            .expect("wide");
            assert!(narrow.diagnostics.is_empty(), "{name} {cmd} narrow diags");
            assert!(wide.diagnostics.is_empty(), "{name} {cmd} wide diags");
            assert!(
                wide.metrics.advance_width > narrow.metrics.advance_width * 2.0,
                "{name} {cmd} wide ({}) should be much wider than narrow ({})",
                wide.metrics.advance_width,
                narrow.metrics.advance_width
            );
        }
    }
}

#[test]
fn arrow_accents_stretch_and_clear_the_base_both_fonts() {
    const LONG: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZABCDEFGHIJKLMNOPQRSTUVWXYZ";
    for (name, font) in both_fonts() {
        for (command, symbol) in [
            ("overleftarrow", '←'),
            ("overrightarrow", '→'),
            ("overleftrightarrow", '↔'),
            ("underleftarrow", '←'),
            ("underrightarrow", '→'),
            ("underleftrightarrow", '↔'),
        ] {
            let under = command.starts_with("under");
            let mut previous_width = 0.0;
            for base in ["CD", "ABCD", LONG] {
                let tex = format!(r"\{command}{{{base}}}");
                let plain = render(MathInput::Latex(base), &font, &opts()).unwrap();
                let result = render(MathInput::Latex(&tex), &font, &opts()).unwrap();
                assert!(result.diagnostics.is_empty(), "{name} {tex}");

                // A wide arrow can consist of several glyphs with a shared baseline.
                let mut arrow = mathrax::InkBounds::empty();
                let mut parts = Vec::new();
                for item in &result.items {
                    if let DisplayItem::GlyphRun {
                        glyphs, font_size, ..
                    } = item
                    {
                        for g in glyphs.iter().filter(|g| g.y.abs() > 0.01) {
                            parts.push(g.glyph_id);
                            let m = font.glyph_metrics(ttf_parser::GlyphId(g.glyph_id), *font_size);
                            arrow.include_rect(
                                g.x + m.x_min,
                                g.y - m.ascent,
                                g.x + m.x_max,
                                g.y + m.descent,
                            );
                        }
                    }
                }
                assert!(arrow.width() > previous_width, "{name} {tex}");
                previous_width = arrow.width();
                if base == LONG {
                    // Allow for side bearings, but require the full span even beyond 32 extenders.
                    assert!(
                        (arrow.width() - plain.metrics.advance_width).abs()
                            < 0.3 * opts().font_size,
                        "{name} {command}: arrow {}, base {}",
                        arrow.width(),
                        plain.metrics.advance_width
                    );
                    // The ends of the font's assembly determine the arrow direction.
                    let recipe = font
                        .horizontal_assembly(font.glyph_index(symbol).unwrap())
                        .unwrap();
                    let first = recipe.parts.first().unwrap().glyph.0;
                    let last = recipe.parts.last().unwrap().glyph.0;
                    assert_eq!(parts.first(), Some(&first), "{name} {command} left end");
                    assert_eq!(parts.last(), Some(&last), "{name} {command} right end");
                }
                if under {
                    assert!(
                        result.metrics.descent > plain.metrics.descent,
                        "{name} {tex}"
                    );
                    assert!(arrow.min_y > plain.ink_bounds.max_y, "{name} {tex}");
                } else {
                    assert!(result.metrics.ascent > plain.metrics.ascent, "{name} {tex}");
                    assert!(arrow.max_y < plain.ink_bounds.min_y, "{name} {tex}");
                }
            }
        }
    }
}

#[test]
fn oversized_arrow_reports_approximation_without_unbounded_expansion() {
    let font = FontFace::default_math().unwrap();
    let tex = r"\overrightarrow{\hspace{1000000em}}";
    let result = render(MathInput::Latex(tex), &font, &opts()).unwrap();
    assert!(result.diagnostics.iter().any(|d| {
        d.level == mathrax::DiagnosticLevel::Approximate && d.message.contains("assembly")
    }));
    let glyph_count: usize = result
        .items
        .iter()
        .map(|item| match item {
            DisplayItem::GlyphRun { glyphs, .. } => glyphs.len(),
            _ => 0,
        })
        .sum();
    let recipe = font
        .horizontal_assembly(font.glyph_index('→').unwrap())
        .unwrap();
    assert_eq!(glyph_count, recipe.parts.len() + 4096);
}

#[test]
fn stretchy_arrows_expand_for_longer_labels_both_fonts() {
    for (name, font) in both_fonts() {
        let short =
            render(MathInput::Latex(r"A \xrightarrow{f} B"), &font, &opts()).expect("short");
        let long = render(
            MathInput::Latex(r"A \xrightarrow{f + g + h + k} B"),
            &font,
            &opts(),
        )
        .expect("long");
        let under_over = render(
            MathInput::Latex(r"A \xrightarrow[n \to \infty]{f} B"),
            &font,
            &opts(),
        )
        .expect("under_over");
        let left = render(MathInput::Latex(r"A \xleftarrow{g} B"), &font, &opts()).expect("left");

        for (label, dl) in [
            ("short", &short),
            ("long", &long),
            ("under_over", &under_over),
            ("left", &left),
        ] {
            assert!(
                dl.diagnostics.is_empty(),
                "{name} {label} diags: {:?}",
                dl.diagnostics
            );
        }
        assert!(
            long.metrics.advance_width > short.metrics.advance_width + 15.0,
            "{name}: long arrow ({}) should be significantly wider than short ({})",
            long.metrics.advance_width,
            short.metrics.advance_width
        );
        assert!(
            under_over.metrics.descent > short.metrics.descent,
            "{name}: under label should increase descent ({} vs {})",
            under_over.metrics.descent,
            short.metrics.descent
        );
    }
}

#[test]
fn mathml_accents_and_stretchy_arrows_match_latex_behavior_both_fonts() {
    for (name, font) in both_fonts() {
        let mml_hat = render(
            MathInput::MathMl(
                r#"<math display="block"><mover accent="true"><mi>x</mi><mo>^</mo></mover></math>"#,
            ),
            &font,
            &opts(),
        )
        .expect("mml hat");
        let tex_hat = render(MathInput::Latex(r"\hat{x}"), &font, &opts()).expect("tex hat");
        assert!(
            (mml_hat.metrics.advance_width - tex_hat.metrics.advance_width).abs() < 0.01
                && (mml_hat.metrics.ascent - tex_hat.metrics.ascent).abs() < 0.01,
            "{name}: MathML <mover accent='true'>^ should match \\hat{{x}}: mml=({}, {}) tex=({}, {})",
            mml_hat.metrics.advance_width,
            mml_hat.metrics.ascent,
            tex_hat.metrics.advance_width,
            tex_hat.metrics.ascent
        );

        let mml_over = render(
            MathInput::MathMl(
                r#"<math display="block"><mover accent="true"><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow><mo>&#xAF;</mo></mover></math>"#,
            ),
            &font,
            &opts(),
        )
        .expect("mml overbar");
        assert!(
            mml_over
                .items
                .iter()
                .any(|it| matches!(it, DisplayItem::Rect { .. })),
            "{name}: MathML overbar should emit rect"
        );

        let mml_under = render(
            MathInput::MathMl(
                r#"<math display="block"><munder accentunder="true"><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow><mo>_</mo></munder></math>"#,
            ),
            &font,
            &opts(),
        )
        .expect("mml underbar");
        assert!(
            mml_under
                .items
                .iter()
                .any(|it| matches!(it, DisplayItem::Rect { .. })),
            "{name}: MathML underbar should emit rect"
        );

        let mml_arrow_short = render(
            MathInput::MathMl(
                r#"<math display="block"><mover><mo>&#x2192;</mo><mi>f</mi></mover></math>"#,
            ),
            &font,
            &opts(),
        )
        .expect("mml arrow short");
        let mml_arrow_long = render(
            MathInput::MathMl(
                r#"<math display="block"><munderover><mo>&#x2192;</mo><mrow><mi>n</mi><mo>&#x2192;</mo><mo>&#x221E;</mo></mrow><mrow><mi>f</mi><mo>+</mo><mi>g</mi></mrow></munderover></math>"#,
            ),
            &font,
            &opts(),
        )
        .expect("mml arrow long");
        assert!(
            mml_arrow_long.metrics.advance_width > mml_arrow_short.metrics.advance_width + 10.0,
            "{name}: MathML stretchy arrow should expand ({} vs {})",
            mml_arrow_long.metrics.advance_width,
            mml_arrow_short.metrics.advance_width
        );
    }
}

#[test]
fn mathml_accent_false_and_under_accent_distinguished_both_fonts() {
    for (name, font) in both_fonts() {
        let over_true = render(
            MathInput::MathMl(
                r#"<math display="block"><mover accent="true"><mi>x</mi><mo>^</mo></mover></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        let over_false = render(
            MathInput::MathMl(
                r#"<math display="block"><mover accent="false"><mi>x</mi><mo>^</mo></mover></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(
            (over_true.metrics.ascent - over_false.metrics.ascent).abs() > 0.5,
            "{name}: accent='false' should differ from accent='true' ({} vs {})",
            over_true.metrics.ascent,
            over_false.metrics.ascent
        );

        let under_true = render(
            MathInput::MathMl(
                r#"<math display="block"><munder accentunder="true"><mi>x</mi><mo>~</mo></munder></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        let under_false = render(
            MathInput::MathMl(
                r#"<math display="block"><munder accentunder="false"><mi>x</mi><mo>~</mo></munder></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        let max_script_size = |dl: &mathrax::DisplayList| {
            dl.items
                .iter()
                .filter_map(|it| match it {
                    DisplayItem::GlyphRun { font_size, .. } => Some(*font_size),
                    _ => None,
                })
                .fold(f32::INFINITY, f32::min)
        };
        assert!(
            max_script_size(&under_true) > max_script_size(&under_false) + 1.0,
            "{name}: accentunder='true' should keep full size vs shrunk accentunder='false'"
        );

        let non_stretchy_bar = render(
            MathInput::MathMl(
                r#"<math display="block"><mover accent="true"><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow><mo stretchy="false">&#xAF;</mo></mover></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        assert!(
            !non_stretchy_bar
                .items
                .iter()
                .any(|it| matches!(it, DisplayItem::Rect { .. })),
            "{name}: stretchy='false' overbar should not emit a rule rect"
        );
    }
}

#[test]
fn mathml_stretchy_arrow_preserves_lspace_rspace_both_fonts() {
    for (name, font) in both_fonts() {
        let zero = render(
            MathInput::MathMl(
                r#"<math display="block"><mi>A</mi><mover><mo lspace="0em" rspace="0em">&#x2192;</mo><mi>f</mi></mover><mi>B</mi></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        let wide = render(
            MathInput::MathMl(
                r#"<math display="block"><mi>A</mi><mover><mo lspace="2em" rspace="2em">&#x2192;</mo><mi>f</mi></mover><mi>B</mi></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        let diff = wide.metrics.advance_width - zero.metrics.advance_width;
        assert!(
            (diff - 72.0).abs() < 0.05,
            "{name}: expected 4em (72px) spacing diff on stretchy arrow, got {diff}"
        );
    }
}

#[test]
fn flac_dtls_and_hat_advance_width_both_fonts() {
    for (name, font) in both_fonts() {
        let plain_x = render(MathInput::Latex("x"), &font, &opts()).unwrap();
        let hat_x = render(MathInput::Latex(r"\hat{x}"), &font, &opts()).unwrap();
        assert!(
            (hat_x.metrics.advance_width - plain_x.metrics.advance_width).abs() < 0.01,
            "{name}: \\hat{{x}} advance ({}) should match plain x ({})",
            hat_x.metrics.advance_width,
            plain_x.metrics.advance_width
        );

        let glyph_ids = |dl: &mathrax::DisplayList| -> Vec<u16> {
            dl.items
                .iter()
                .flat_map(|it| match it {
                    DisplayItem::GlyphRun { glyphs, .. } => {
                        glyphs.iter().map(|g| g.glyph_id).collect::<Vec<_>>()
                    }
                    _ => Vec::new(),
                })
                .collect()
        };

        let hat_tall = render(MathInput::Latex(r"\hat{\frac{a}{b}}"), &font, &opts()).unwrap();
        let hat_x_gids = glyph_ids(&hat_x);
        let hat_tall_gids = glyph_ids(&hat_tall);
        let hat_gid = ttf_parser::GlyphId(*hat_x_gids.last().unwrap());
        if let Some(expected_flat) = font.substitute_single_feature(hat_gid, *b"flac") {
            assert_eq!(
                *hat_tall_gids.last().unwrap(),
                expected_flat.0,
                "{name}: \\hat{{\\frac{{a}}{{b}}}} should use flattened (flac) accent glyph"
            );
        } else {
            assert_eq!(
                name, "NewCMMath",
                "{name}: expected flac feature for U+0302"
            );
        }

        let plain_i = render(MathInput::Latex("i"), &font, &opts()).unwrap();
        let hat_i = render(MathInput::Latex(r"\hat{i}"), &font, &opts()).unwrap();
        assert_ne!(
            glyph_ids(&plain_i)[0],
            glyph_ids(&hat_i)[0],
            "{name}: \\hat{{i}} should use dotless (dtls) base glyph"
        );
    }
}

#[test]
fn wide_accent_ink_width_and_arrow_assembly_joints_both_fonts() {
    for (name, font) in both_fonts() {
        let narrow = render(MathInput::Latex(r"\widehat{x}"), &font, &opts()).unwrap();
        let wide = render(MathInput::Latex(r"\widehat{x+y+z}"), &font, &opts()).unwrap();
        let last_glyph_ink_w = |dl: &mathrax::DisplayList| {
            let g = dl
                .items
                .iter()
                .rev()
                .find_map(|it| match it {
                    DisplayItem::GlyphRun { glyphs, font_size, .. } => {
                        glyphs.last().map(|g| (g.glyph_id, *font_size))
                    }
                    _ => None,
                })
                .expect("accent glyph");
            let m = font.glyph_metrics(ttf_parser::GlyphId(g.0), g.1);
            m.x_max - m.x_min
        };
        assert!(
            last_glyph_ink_w(&wide) > last_glyph_ink_w(&narrow) * 1.5,
            "{name}: wide hat accent ink ({}) should be wider than narrow ({})",
            last_glyph_ink_w(&wide),
            last_glyph_ink_w(&narrow)
        );

        for tex in [
            r"\xrightarrow{f+g+h+k}",
            r"\xleftarrow{f+g+h+k}",
        ] {
            let dl = render(MathInput::Latex(tex), &font, &opts()).unwrap();
            // Collect glyphs at baseline y == 0 (the assembled arrow parts).
            let mut arrow_parts: Vec<(f32, f32)> = Vec::new();
            for it in &dl.items {
                if let DisplayItem::GlyphRun { glyphs, font_size, .. } = it {
                    for g in glyphs {
                        if g.y.abs() < 0.01 {
                            let m = font.glyph_metrics(ttf_parser::GlyphId(g.glyph_id), *font_size);
                            arrow_parts.push((g.x, g.x + m.advance));
                        }
                    }
                }
            }
            assert!(
                arrow_parts.len() >= 2,
                "{name} {tex}: expected assembled arrow parts, got {}",
                arrow_parts.len()
            );
            for w in arrow_parts.windows(2) {
                assert!(
                    w[1].0 < w[0].1,
                    "{name} {tex}: expected positive overlap between adjacent parts, got {:?} -> {:?}",
                    w[0],
                    w[1]
                );
            }
        }
    }
}

#[test]
fn latex_optional_bracket_arg_handles_braces_and_spans() {
    let font = FontFace::default_math().unwrap();
    let ok = render(MathInput::Latex(r"\xrightarrow[{]}]{f}"), &font, &opts()).unwrap();
    assert!(
        ok.diagnostics.is_empty(),
        "braced ] in optional arg should parse cleanly: {:?}",
        ok.diagnostics
    );
    let mut above_count = 0usize;
    let mut below_count = 0usize;
    for it in &ok.items {
        if let DisplayItem::GlyphRun { glyphs, .. } = it {
            for g in glyphs {
                if g.y < -1.0 {
                    above_count += 1;
                } else if g.y > 1.0 {
                    below_count += 1;
                }
            }
        }
    }
    assert_eq!(above_count, 1, "expected 1 glyph (f) above arrow");
    assert_eq!(below_count, 1, "expected 1 glyph (]) below arrow");

    let empty_opt = render(MathInput::Latex(r"\xrightarrow[]{f}"), &font, &opts()).unwrap();
    let empty_above: usize = empty_opt
        .items
        .iter()
        .map(|it| match it {
            DisplayItem::GlyphRun { glyphs, .. } => glyphs.iter().filter(|g| g.y < -1.0).count(),
            _ => 0,
        })
        .sum();
    let empty_below: usize = empty_opt
        .items
        .iter()
        .map(|it| match it {
            DisplayItem::GlyphRun { glyphs, .. } => glyphs.iter().filter(|g| g.y > 1.0).count(),
            _ => 0,
        })
        .sum();
    assert_eq!(empty_above, 1, "empty [] should still place f above arrow");
    assert_eq!(empty_below, 0, "empty [] should place nothing below arrow");

    assert!(
        render(MathInput::Latex(r"\xrightarrow[abc{f}"), &font, &opts()).is_err(),
        "unclosed '[' should return ParseError"
    );
    assert!(
        render(MathInput::Latex(r"\xrightarrow[n]"), &font, &opts()).is_err(),
        "missing required overscript arg should return ParseError"
    );
    assert!(
        render(MathInput::Latex(r"\xrightarrow[n]{}"), &font, &opts()).is_ok(),
        "explicit empty overscript arg should succeed"
    );

    let bad = render(MathInput::Latex(r"\xrightarrow[\unknown]{f}"), &font, &opts()).unwrap();
    assert_eq!(bad.diagnostics.len(), 1);
    let span = bad.diagnostics[0].span.expect("diagnostic span");
    assert!(
        span.start >= 13,
        "diagnostic span should point to \\unknown inside input, got {:?}",
        span
    );
}

#[test]
fn mathml_arrow_accent_non_op_accent_mixed_and_stretch_stack_both_fonts() {
    for (name, font) in both_fonts() {
        // 1. Stretchy arrow respects accent="true" vs accent="false"
        let arrow_acc_t = render(
            MathInput::MathMl(
                r#"<math display="block"><mover accent="true"><mo>&#x2192;</mo><mo>^</mo></mover></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        let arrow_acc_f = render(
            MathInput::MathMl(
                r#"<math display="block"><mover accent="false"><mo>&#x2192;</mo><mo>^</mo></mover></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        let min_fs = |dl: &mathrax::DisplayList| {
            dl.items
                .iter()
                .filter_map(|it| match it {
                    DisplayItem::GlyphRun { font_size, .. } => Some(*font_size),
                    _ => None,
                })
                .fold(f32::INFINITY, f32::min)
        };
        assert!(
            min_fs(&arrow_acc_t) > min_fs(&arrow_acc_f) + 1.0,
            "{name}: arrow <mover accent='true'> should keep full font size"
        );

        // 2. Non-operator <munder accentunder="true"> (and ASCII case-insensitive "TRUE") keeps full font size
        for val in ["true", "TRUE"] {
            let under_mi_t = render(
                MathInput::MathMl(&format!(
                    r#"<math display="block"><munder accentunder="{val}"><mi>x</mi><mi>a</mi></munder></math>"#
                )),
                &font,
                &opts(),
            )
            .unwrap();
            assert!(
                (min_fs(&under_mi_t) - 18.0).abs() < 0.01,
                "{name}: <munder accentunder='{val}'> with <mi> should keep full 18px font size"
            );
        }

        // 3. Mixed <munderover accent="true"> preserves dtls on i
        let plain_i = render(MathInput::Latex("i"), &font, &opts()).unwrap();
        let mixed = render(
            MathInput::MathMl(
                r#"<math display="block"><munderover accent="true"><mi>i</mi><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow><mo>^</mo></munderover></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        let first_gid = |dl: &mathrax::DisplayList| {
            dl.items
                .iter()
                .find_map(|it| match it {
                    DisplayItem::GlyphRun { glyphs, .. } => glyphs.first().map(|g| g.glyph_id),
                    _ => None,
                })
                .unwrap()
        };
        assert_ne!(
            first_gid(&plain_i),
            first_gid(&mixed),
            "{name}: mixed <munderover accent='true'> on i should keep dotless i"
        );

        // 4. Non-combining glyph accent (←) is raised above x, not overlapping baseline
        let plain_x = render(MathInput::Latex("x"), &font, &opts()).unwrap();
        let over_left_arrow = render(
            MathInput::MathMl(
                r#"<math display="block"><mover accent="true"><mi>x</mi><mo stretchy="false">&#x2190;</mo></mover></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        let accent_y = over_left_arrow
            .items
            .iter()
            .rev()
            .find_map(|it| match it {
                DisplayItem::GlyphRun { glyphs, .. } => glyphs.last().map(|g| g.y),
                _ => None,
            })
            .unwrap();
        assert!(
            accent_y < -plain_x.metrics.ascent,
            "{name}: non-combining ← over x should sit above x ascent ({accent_y} vs -{})",
            plain_x.metrics.ascent
        );

        // 5. MathML Core StretchStackTopShiftUp baseline shift on <mover><mo>→</mo><mn>1</mn></mover>
        let arrow_one = render(
            MathInput::MathMl(
                r#"<math display="block"><mover><mo>&#x2192;</mo><mn>1</mn></mover></math>"#,
            ),
            &font,
            &opts(),
        )
        .unwrap();
        let label_y = arrow_one
            .items
            .iter()
            .rev()
            .find_map(|it| match it {
                DisplayItem::GlyphRun { glyphs, .. } => glyphs.last().map(|g| g.y),
                _ => None,
            })
            .unwrap();
        if name == "STIXTwoMath" {
            assert!(
                (-label_y - 22.68).abs() < 0.2,
                "STIX2 <mover><mo>→</mo><mn>1</mn></mover> label baseline should be ~22.68px above, got {}",
                -label_y
            );
        }
    }
}
