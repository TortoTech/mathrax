use mathrax::{
    render, DisplayItem, DisplayList, FontFace, MathInput, PositionedGlyph, RenderOptions,
};

fn fonts() -> [FontFace<'static>; 2] {
    [
        FontFace::default_math().unwrap(),
        FontFace::from_slice(include_bytes!("fixtures/fonts/STIXTwoMath.otf"), 0).unwrap(),
    ]
}

fn draw(font: &FontFace<'_>, body: &str) -> DisplayList {
    let xml = format!("<math>{body}</math>");
    let result = render(MathInput::MathMl(&xml), font, &RenderOptions::default()).unwrap();
    assert!(
        result.diagnostics.is_empty(),
        "{xml} {:?}",
        result.diagnostics
    );
    result
}

fn run<'a>(result: &'a DisplayList, color: &str) -> (f32, &'a [PositionedGlyph]) {
    result
        .items
        .iter()
        .find_map(|item| match item {
            DisplayItem::GlyphRun {
                color: Some(c),
                font_size,
                glyphs,
                ..
            } if c == color => Some((*font_size, glyphs.as_slice())),
            _ => None,
        })
        .expect("colored glyph run")
}

#[test]
fn arrow_dictionary_defaults_and_overrides_are_independent_of_accents() {
    let size = RenderOptions::default().font_size;
    for font in fonts() {
        for symbol in ['←', '→', '↔'] {
            let gid = font.glyph_index(symbol).unwrap();
            let recipe = font.horizontal_assembly(gid).unwrap();
            for (tag, attr) in [("mover", "accent"), ("munder", "accentunder")] {
                let stack = |accent: &str, stretchy: &str| {
                    draw(
                        &font,
                        &format!(
                            "<{tag} {accent}><mrow><mi>A</mi><mi>B</mi><mi>C</mi><mi>D</mi></mrow>\
                         <mo mathcolor='red' {stretchy}>{symbol}</mo></{tag}>"
                        ),
                    )
                };
                let default = stack("", "");
                let explicit = stack(&format!("{attr}='false'"), "stretchy='true'");
                assert_eq!(default.items, explicit.items);
                let full = stack(&format!("{attr}='TRUE'"), "");
                for (result, expected_size) in [
                    (&default, size * font.constants().script_scale_down),
                    (&full, size),
                ] {
                    let (actual_size, parts) = run(result, "red");
                    assert!((actual_size - expected_size).abs() < 0.01);
                    assert!(parts.len() > 1, "{tag} {symbol}");
                    assert_eq!(parts[0].glyph_id, recipe.parts.first().unwrap().glyph.0);
                    assert_eq!(
                        parts.last().unwrap().glyph_id,
                        recipe.parts.last().unwrap().glyph.0
                    );
                    assert!(parts.iter().all(|g| if tag == "mover" {
                        g.y < 0.0
                    } else {
                        g.y > 0.0
                    }));
                }
                for accent in ["", &format!("{attr}='true'")] {
                    let fixed = stack(accent, "stretchy='false'");
                    let (_, glyphs) = run(&fixed, "red");
                    assert_eq!(glyphs.len(), 1);
                    assert_eq!(glyphs[0].glyph_id, gid.0);
                }
            }
        }
    }
}

#[test]
fn munderover_uses_one_target_and_independent_script_sizes() {
    let size = RenderOptions::default().font_size;
    for font in fonts() {
        let result = draw(
            &font,
            "<munderover accentunder='true'>
            <mspace width='32em'/>
            <mo mathcolor='blue'>←</mo>
            <mstyle mathcolor='green' mathbackground='yellow'><mo>↔</mo></mstyle>
        </munderover>",
        );
        let (under_size, under) = run(&result, "blue");
        let (over_size, over) = run(&result, "green");
        assert_eq!(under_size, size);
        assert!((over_size - size * font.constants().script_scale_down).abs() < 0.01);
        assert!(under[0].y > 0.0 && over[0].y < 0.0);
        for parts in [over, under] {
            assert!(parts[0].x.abs() < 0.1);
            assert!(parts.last().unwrap().x > 30.0 * size);
        }
        assert!(result.items.iter().any(|item| matches!(item,
            DisplayItem::Rect { width, color: Some(bg), .. } if bg == "yellow" && *width > 31.9 * size
        )));
    }
}

#[test]
fn widest_nonstretching_sibling_can_be_a_script() {
    for font in fonts() {
        let result = draw(
            &font,
            "<munderover>
            <mi>x</mi>
            <mspace width='220px'/>
            <mo mathcolor='red'>→</mo>
        </munderover>",
        );
        let (_, arrow) = run(&result, "red");
        assert!(arrow.first().unwrap().x.abs() < 0.1);
        assert!(arrow.last().unwrap().x > 200.0);
        assert!((result.metrics.advance_width - 220.0).abs() < 0.1);
    }
}

#[test]
fn all_stretchy_children_use_the_widest_initial_arrow() {
    for font in fonts() {
        let result = draw(
            &font,
            "<munderover>
            <mo mathcolor='black'>→</mo>
            <mstyle mathsize='5em'><mo mathcolor='blue'>←</mo></mstyle>
            <mo mathcolor='red'>↔</mo>
        </munderover>",
        );
        let (_, base) = run(&result, "black");
        let (_, over) = run(&result, "red");
        let (_, under) = run(&result, "blue");
        assert_eq!(under.len(), 1);
        assert!(base.len() > 1 && over.len() > 1);
        assert!(base[0].x.abs() < 0.1 && over[0].x.abs() < 0.1);
    }
}
