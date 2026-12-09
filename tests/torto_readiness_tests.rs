use mathrax::{
    render, render_with_fallbacks, to_svg_fragment, to_svg_fragment_with_fonts, to_svg_with_fonts,
    DisplayItem, DisplayStyle, FontFace, MathInput, RenderOptions,
};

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

#[test]
fn svg_fragment_has_no_svg_wrapper_and_escapes_color() {
    let opts = RenderOptions {
        font_size: 18.0,
        display_style: DisplayStyle::Inline,
        color: Some("#262624".to_string()),
    };
    for (name, font) in both_fonts() {
        let dl = render(MathInput::Latex(r"\frac{a}{b}"), &font, &opts).unwrap();
        let frag = to_svg_fragment(&dl, &font);
        assert!(!frag.contains("<svg"), "{name}: fragment must not contain <svg>");
        assert!(!frag.contains("</svg>"), "{name}: fragment must not contain </svg>");
        assert!(frag.contains("<path "), "{name}: fragment must contain glyph paths");
        assert!(frag.contains("<rect "), "{name}: fragment must contain fraction bar");
        assert!(frag.contains(r##"fill="#262624""##), "{name}: fragment must apply color");
    }
}

#[test]
fn fallback_text_font_loads_without_math_table_and_renders_svg() {
    let primary = FontFace::default_math().expect("bundled NewCMMath");
    // Load STIXTwoMath via from_text_slice (does not require MATH table) as a fallback font.
    let fallback = FontFace::from_text_slice(STIX_FONT, 0).expect("load fallback font");
    assert_ne!(primary.id(), fallback.id());

    let opts = RenderOptions {
        font_size: 18.0,
        display_style: DisplayStyle::Inline,
        color: None,
    };
    let dl = render_with_fallbacks(
        MathInput::MathMl("<math><mi>x</mi><mo>+</mo><mtext>abc</mtext></math>"),
        &primary,
        &[&fallback],
        &opts,
    )
    .unwrap();
    assert!(dl.diagnostics.is_empty());
    let svg = to_svg_with_fonts(&dl, &[&primary, &fallback]);
    let frag = to_svg_fragment_with_fonts(&dl, &[&primary, &fallback]);
    assert!(svg.contains("<svg "));
    assert!(!frag.contains("<svg "));
    assert!(frag.contains("<path "));
}

#[test]
fn cancel_diagonal_strike_extends_beyond_base_glyph() {
    let opts = RenderOptions {
        font_size: 20.0,
        display_style: DisplayStyle::Display,
        color: None,
    };
    for (name, font) in both_fonts() {
        let bare = render(MathInput::Latex("x"), &font, &opts).unwrap();
        let cancelled = render(MathInput::Latex(r"\cancel{x}"), &font, &opts).unwrap();
        assert!(
            cancelled.metrics.advance_width > bare.metrics.advance_width + 4.0,
            "{name}: \\cancel{{x}} should add horizontal padding around x"
        );
        assert!(
            cancelled.metrics.ascent > bare.metrics.ascent + 2.0,
            "{name}: \\cancel{{x}} should extend above x"
        );
        assert!(
            cancelled.metrics.descent > bare.metrics.descent + 2.0,
            "{name}: \\cancel{{x}} should extend below x"
        );
        assert!(
            cancelled
                .items
                .iter()
                .any(|it| matches!(it, DisplayItem::Path { .. })),
            "{name}: \\cancel{{x}} should emit diagonal path"
        );
    }
}

#[test]
fn latex_extended_commands_symbols_and_environments() {
    let opts = RenderOptions {
        font_size: 18.0,
        display_style: DisplayStyle::Display,
        color: None,
    };
    let cases = [
        r"\mathcal{F} + \mathfrak{g} + \mathsf{S} + \mathtt{T} + \boldsymbol{v}",
        r"\operatorname{arg\,max}_{x \in \mathbb{R}} f(x)",
        r"\textcolor{#e11d48}{x} + {\color{#2563eb} y}",
        r"\overset{*}{=} \quad \underset{n \to \infty}{\lim} \quad \stackrel{def}{=}",
        r"\left. \frac{df}{dx} \right|_{x=0}",
        r"\Big( \frac{a}{b} \Big] + \bigg\{ c \bigg\}",
        r"\forall x \in A \subseteq B \implies \exists y \notin \emptyset : x \neq y",
        r"\sin^2 \theta + \cos^2 \theta = 1 \iff \partial_x f \cdot \nabla g",
        r"a \phantom{+} b \hphantom{+} c \vphantom{\frac{1}{2}} d \hspace{1em} e \qquad f",
        r"\begin{gather} a + b = c \\ d = e \end{gather}",
        r"\begin{split} a &= b + c \\ &= d \end{split}",
        r"\begin{smallmatrix} 1 & 2 \\ 3 & 4 \end{smallmatrix}",
    ];
    for (name, font) in both_fonts() {
        for tex in cases {
            let dl = render(MathInput::Latex(tex), &font, &opts)
                .unwrap_or_else(|e| panic!("{name}: failed on `{tex}`: {e}"));
            assert!(
                dl.diagnostics.is_empty(),
                "{name}: unexpected diagnostics on `{tex}`: {:?}",
                dl.diagnostics
            );
            assert!(
                dl.metrics.advance_width > 0.0,
                "{name}: zero advance width on `{tex}`"
            );
        }
    }
}

#[test]
fn svg_escapes_special_chars_and_strips_xml10_control_chars() {
    let font = FontFace::default_math().expect("bundled NewCMMath");
    let opts = RenderOptions {
        font_size: 18.0,
        display_style: DisplayStyle::Inline,
        color: Some("red\"&<>\u{0007}\u{FFFE}\u{FFFF}".to_string()),
    };
    let mut dl = render(MathInput::Latex("x"), &font, &opts).unwrap();
    dl.items.push(DisplayItem::Path {
        d: "M 0 0 \"<&>\u{000B}\u{FFFE} L 1 1".to_string(),
        color: Some("blue\"<>&\u{0008}".to_string()),
    });
    let frag = to_svg_fragment(&dl, &font);
    assert!(frag.contains(r#"fill="red&quot;&amp;&lt;&gt;""#));
    assert!(frag.contains(r#"d="M 0 0 &quot;&lt;&amp;&gt; L 1 1""#));
    assert!(!frag.contains('\u{0007}'));
    assert!(!frag.contains('\u{0008}'));
    assert!(!frag.contains('\u{000B}'));
    assert!(!frag.contains('\u{FFFE}'));
    assert!(!frag.contains('\u{FFFF}'));
}

#[test]
fn color_operator_class_delimiters_and_gather_display_style() {
    let opts = RenderOptions {
        font_size: 18.0,
        display_style: DisplayStyle::Display,
        color: None,
    };
    for (name, font) in both_fonts() {
        // 1. \color respects enclosing aligned / \left...\right boundaries.
        let aligned_color = render(
            MathInput::Latex(r"\begin{aligned}\color{red}x &= y \\ a &= b\end{aligned}"),
            &font,
            &opts,
        )
        .unwrap();
        assert!(aligned_color.diagnostics.is_empty(), "{name}");
        let fenced_color =
            render(MathInput::Latex(r"\left(\color{red}x\right)"), &font, &opts).unwrap();
        assert!(fenced_color.diagnostics.is_empty(), "{name}");

        // 2. \textcolor and \color preserve TeX atom classes; \operatorname gets Op spacing.
        let ref_eq = render(MathInput::Latex("a = b"), &font, &opts).unwrap();
        let tc_eq = render(MathInput::Latex(r"a\textcolor{red}{=}b"), &font, &opts).unwrap();
        let c_eq = render(MathInput::Latex(r"a\color{red}=b"), &font, &opts).unwrap();
        assert!(
            (tc_eq.metrics.advance_width - ref_eq.metrics.advance_width).abs() < 0.2,
            "{name}: \\textcolor{{red}}{{=}} width mismatch"
        );
        assert!(
            (c_eq.metrics.advance_width - ref_eq.metrics.advance_width).abs() < 0.2,
            "{name}: \\color{{red}}= width mismatch"
        );
        // Multi-atom color spans preserve outer TeX spacing; ordinary brace groups {=} stay Ord.
        let ref_plus = render(MathInput::Latex("a+b"), &font, &opts).unwrap();
        let c_plus = render(MathInput::Latex(r"a\color{red}+b"), &font, &opts).unwrap();
        assert!(
            (c_plus.metrics.advance_width - ref_plus.metrics.advance_width).abs() < 0.2,
            "{name}: a\\color{{red}}+b width mismatch"
        );
        let ref_eqbc = render(MathInput::Latex("a=bc"), &font, &opts).unwrap();
        let tc_eqbc = render(MathInput::Latex(r"a\textcolor{red}{=b}c"), &font, &opts).unwrap();
        assert!(
            (tc_eqbc.metrics.advance_width - ref_eqbc.metrics.advance_width).abs() < 0.2,
            "{name}: a\\textcolor{{red}}{{=b}}c width mismatch"
        );
        let ref_ab_eq_c = render(MathInput::Latex("ab=c"), &font, &opts).unwrap();
        let tc_ab_eq_c = render(MathInput::Latex(r"a\textcolor{red}{b=}c"), &font, &opts).unwrap();
        assert!(
            (tc_ab_eq_c.metrics.advance_width - ref_ab_eq_c.metrics.advance_width).abs() < 0.2,
            "{name}: a\\textcolor{{red}}{{b=}}c width mismatch"
        );
        let braced_eq = render(MathInput::Latex("a{=}b"), &font, &opts).unwrap();
        assert!(
            braced_eq.metrics.advance_width < ref_eq.metrics.advance_width - 5.0,
            "{name}: ordinary brace group a{{=}}b should stay Ord"
        );
        let tc_braced_eq = render(MathInput::Latex(r"a\textcolor{red}{{=}}b"), &font, &opts).unwrap();
        assert!(
            (tc_braced_eq.metrics.advance_width - braced_eq.metrics.advance_width).abs() < 0.2,
            "{name}: a\\textcolor{{red}}{{{{=}}}}b should match a{{=}}b"
        );
        let ref_a_braced_eq = render(MathInput::Latex("a{=}"), &font, &opts).unwrap();
        let c_braced_eq = render(MathInput::Latex(r"a\color{red}{=}"), &font, &opts).unwrap();
        assert!(
            (c_braced_eq.metrics.advance_width - ref_a_braced_eq.metrics.advance_width).abs() < 0.2,
            "{name}: a\\color{{red}}{{=}} should match a{{=}}"
        );

        // Unicode literal delimiters work in \left/\right and \Big.
        assert!(render(MathInput::Latex(r"\left⟨x\right⟩"), &font, &opts).is_ok());
        assert!(render(MathInput::Latex(r"\Big⌊x\Big⌋"), &font, &opts).is_ok());

        let ref_sin = render(MathInput::Latex(r"\sin x"), &font, &opts).unwrap();
        let op_sin = render(MathInput::Latex(r"\operatorname{sin}x"), &font, &opts).unwrap();
        assert!(
            (op_sin.metrics.advance_width - ref_sin.metrics.advance_width).abs() < 0.5,
            "{name}: \\operatorname{{sin}}x should match \\sin x spacing"
        );

        // 3. \Big\lceil ... \Big\rceil renders delimiters; \bigm| adds Rel spacing; bare \Big errors.
        let ceil = render(MathInput::Latex(r"\Big\lceil x \Big\rceil"), &font, &opts).unwrap();
        let bare_x = render(MathInput::Latex("x"), &font, &opts).unwrap();
        assert!(
            ceil.metrics.advance_width > bare_x.metrics.advance_width + 5.0,
            "{name}: \\Big\\lceil x \\Big\\rceil must render delimiters"
        );
        let big_ord = render(MathInput::Latex(r"a\big|b"), &font, &opts).unwrap();
        let big_rel = render(MathInput::Latex(r"a\bigm|b"), &font, &opts).unwrap();
        assert!(
            big_rel.metrics.advance_width > big_ord.metrics.advance_width + 5.0,
            "{name}: \\bigm| should add Rel spacing"
        );
        assert!(render(MathInput::Latex(r"\Big"), &font, &opts).is_err());
        assert!(render(MathInput::Latex(r"\Big x"), &font, &opts).is_err());

        // 4. gather uses DisplayStyle (fraction is taller than inline fraction).
        let gather = render(
            MathInput::Latex(r"\begin{gather}\frac{1}{2}\end{gather}"),
            &font,
            &opts,
        )
        .unwrap();
        let inline_frac = render(
            MathInput::Latex(r"\frac{1}{2}"),
            &font,
            &RenderOptions {
                font_size: 18.0,
                display_style: DisplayStyle::Inline,
                color: None,
            },
        )
        .unwrap();
        let gather_h = gather.metrics.ascent + gather.metrics.descent;
        let inline_h = inline_frac.metrics.ascent + inline_frac.metrics.descent;
        assert!(
            gather_h > inline_h + 3.0,
            "{name}: gather should lay out cells in DisplayStyle: gather={gather_h}, inline={inline_h}"
        );
    }
}
