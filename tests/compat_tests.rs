use std::collections::HashSet;
use std::fs;
use std::path::Path;

use mathrax::{render, to_svg, DisplayItem, DisplayStyle, FontFace, MathInput, RenderOptions};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Manifest {
    features: Vec<Feature>,
    cases: Vec<Case>,
}

#[derive(Debug, Deserialize)]
struct Feature {
    id: String,
    status: String,
}

#[derive(Debug, Deserialize)]
struct Case {
    id: String,
    format: String,
    display: String,
    input: String,
    features: Vec<String>,
    expect_rects: Option<usize>,
    expect_diagnostics: Option<usize>,
}

#[test]
fn compat_manifest_cases_and_coverage() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest_str =
        fs::read_to_string(root.join("tests/fixtures/compat.toml")).expect("read compat.toml");
    let manifest: Manifest = toml::from_str(&manifest_str).expect("parse compat.toml");

    let stix_bytes =
        fs::read(root.join("tests/fixtures/fonts/STIXTwoMath.otf")).expect("read STIXTwoMath.otf");
    let newcm_font = FontFace::default_math().expect("load bundled default math font");
    let stix_font = FontFace::from_slice(&stix_bytes, 0).expect("load STIXTwoMath.otf");
    let loaded_fonts: [(&str, &FontFace<'_>); 2] = [("newcm", &newcm_font), ("stix2", &stix_font)];

    let mut covered: HashSet<String> = HashSet::new();

    for (font_name, font) in loaded_fonts {

        for c in &manifest.cases {
            for fid in &c.features {
                covered.insert(fid.clone());
            }
            let display_style = if c.display == "display" {
                DisplayStyle::Display
            } else {
                DisplayStyle::Inline
            };
            let input = match c.format.as_str() {
                "mathml" => MathInput::MathMl(&c.input),
                "latex" => MathInput::Latex(&c.input),
                other => panic!("unknown format '{other}' in case '{}'", c.id),
            };
            let dl = render(
                input,
                font,
                &RenderOptions {
                    font_size: 20.0,
                    display_style,
                    ..Default::default()
                },
            )
            .unwrap_or_else(|e| panic!("case '{}' ({font_name}) failed: {e}", c.id));

            assert!(
                dl.metrics.advance_width > 0.0 && dl.metrics.advance_width.is_finite(),
                "case '{}' ({font_name}) produced invalid advance_width: {}",
                c.id,
                dl.metrics.advance_width
            );

            if let Some(expected_rects) = c.expect_rects {
                let actual_rects = dl
                    .items
                    .iter()
                    .filter(|i| matches!(i, DisplayItem::Rect { .. }))
                    .count();
                assert_eq!(
                    actual_rects, expected_rects,
                    "case '{}' ({font_name}) rect count mismatch",
                    c.id
                );
            }

            if let Some(expected_diags) = c.expect_diagnostics {
                assert_eq!(
                    dl.diagnostics.len(),
                    expected_diags,
                    "case '{}' ({font_name}) diagnostic count mismatch: {:?}",
                    c.id,
                    dl.diagnostics
                );
            } else {
                assert!(
                    dl.diagnostics.is_empty(),
                    "case '{}' ({font_name}) emitted unexpected diagnostics: {:?}",
                    c.id,
                    dl.diagnostics
                );
            }

            let svg = to_svg(&dl, font);
            assert!(svg.starts_with("<svg ") && svg.ends_with("</svg>\n"));
        }
    }

    // Every Supported or Approximate feature must be backed by at least one test case.
    for f in &manifest.features {
        if f.status == "supported" || f.status == "approximate" {
            assert!(
                covered.contains(&f.id),
                "feature '{}' is marked '{}' but has no covering case in compat.toml",
                f.id,
                f.status
            );
        }
    }
}
