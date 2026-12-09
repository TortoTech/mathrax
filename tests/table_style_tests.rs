use mathrax::{render, DisplayItem, DisplayStyle, FontFace, MathInput, RenderOptions};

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

fn glyph_positions(dl: &mathrax::DisplayList) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    for it in &dl.items {
        if let DisplayItem::GlyphRun { glyphs, .. } = it {
            for g in glyphs {
                out.push((g.x, g.y));
            }
        }
    }
    out
}

#[test]
fn mtable_per_cell_columnalign_and_rowalign() {
    let opts = RenderOptions {
        font_size: 20.0,
        display_style: DisplayStyle::Display,
        color: None,
    };

    let left_mml = r#"<math>
      <mtable columnalign="left">
        <mtr><mtd><mn>12345</mn></mtd><mtd><mn>1</mn></mtd></mtr>
        <mtr><mtd columnalign="left"><mi>x</mi></mtd><mtd><mn>2</mn></mtd></mtr>
      </mtable>
    </math>"#;
    let right_mml = r#"<math>
      <mtable columnalign="left">
        <mtr><mtd><mn>12345</mn></mtd><mtd><mn>1</mn></mtd></mtr>
        <mtr><mtd columnalign="right"><mi>x</mi></mtd><mtd><mn>2</mn></mtd></mtr>
      </mtable>
    </math>"#;

    let top_mml = r#"<math>
      <mtable>
        <mtr rowalign="top">
          <mtd><mfrac><mn>1</mn><mn>2</mn></mfrac></mtd>
          <mtd><mi>x</mi></mtd>
        </mtr>
      </mtable>
    </math>"#;
    let bottom_mml = r#"<math>
      <mtable>
        <mtr rowalign="bottom">
          <mtd><mfrac><mn>1</mn><mn>2</mn></mfrac></mtd>
          <mtd><mi>x</mi></mtd>
        </mtr>
      </mtable>
    </math>"#;

    for (name, font) in both_fonts() {
        let dl_left = render(MathInput::MathMl(left_mml), &font, &opts).unwrap();
        let dl_right = render(MathInput::MathMl(right_mml), &font, &opts).unwrap();
        let pos_left = glyph_positions(&dl_left);
        let pos_right = glyph_positions(&dl_right);
        assert!(
            pos_right[6].0 > pos_left[6].0 + 10.0,
            "{name}: per-cell columnalign=right should shift x right: left={}, right={}",
            pos_left[6].0,
            pos_right[6].0
        );

        let dl_top = render(MathInput::MathMl(top_mml), &font, &opts).unwrap();
        let dl_bottom = render(MathInput::MathMl(bottom_mml), &font, &opts).unwrap();
        let y_top = glyph_positions(&dl_top).last().unwrap().1;
        let y_bottom = glyph_positions(&dl_bottom).last().unwrap().1;
        assert!(
            y_bottom > y_top + 5.0,
            "{name}: rowalign=bottom should place x lower than rowalign=top: top={y_top}, bottom={y_bottom}"
        );
    }
}

#[test]
fn mtable_columnspan_and_rowspan() {
    let opts = RenderOptions {
        font_size: 20.0,
        display_style: DisplayStyle::Display,
        color: None,
    };

    let mml = r#"<math>
      <mtable>
        <mtr>
          <mtd columnspan="2"><mi>a</mi><mo>+</mo><mi>b</mi><mo>+</mo><mi>c</mi></mtd>
        </mtr>
        <mtr>
          <mtd rowspan="2"><mn>1</mn></mtd>
          <mtd><mn>2</mn></mtd>
        </mtr>
        <mtr>
          <mtd><mn>3</mn></mtd>
        </mtr>
      </mtable>
    </math>"#;

    for (name, font) in both_fonts() {
        let dl = render(MathInput::MathMl(mml), &font, &opts).unwrap();
        assert!(dl.metrics.advance_width > 0.0);
        let pos = glyph_positions(&dl);
        // Glyphs: a, +, b, +, c (5), then 1 (index 5), 2 (index 6), 3 (index 7).
        assert_eq!(pos.len(), 8, "{name}: expected 8 glyphs");
        assert!(
            (pos[7].0 - pos[6].0).abs() < 1.0,
            "{name}: rowspan should shift next row's cell into col 1: x(2)={}, x(3)={}",
            pos[6].0,
            pos[7].0
        );
        assert!(
            pos[7].0 > pos[5].0 + 5.0,
            "{name}: col 1 cell should be right of rowspan col 0 cell: x(1)={}, x(3)={}",
            pos[5].0,
            pos[7].0
        );
    }
}

#[test]
fn mspace_3d_and_mstyle_fontsize_scriptlevel() {
    let opts = RenderOptions {
        font_size: 20.0,
        display_style: DisplayStyle::Inline,
        color: None,
    };

    for (name, font) in both_fonts() {
        let space_mml = r#"<math><mspace width="2em" height="1.5em" depth="0.5em"/></math>"#;
        let dl_space = render(MathInput::MathMl(space_mml), &font, &opts).unwrap();
        assert!((dl_space.metrics.advance_width - 40.0).abs() < 0.01, "{name}");
        assert!((dl_space.metrics.ascent - 30.0).abs() < 0.01, "{name}");
        assert!((dl_space.metrics.descent - 10.0).abs() < 0.01, "{name}");

        let normal_dl = render(MathInput::MathMl("<math><mi>x</mi></math>"), &font, &opts).unwrap();
        let big_dl = render(
            MathInput::MathMl(r#"<math><mstyle mathsize="200%"><mi>x</mi></mstyle></math>"#),
            &font,
            &opts,
        )
        .unwrap();
        assert!(
            (big_dl.metrics.advance_width / normal_dl.metrics.advance_width - 2.0).abs() < 0.05,
            "{name}: mathsize=200% should double advance width"
        );

        let script_dl = render(
            MathInput::MathMl(r#"<math><mstyle scriptlevel="+1"><mi>x</mi></mstyle></math>"#),
            &font,
            &opts,
        )
        .unwrap();
        assert!(
            script_dl.metrics.advance_width < normal_dl.metrics.advance_width * 0.85,
            "{name}: scriptlevel=+1 should scale down"
        );

        let restored_dl = render(
            MathInput::MathMl(
                r#"<math><mstyle scriptlevel="+1"><mstyle scriptlevel="-1"><mi>x</mi></mstyle></mstyle></math>"#,
            ),
            &font,
            &opts,
        )
        .unwrap();
        assert!(
            (restored_dl.metrics.advance_width - normal_dl.metrics.advance_width).abs() < 0.05,
            "{name}: scriptlevel=-1 inside +1 should restore normal size"
        );
    }
}

#[test]
fn mtable_colspan_does_not_overlap_rowspan_and_tall_rowspan_no_intrusion() {
    let opts = RenderOptions {
        font_size: 20.0,
        display_style: DisplayStyle::Display,
        color: None,
    };

    // Row 0 col 1 has rowspan=2; Row 1 first cell has colspan=2.
    // The colspan=2 cell must shift past col 1 so `7` and `8` do not overlap.
    let overlap_mml = r#"<math>
      <mtable>
        <mtr>
          <mtd><mn>1</mn></mtd>
          <mtd rowspan="2" rowalign="bottom" columnalign="right"><mn>7</mn></mtd>
        </mtr>
        <mtr>
          <mtd columnspan="2" rowalign="bottom" columnalign="right"><mn>8</mn></mtd>
        </mtr>
      </mtable>
    </math>"#;

    // Row 1 has a tall rowspan=2 baseline-aligned cell (`height="45px"`); it must not intrude into Row 0.
    let tall_rowspan_mml = r#"<math>
      <mtable>
        <mtr><mtd><mn>1</mn></mtd></mtr>
        <mtr><mtd rowspan="2"><mspace width="10px" height="45px" depth="0px"/><mn>2</mn></mtd></mtr>
        <mtr><mtd><mn>3</mn></mtd></mtr>
      </mtable>
    </math>"#;

    for (name, font) in both_fonts() {
        let dl = render(MathInput::MathMl(overlap_mml), &font, &opts).unwrap();
        let pos = glyph_positions(&dl);
        assert_eq!(pos.len(), 3, "{name}");
        assert!(
            (pos[2].0 - pos[1].0).abs() > 5.0,
            "{name}: colspan cell must not overlap rowspan cell: x(7)={}, x(8)={}",
            pos[1].0,
            pos[2].0
        );

        let dl_tall = render(MathInput::MathMl(tall_rowspan_mml), &font, &opts).unwrap();
        let pos_tall = glyph_positions(&dl_tall);
        // Baseline of `2` must be at least 45px below the bottom of row 0 (`1`).
        assert!(
            pos_tall[1].1 - pos_tall[0].1 >= 45.0,
            "{name}: tall rowspan cell must not intrude into previous row: y(1)={}, y(2)={}",
            pos_tall[0].1,
            pos_tall[1].1
        );
    }
}

#[test]
fn mtable_mtr_columnalign_with_rowspan_and_axis_alignment() {
    let opts = RenderOptions {
        font_size: 20.0,
        display_style: DisplayStyle::Display,
        color: None,
    };

    // Row 0 col 0 has rowspan=2; Row 1 has columnalign="left right center" with 2 cells landing in cols 1 and 2.
    // Col 1 should be right-aligned (not left-aligned).
    let mml = r#"<math>
      <mtable>
        <mtr>
          <mtd rowspan="2"><mn>0</mn></mtd>
          <mtd><mn>12345</mn></mtd>
          <mtd><mn>9</mn></mtd>
        </mtr>
        <mtr columnalign="left right center">
          <mtd><mi>x</mi></mtd>
          <mtd><mi>y</mi></mtd>
        </mtr>
      </mtable>
    </math>"#;

    // Rowalign="axis" with 20px and 40px fractions should place both fraction bars at the same y.
    let axis_mml = r#"<math>
      <mtable rowalign="axis">
        <mtr>
          <mtd><mstyle mathsize="20px"><mfrac><mn>1</mn><mn>2</mn></mfrac></mstyle></mtd>
          <mtd><mstyle mathsize="40px"><mfrac><mn>3</mn><mn>4</mn></mfrac></mstyle></mtd>
        </mtr>
      </mtable>
    </math>"#;

    for (name, font) in both_fonts() {
        let dl = render(MathInput::MathMl(mml), &font, &opts).unwrap();
        let pos = glyph_positions(&dl);
        // Glyphs: 0 (idx 0), 1,2,3,4,5 (idx 1..=5), 9 (idx 6), x (idx 7), y (idx 8).
        assert!(
            pos[7].0 > pos[1].0 + 10.0,
            "{name}: col 1 cell x should be right-aligned under 12345: x(1)={}, x(x)={}",
            pos[1].0,
            pos[7].0
        );

        let dl_axis = render(MathInput::MathMl(axis_mml), &font, &opts).unwrap();
        let rule_centers: Vec<f32> = dl_axis
            .items
            .iter()
            .filter_map(|it| match it {
                DisplayItem::Rect { y, height, .. } => Some(y + height * 0.5),
                _ => None,
            })
            .collect();
        assert_eq!(rule_centers.len(), 2, "{name}: expected 2 fraction bars");
        assert!(
            (rule_centers[0] - rule_centers[1]).abs() < 0.5,
            "{name}: rowalign=axis should align fraction bars: y0={}, y1={}",
            rule_centers[0],
            rule_centers[1]
        );

        // Transparent wrappers (<mpadded> and leading zero-width <mspace>) must preserve axis alignment.
        for wrapped_mml in [
            r#"<math><mtable rowalign="axis"><mtr>
                <mtd><mstyle mathsize="20px"><mfrac><mn>1</mn><mn>2</mn></mfrac></mstyle></mtd>
                <mtd><mpadded><mstyle mathsize="40px"><mfrac><mn>3</mn><mn>4</mn></mfrac></mstyle></mpadded></mtd>
            </mtr></mtable></math>"#,
            r#"<math><mtable rowalign="axis"><mtr>
                <mtd><mstyle mathsize="20px"><mfrac><mn>1</mn><mn>2</mn></mfrac></mstyle></mtd>
                <mtd><mspace width="0px"/><mstyle mathsize="40px"><mfrac><mn>3</mn><mn>4</mn></mfrac></mstyle></mtd>
            </mtr></mtable></math>"#,
        ] {
            let dl_w = render(MathInput::MathMl(wrapped_mml), &font, &opts).unwrap();
            let centers: Vec<f32> = dl_w
                .items
                .iter()
                .filter_map(|it| match it {
                    DisplayItem::Rect { y, height, .. } => Some(y + height * 0.5),
                    _ => None,
                })
                .collect();
            assert_eq!(centers.len(), 2, "{name}: expected 2 fraction bars");
            assert!(
                (centers[0] - centers[1]).abs() < 0.5,
                "{name}: rowalign=axis through wrapper should align fraction bars: y0={}, y1={}",
                centers[0],
                centers[1]
            );
        }
    }
}

#[test]
fn mstyle_nested_mathsize_scriptlevel_and_operator_spacing() {
    let opts = RenderOptions {
        font_size: 20.0,
        display_style: DisplayStyle::Inline,
        color: None,
    };

    for (name, font) in both_fonts() {
        // 1. Explicit mathsize="30px" inside scriptlevel="+1", with nested scriptlevel="+0" must stay 30px.
        let ref_30 = render(
            MathInput::MathMl(r#"<math><mstyle mathsize="30px"><mi>x</mi></mstyle></math>"#),
            &font,
            &opts,
        )
        .unwrap();
        let nested = render(
            MathInput::MathMl(
                r#"<math><mstyle scriptlevel="+1"><mstyle mathsize="30px"><mstyle scriptlevel="+0"><mi>x</mi></mstyle></mstyle></mstyle></math>"#,
            ),
            &font,
            &opts,
        )
        .unwrap();
        assert!(
            (nested.metrics.advance_width - ref_30.metrics.advance_width).abs() < 0.05,
            "{name}: nested scriptlevel=+0 must not re-scale explicit mathsize=30px"
        );

        // 2. Same-node mathsize="30px" scriptlevel="+1" must yield 30px.
        let same_node = render(
            MathInput::MathMl(
                r#"<math><mstyle mathsize="30px" scriptlevel="+1"><mi>x</mi></mstyle></math>"#,
            ),
            &font,
            &opts,
        )
        .unwrap();
        assert!(
            (same_node.metrics.advance_width - ref_30.metrics.advance_width).abs() < 0.05,
            "{name}: same-node mathsize=30px scriptlevel=+1 must yield 30px"
        );

        // 3. Logical scriptlevel="3" then scriptlevel="-1" stays at level 2 (not level 1).
        let level2 = render(
            MathInput::MathMl(r#"<math><mstyle scriptlevel="2"><mi>x</mi></mstyle></math>"#),
            &font,
            &opts,
        )
        .unwrap();
        let level3_minus_1 = render(
            MathInput::MathMl(
                r#"<math><mstyle scriptlevel="3"><mstyle scriptlevel="-1"><mi>x</mi></mstyle></mstyle></math>"#,
            ),
            &font,
            &opts,
        )
        .unwrap();
        assert!(
            (level3_minus_1.metrics.advance_width - level2.metrics.advance_width).abs() < 0.05,
            "{name}: scriptlevel=3 then -1 must equal level 2"
        );

        // 4. Operator lspace inside <mstyle mathsize="200%"> scales with the 40px font size.
        let op_no_space = render(
            MathInput::MathMl(
                r#"<math><mi>a</mi><mstyle mathsize="200%"><mo lspace="0em" rspace="0em">=</mo></mstyle><mi>b</mi></math>"#,
            ),
            &font,
            &opts,
        )
        .unwrap();
        let op_with_space = render(
            MathInput::MathMl(
                r#"<math><mi>a</mi><mstyle mathsize="200%"><mo lspace="1em" rspace="0em">=</mo></mstyle><mi>b</mi></math>"#,
            ),
            &font,
            &opts,
        )
        .unwrap();
        let delta = op_with_space.metrics.advance_width - op_no_space.metrics.advance_width;
        assert!(
            (delta - 40.0).abs() < 0.5,
            "{name}: lspace=1em at mathsize=200% (40px) should add 40px, got {delta}"
        );

        // 5. Overflowing mathsize="2e38em" emits a diagnostic instead of silently ignoring.
        let overflow = render(
            MathInput::MathMl(r#"<math><mstyle mathsize="2e38em"><mi>x</mi></mstyle></math>"#),
            &font,
            &opts,
        )
        .unwrap();
        assert!(
            !overflow.diagnostics.is_empty(),
            "{name}: overflowing mathsize=2e38em should emit a diagnostic"
        );
    }
}
