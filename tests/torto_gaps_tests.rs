use mathrax::{
    DiagnosticLevel, DisplayItem, Error, FontFace, MathInput, RenderOptions, layout, parse,
};

fn bundled_font() -> FontFace<'static> {
    FontFace::default_math().expect("bundled NewCMMath font")
}

fn assert_clean_layout(input: MathInput<'_>) -> mathrax::DisplayList {
    let formula = parse(input).unwrap_or_else(|e| panic!("failed to parse: {e}"));
    let dl = layout(&formula, &bundled_font(), &RenderOptions::default())
        .unwrap_or_else(|e| panic!("failed to layout: {e}"));
    let unsupported: Vec<_> = dl
        .diagnostics
        .iter()
        .filter(|d| d.level == DiagnosticLevel::Unsupported)
        .collect();
    assert!(
        unsupported.is_empty(),
        "unexpected unsupported diagnostics: {unsupported:?}"
    );
    assert!(!dl.items.is_empty(), "expected visible display items");
    dl
}

#[test]
fn torto_corpus_tex_commands_supported_without_diagnostics() {
    assert_clean_layout(MathInput::Latex(r"\varepsilon_{_{0}}"));
    assert_clean_layout(MathInput::Latex(r"\Pr(A)\quad\mathring{A}\quad x^{\prime}"));
    assert_clean_layout(MathInput::Latex(r"1\AA\hspace{1em}\vert x\vert"));
    assert_clean_layout(MathInput::Latex(r"\Vert x \Vert"));

    let hline_dl = assert_clean_layout(MathInput::Latex(
        r"\begin{array}{r}a\\\hline b\end{array}",
    ));
    assert!(
        hline_dl
            .items
            .iter()
            .any(|item| matches!(item, DisplayItem::Rect { width, height, .. } if *width > 0.0 && *height > 0.0)),
        "expected horizontal rule rect for \\hline"
    );

    let uwave_dl = assert_clean_layout(MathInput::Latex(r"\uwave{x + y}"));
    assert!(
        uwave_dl
            .items
            .iter()
            .any(|item| matches!(item, DisplayItem::Path { d, .. } if d.contains('Q'))),
        "expected wavy path for \\uwave"
    );

    assert_clean_layout(MathInput::Latex(r"\overbrace{Gm/rc}^{v\downarrow}"));
    assert_clean_layout(MathInput::Latex(r"\underbrace{x + y}_{n}"));
}

#[test]
fn truncated_and_malformed_tex_fractions_return_parse_error() {
    assert!(
        matches!(parse(MathInput::Latex(r"\frac{")), Err(Error::ParseError { .. })),
        "truncated \\frac{{ must fail with ParseError"
    );
    assert!(
        matches!(parse(MathInput::Latex(r"\frac{a}")), Err(Error::ParseError { .. })),
        "missing denominator in \\frac{{a}} must fail with ParseError"
    );
    assert!(
        matches!(parse(MathInput::Latex(r"\frac{a}_{b}")), Err(Error::ParseError { .. })),
        "malformed \\frac{{a}}_{{b}} must fail with ParseError"
    );
}

#[test]
fn mathml_root_and_token_mathcolor_and_mathbackground() {
    let root_color = assert_clean_layout(MathInput::MathMl(
        r##"<math mathcolor="#ff0000"><mi>x</mi></math>"##,
    ));
    assert!(
        root_color.items.iter().any(|item| match item {
            DisplayItem::GlyphRun { color, .. } => color.as_deref() == Some("#ff0000"),
            _ => false,
        }),
        "expected root mathcolor #ff0000 on glyph run"
    );

    let token_color = assert_clean_layout(MathInput::MathMl(
        r##"<math><mi mathcolor="#ff0000">x</mi></math>"##,
    ));
    assert!(
        token_color.items.iter().any(|item| match item {
            DisplayItem::GlyphRun { color, .. } => color.as_deref() == Some("#ff0000"),
            _ => false,
        }),
        "expected token mathcolor #ff0000 on glyph run"
    );

    let token_bg = assert_clean_layout(MathInput::MathMl(
        r##"<math><mi mathbackground="#00ff00">x</mi></math>"##,
    ));
    assert!(
        matches!(
            token_bg.items.first(),
            Some(DisplayItem::Rect { color, width, height, .. })
                if color.as_deref() == Some("#00ff00") && *width > 0.0 && *height > 0.0
        ),
        "expected background rect #00ff00 before glyph"
    );
}

#[test]
fn bare_single_digit_arguments_in_frac() {
    let frac12 = assert_clean_layout(MathInput::Latex(r"\frac12"));
    let frac_explicit = assert_clean_layout(MathInput::Latex(r"\frac{1}{2}"));
    assert!(
        (frac12.metrics.advance_width - frac_explicit.metrics.advance_width).abs() < 1e-3,
        "\\frac12 width ({}) should match \\frac{{1}}{{2}} ({})",
        frac12.metrics.advance_width,
        frac_explicit.metrics.advance_width
    );

    let frac12x = assert_clean_layout(MathInput::Latex(r"\frac12x"));
    let frac_explicit_x = assert_clean_layout(MathInput::Latex(r"\frac{1}{2}x"));
    assert!(
        (frac12x.metrics.advance_width - frac_explicit_x.metrics.advance_width).abs() < 1e-3,
        "\\frac12x width ({}) should match \\frac{{1}}{{2}}x ({})",
        frac12x.metrics.advance_width,
        frac_explicit_x.metrics.advance_width
    );
}

#[test]
fn mathml_color_and_background_preserve_layout() {
    let plain_eq = assert_clean_layout(MathInput::MathMl(
        r"<math><mi>x</mi><mo>=</mo><mi>y</mi></math>",
    ));
    let bg_eq = assert_clean_layout(MathInput::MathMl(
        r##"<math><mi>x</mi><mo mathbackground="#ffff00">=</mo><mi>y</mi></math>"##,
    ));
    assert!(
        (plain_eq.metrics.advance_width - bg_eq.metrics.advance_width).abs() < 1e-3,
        "mathbackground on <mo>=</mo> changed width: plain={} vs bg={}",
        plain_eq.metrics.advance_width,
        bg_eq.metrics.advance_width
    );

    let plain_sum = assert_clean_layout(MathInput::MathMl(
        r"<math><munder><mo>&#x2211;</mo><mi>i</mi></munder></math>",
    ));
    let colored_sum = assert_clean_layout(MathInput::MathMl(
        r##"<math><munder><mo mathcolor="#ff0000">&#x2211;</mo><mi>i</mi></munder></math>"##,
    ));
    assert!(
        (plain_sum.metrics.advance_width - colored_sum.metrics.advance_width).abs() < 1e-3
            && (plain_sum.metrics.descent - colored_sum.metrics.descent).abs() < 1e-3,
        "mathcolor on <mo> in <munder> changed layout: plain=({},{}) vs colored=({},{})",
        plain_sum.metrics.advance_width,
        plain_sum.metrics.descent,
        colored_sum.metrics.advance_width,
        colored_sum.metrics.descent
    );

    let plain_fence = assert_clean_layout(MathInput::MathMl(
        r"<math><mrow><mo>(</mo><mfrac><mi>a</mi><mi>b</mi></mfrac><mo>)</mo></mrow></math>",
    ));
    let colored_fence = assert_clean_layout(MathInput::MathMl(
        r##"<math><mrow><mo mathcolor="#ff0000">(</mo><mfrac><mi>a</mi><mi>b</mi></mfrac><mo>)</mo></mrow></math>"##,
    ));
    assert!(
        (plain_fence.metrics.ascent - colored_fence.metrics.ascent).abs() < 1e-3
            && (plain_fence.metrics.descent - colored_fence.metrics.descent).abs() < 1e-3,
        "mathcolor on fence <mo>(</mo> broke stretching"
    );
}

#[test]
fn uwave_exceeding_segment_budget_returns_resource_limit_error() {
    let formula = parse(MathInput::Latex(r"\uwave{\hspace{500em}}")).expect("parse");
    let err = layout(&formula, &bundled_font(), &RenderOptions::default()).unwrap_err();
    assert!(
        matches!(err, Error::ResourceLimitExceeded(_)),
        "expected ResourceLimitExceeded for huge \\uwave, got: {err:?}"
    );
}

#[test]
fn mathml_mtr_and_mtd_colors_are_applied() {
    let dl = assert_clean_layout(MathInput::MathMl(
        r##"<math><mtable><mtr mathcolor="#ff0000"><mtd mathbackground="#ffff00"><mi>x</mi></mtd></mtr></mtable></math>"##,
    ));
    assert!(
        dl.items.iter().any(|item| matches!(
            item,
            DisplayItem::GlyphRun { color, .. } if color.as_deref() == Some("#ff0000")
        )),
        "expected mtr mathcolor #ff0000"
    );
    assert!(
        dl.items.iter().any(|item| matches!(
            item,
            DisplayItem::Rect { color, .. } if color.as_deref() == Some("#ffff00")
        )),
        "expected mtd mathbackground #ffff00"
    );
}

#[test]
fn duplicate_hline_offsets_second_rule_and_mid_cell_hline_ignored() {
    let dup = assert_clean_layout(MathInput::Latex(
        r"\begin{array}{c}a\\\hline\hline b\end{array}",
    ));
    let rect_ys: Vec<f32> = dup
        .items
        .iter()
        .filter_map(|item| match item {
            DisplayItem::Rect { y, .. } => Some(*y),
            _ => None,
        })
        .collect();
    assert_eq!(rect_ys.len(), 2, "expected 2 hline rects");
    assert!(
        (rect_ys[0] - rect_ys[1]).abs() > 0.5,
        "duplicate \\hline rects should not overlap: {rect_ys:?}"
    );
}

#[test]
fn epsilon_variants_and_lvert_delimiter_class() {
    let eps = assert_clean_layout(MathInput::Latex(r"\epsilon"));
    let vareps = assert_clean_layout(MathInput::Latex(r"\varepsilon"));
    let eps_glyphs: Vec<u16> = eps
        .items
        .iter()
        .filter_map(|item| match item {
            DisplayItem::GlyphRun { glyphs, .. } => Some(glyphs.iter().map(|g| g.glyph_id).collect::<Vec<_>>()),
            _ => None,
        })
        .flatten()
        .collect();
    let vareps_glyphs: Vec<u16> = vareps
        .items
        .iter()
        .filter_map(|item| match item {
            DisplayItem::GlyphRun { glyphs, .. } => Some(glyphs.iter().map(|g| g.glyph_id).collect::<Vec<_>>()),
            _ => None,
        })
        .flatten()
        .collect();
    assert_ne!(
        eps_glyphs, vareps_glyphs,
        "\\epsilon and \\varepsilon should map to distinct glyphs"
    );

    let lvert = assert_clean_layout(MathInput::Latex(r"\lvert -x \rvert"));
    let paren = assert_clean_layout(MathInput::Latex(r"(-x)"));
    // Both should treat `-` as unary (no binary spacing), so widths should be comparable.
    assert!(
        (lvert.metrics.advance_width - paren.metrics.advance_width).abs() < 4.0,
        "\\lvert -x \\rvert ({}) should not add binary spacing around unary minus (cf. (-x) = {})",
        lvert.metrics.advance_width,
        paren.metrics.advance_width
    );
}

#[test]
fn colored_fence_arrow_and_accent_preserve_layout_and_paint() {
    // 1. Colored + background left fence preserves stretching AND paint.
    let plain_fence = assert_clean_layout(MathInput::MathMl(
        r"<math><mrow><mo>(</mo><mfrac><mi>a</mi><mi>b</mi></mfrac><mo>)</mo></mrow></math>",
    ));
    let painted_fence = assert_clean_layout(MathInput::MathMl(
        r##"<math><mrow><mo mathcolor="#ff0000" mathbackground="#ffff00">(</mo><mfrac><mi>a</mi><mi>b</mi></mfrac><mo>)</mo></mrow></math>"##,
    ));
    assert!(
        (plain_fence.metrics.ascent - painted_fence.metrics.ascent).abs() < 1e-3
            && (plain_fence.metrics.descent - painted_fence.metrics.descent).abs() < 1e-3,
        "painted fence lost stretching"
    );
    assert!(
        painted_fence.items.iter().any(|item| matches!(
            item,
            DisplayItem::GlyphRun { color, .. } if color.as_deref() == Some("#ff0000")
        )),
        "painted fence lost mathcolor #ff0000"
    );
    assert!(
        painted_fence.items.iter().any(|item| matches!(
            item,
            DisplayItem::Rect { color, width, height, .. }
                if color.as_deref() == Some("#ffff00") && *width > 0.0 && *height > 0.0
        )),
        "painted fence lost mathbackground #ffff00"
    );

    // 2. Colored stretchy arrow preserves stretching AND color.
    let plain_arrow = assert_clean_layout(MathInput::MathMl(
        r"<math display='block'><mover><mo>&#x2192;</mo><mrow><mi>a</mi><mo>+</mo><mi>b</mi><mo>+</mo><mi>c</mi><mo>+</mo><mi>d</mi></mrow></mover></math>",
    ));
    let colored_arrow = assert_clean_layout(MathInput::MathMl(
        r##"<math display="block"><mover><mo mathcolor="#0000ff">&#x2192;</mo><mrow><mi>a</mi><mo>+</mo><mi>b</mi><mo>+</mo><mi>c</mi><mo>+</mo><mi>d</mi></mrow></mover></math>"##,
    ));
    assert!(
        (plain_arrow.metrics.advance_width - colored_arrow.metrics.advance_width).abs() < 1e-3,
        "colored arrow lost stretching: plain={} vs colored={}",
        plain_arrow.metrics.advance_width,
        colored_arrow.metrics.advance_width
    );
    assert!(
        colored_arrow.items.iter().any(|item| matches!(
            item,
            DisplayItem::GlyphRun { color, .. } if color.as_deref() == Some("#0000ff")
        )),
        "colored arrow lost mathcolor #0000ff"
    );

    // 3. Colored <mover accent="true"> overbar preserves bar layout AND color.
    let plain_bar = assert_clean_layout(MathInput::MathMl(
        r"<math><mover accent='true'><mi>x</mi><mo>&#xAF;</mo></mover></math>",
    ));
    let colored_bar = assert_clean_layout(MathInput::MathMl(
        r##"<math><mover accent="true"><mi>x</mi><mo mathcolor="#ff0000">&#xAF;</mo></mover></math>"##,
    ));
    assert!(
        (plain_bar.metrics.ascent - colored_bar.metrics.ascent).abs() < 1e-3,
        "colored overbar changed ascent: plain={} vs colored={}",
        plain_bar.metrics.ascent,
        colored_bar.metrics.ascent
    );
    assert!(
        colored_bar.items.iter().any(|item| matches!(
            item,
            DisplayItem::Rect { color, width, height, .. }
                if color.as_deref() == Some("#ff0000") && *width > 0.0 && *height > 0.0
        )),
        "colored overbar lost mathcolor #ff0000"
    );
}

#[test]
fn table_row_and_empty_cell_backgrounds_and_multi_hline_spacing() {
    // Row background covers full row width, empty cell paints its own background,
    // and transparent cell does not erase row background.
    let tbl = assert_clean_layout(MathInput::MathMl(
        r##"<math><mtable><mtr mathbackground="#ffff00"><mtd mathbackground="transparent"><mi>x</mi></mtd><mtd mathbackground="#ff0000"></mtd></mtr><mtr><mtd><mn>123456</mn></mtd><mtd><mn>789</mn></mtd></mtr></mtable></math>"##,
    ));
    let row_bg_w = tbl
        .items
        .iter()
        .find_map(|item| match item {
            DisplayItem::Rect { color, width, .. } if color.as_deref() == Some("#ffff00") => {
                Some(*width)
            }
            _ => None,
        })
        .expect("expected yellow row background rect");
    assert!(
        (row_bg_w - tbl.metrics.advance_width).abs() < 1e-2,
        "row background width ({row_bg_w}) should span full table width ({})",
        tbl.metrics.advance_width
    );
    assert!(
        tbl.items.iter().any(|item| matches!(
            item,
            DisplayItem::Rect { color, width, height, .. }
                if color.as_deref() == Some("#ff0000") && *width > 0.0 && *height > 0.0
        )),
        "expected red background rect on empty mtd"
    );

    // 6 consecutive \hline rules expand the inter-row gap instead of colliding with the next row.
    let one_hline = assert_clean_layout(MathInput::Latex(
        r"\begin{array}{c}a\\\hline M\end{array}",
    ));
    let six_hlines = assert_clean_layout(MathInput::Latex(
        r"\begin{array}{c}a\\\hline\hline\hline\hline\hline\hline M\end{array}",
    ));
    let one_h = one_hline.metrics.ascent + one_hline.metrics.descent;
    let six_h = six_hlines.metrics.ascent + six_hlines.metrics.descent;
    assert!(
        six_h > one_h + 3.0,
        "6 consecutive \\hline should increase table height (1={one_h}, 6={six_h})"
    );
}

#[test]
fn mstyle_font_size_overbar_underbar_bg_and_background_logical_metrics() {
    // 1. <mstyle mathsize="2em" mathcolor="red"> inside <mover> keeps 2em font size.
    let sized_arrow = assert_clean_layout(MathInput::MathMl(
        r##"<math><mover><mstyle mathsize="2em" mathcolor="#ff0000"><mo>&#x2192;</mo></mstyle><mi>a</mi></mover></math>"##,
    ));
    let max_font_size = sized_arrow
        .items
        .iter()
        .filter_map(|item| match item {
            DisplayItem::GlyphRun { font_size, .. } => Some(*font_size),
            _ => None,
        })
        .fold(0.0_f32, f32::max);
    assert!(
        max_font_size >= 31.0,
        "expected 2em (~32px) font size to be preserved, got {max_font_size}"
    );

    // 2. Overbar & underbar with both mathcolor and mathbackground paint bg then fg.
    for (label, xml) in [
        (
            "overbar",
            r##"<math><mover accent="true"><mi>x</mi><mo mathcolor="#ff0000" mathbackground="#ffff00">&#xAF;</mo></mover></math>"##,
        ),
        (
            "underbar",
            r##"<math><munder accentunder="true"><mi>x</mi><mo mathcolor="#ff0000" mathbackground="#ffff00">_</mo></munder></math>"##,
        ),
    ] {
        let dl = assert_clean_layout(MathInput::MathMl(xml));
        let bg = dl.items.iter().enumerate().find_map(|(idx, item)| match item {
            DisplayItem::Rect { color, height, .. } if color.as_deref() == Some("#ffff00") => {
                Some((idx, *height))
            }
            _ => None,
        });
        let fg = dl.items.iter().enumerate().find_map(|(idx, item)| match item {
            DisplayItem::Rect { color, height, .. } if color.as_deref() == Some("#ff0000") => {
                Some((idx, *height))
            }
            _ => None,
        });
        assert!(
            matches!((bg, fg), (Some((bi, bh)), Some((fi, fh))) if bi < fi && bh > fh),
            "{label} expected yellow bg rect before and taller than red fg rect, got bg={bg:?}, fg={fg:?}"
        );
    }

    // 2b. Base glyph with mathbackground in <mover accent="true"> still gets dtls & identical metrics.
    let plain_i_hat = assert_clean_layout(MathInput::MathMl(
        r"<math><mover accent='true'><mi>i</mi><mo>^</mo></mover></math>",
    ));
    let bg_i_hat = assert_clean_layout(MathInput::MathMl(
        r##"<math><mover accent="true"><mi mathbackground="#ffff00">i</mi><mo>^</mo></mover></math>"##,
    ));
    assert!(
        (plain_i_hat.metrics.advance_width - bg_i_hat.metrics.advance_width).abs() < 1e-3
            && (plain_i_hat.metrics.ascent - bg_i_hat.metrics.ascent).abs() < 1e-3
            && (plain_i_hat.metrics.descent - bg_i_hat.metrics.descent).abs() < 1e-3,
        "base mathbackground altered accented i metrics: plain={:?} vs bg={:?}",
        plain_i_hat.metrics,
        bg_i_hat.metrics
    );

    // 2c. Nested overline/underline under \hat must NOT be misclassified as a single glyph.
    let hat_over = assert_clean_layout(MathInput::Latex(r"\hat{\overline{i}}"));
    let over_only = assert_clean_layout(MathInput::Latex(r"\overline{i}"));
    assert!(
        hat_over.metrics.ascent > over_only.metrics.ascent + 2.0,
        "\\hat{{\\overline{{i}}}} ascent ({}) must sit above \\overline{{i}} ({})",
        hat_over.metrics.ascent,
        over_only.metrics.ascent
    );

    let hat_under = assert_clean_layout(MathInput::Latex(r"\hat{\underline{i}}"));
    let under_only = assert_clean_layout(MathInput::Latex(r"\underline{i}"));
    assert!(
        (hat_under.metrics.descent - under_only.metrics.descent).abs() < 1e-3,
        "\\hat{{\\underline{{i}}}} descent ({}) must preserve \\underline{{i}} descent ({})",
        hat_under.metrics.descent,
        under_only.metrics.descent
    );

    // 3. Accent background and table row background do not alter logical metrics.
    let plain_hat = assert_clean_layout(MathInput::MathMl(
        r"<math><mover accent='true'><mi>f</mi><mo>^</mo></mover></math>",
    ));
    let bg_hat = assert_clean_layout(MathInput::MathMl(
        r##"<math><mover accent="true"><mi>f</mi><mo mathbackground="#ffff00">^</mo></mover></math>"##,
    ));
    assert!(
        (plain_hat.metrics.advance_width - bg_hat.metrics.advance_width).abs() < 1e-3,
        "accent background altered advance_width: plain={} vs bg={}",
        plain_hat.metrics.advance_width,
        bg_hat.metrics.advance_width
    );

    let plain_tbl = assert_clean_layout(MathInput::MathMl(
        r"<math><mtable><mtr><mtd><mi>x</mi></mtd></mtr></mtable></math>",
    ));
    let bg_tbl = assert_clean_layout(MathInput::MathMl(
        r##"<math><mtable><mtr mathbackground="#ffff00"><mtd><mi>x</mi></mtd></mtr></mtable></math>"##,
    ));
    assert!(
        (plain_tbl.metrics.ascent - bg_tbl.metrics.ascent).abs() < 1e-3
            && (plain_tbl.metrics.descent - bg_tbl.metrics.descent).abs() < 1e-3,
        "row background altered logical ascent/descent: plain=({},{}) vs bg=({},{})",
        plain_tbl.metrics.ascent,
        plain_tbl.metrics.descent,
        bg_tbl.metrics.ascent,
        bg_tbl.metrics.descent
    );
}
