use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

use mathrax::{render, to_svg, DisplayStyle, FontFace, MathInput, RenderOptions};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
struct Manifest {
    features: Vec<Feature>,
    cases: Vec<Case>,
}

#[derive(Debug, Deserialize, Serialize)]
struct Feature {
    id: String,
    format: String,
    category: String,
    syntax: String,
    status: String,
    notes: String,
}

#[derive(Debug, Deserialize, Serialize)]
struct Case {
    id: String,
    title: String,
    format: String,
    display: String,
    input: String,
    features: Vec<String>,
    visual: bool,
    expect_rects: Option<usize>,
    expect_diagnostics: Option<usize>,
}

#[derive(Debug, Serialize)]
struct FontInfo {
    id: String,
    label: String,
    file: String,
    default: bool,
}

#[derive(Debug, Serialize)]
struct FontRender {
    svg: String,
    advance_width: f32,
    ascent: f32,
    descent: f32,
    diagnostics_count: usize,
}

#[derive(Debug, Serialize)]
struct RenderedCase {
    id: String,
    title: String,
    format: String,
    display: String,
    input: String,
    features: Vec<String>,
    renders: BTreeMap<String, FontRender>,
}

#[derive(Debug, Serialize)]
struct ExportPayload {
    mathrax_version: String,
    default_font: String,
    fonts: Vec<FontInfo>,
    font_size: f32,
    features: Vec<Feature>,
    cases: Vec<RenderedCase>,
}

fn status_badge(status: &str) -> &'static str {
    match status {
        "supported" => "✅ Supported",
        "approximate" => "🟡 Approximate",
        "unsupported" => "❌ Unsupported",
        "out_of_scope" => "⚪ Out of Scope",
        _ => "❓ Unknown",
    }
}

fn render_markdown_matrix(format: &str, title: &str, features: &[Feature], cases: &[Case]) -> String {
    let mut out = String::new();
    out.push_str(&format!("# {title}\n\n"));
    out.push_str("> Auto-generated from `tests/fixtures/compat.toml` via `cargo run --example gen_compat`. Do not edit manually.\n\n");
    out.push_str("| Category | Feature ID | Syntax | Status | Covered Cases | Notes |\n");
    out.push_str("|---|---|---|---|---|---|\n");

    for f in features.iter().filter(|f| f.format == format) {
        let linked: Vec<String> = cases
            .iter()
            .filter(|c| c.features.iter().any(|id| id == &f.id))
            .map(|c| format!("`{}`", c.id))
            .collect();
        let cases_col = if linked.is_empty() {
            "—".to_string()
        } else {
            linked.join(", ")
        };
        let syntax_escaped = f.syntax.replace('|', "\\|");
        let notes_escaped = f.notes.replace('|', "\\|");
        out.push_str(&format!(
            "| {} | `{}` | `{}` | {} | {} | {} |\n",
            f.category,
            f.id,
            syntax_escaped,
            status_badge(&f.status),
            cases_col,
            notes_escaped
        ));
    }
    out
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest_str =
        fs::read_to_string(root.join("tests/fixtures/compat.toml")).expect("read compat.toml");
    let manifest: Manifest = toml::from_str(&manifest_str).expect("parse compat.toml");

    let newcm_bytes = fs::read(root.join("tests/fixtures/fonts/NewCMMath-Regular.otf"))
        .expect("read NewCMMath-Regular.otf");
    let stix_bytes =
        fs::read(root.join("tests/fixtures/fonts/STIXTwoMath.otf")).expect("read STIXTwoMath.otf");
    let newcm_font = FontFace::from_slice(&newcm_bytes, 0).expect("load NewCMMath-Regular.otf");
    let stix_font = FontFace::from_slice(&stix_bytes, 0).expect("load STIXTwoMath.otf");

    let loaded_fonts: [(&str, &FontFace<'_>); 2] = [("newcm", &newcm_font), ("stix2", &stix_font)];

    let feature_ids: HashSet<&str> = manifest.features.iter().map(|f| f.id.as_str()).collect();
    for c in &manifest.cases {
        for fid in &c.features {
            assert!(
                feature_ids.contains(fid.as_str()),
                "case '{}' references unknown feature '{}'",
                c.id,
                fid
            );
        }
    }

    let docs_dir = root.join("docs");
    let gen_dir = docs_dir.join("generated");
    fs::create_dir_all(&gen_dir).expect("create docs/generated");

    let mml_md = render_markdown_matrix(
        "mathml",
        "Mathrax MathML Support Matrix",
        &manifest.features,
        &manifest.cases,
    );
    let tex_md = render_markdown_matrix(
        "latex",
        "Mathrax LaTeX Support Matrix",
        &manifest.features,
        &manifest.cases,
    );
    fs::write(docs_dir.join("support-mathml.md"), mml_md).expect("write support-mathml.md");
    fs::write(docs_dir.join("support-latex.md"), tex_md).expect("write support-latex.md");

    let font_size = 24.0_f32;
    let mut rendered_cases = Vec::new();
    for c in manifest.cases.into_iter().filter(|c| c.visual) {
        let display_style = if c.display == "display" {
            DisplayStyle::Display
        } else {
            DisplayStyle::Inline
        };
        let mut renders = BTreeMap::new();
        for (font_key, font) in loaded_fonts {
            let input = match c.format.as_str() {
                "mathml" => MathInput::MathMl(&c.input),
                "latex" => MathInput::Latex(&c.input),
                other => panic!("unsupported format: {other}"),
            };
            let dl = render(
                input,
                font,
                &RenderOptions {
                    font_size,
                    display_style,
                    color: Some("#111827".to_string()),
                },
            )
            .unwrap_or_else(|e| panic!("failed to render case '{}' ({font_key}): {e}", c.id));
            let svg = to_svg(&dl, font);
            renders.insert(
                font_key.to_string(),
                FontRender {
                    svg,
                    advance_width: dl.metrics.advance_width,
                    ascent: dl.metrics.ascent,
                    descent: dl.metrics.descent,
                    diagnostics_count: dl.diagnostics.len(),
                },
            );
        }

        rendered_cases.push(RenderedCase {
            id: c.id,
            title: c.title,
            format: c.format,
            display: c.display,
            input: c.input,
            features: c.features,
            renders,
        });
    }

    let payload = ExportPayload {
        mathrax_version: env!("CARGO_PKG_VERSION").to_string(),
        default_font: "newcm".to_string(),
        fonts: vec![
            FontInfo {
                id: "newcm".to_string(),
                label: "New Computer Modern Math (Default — matches MathJax v4)".to_string(),
                file: "NewCMMath-Regular.otf".to_string(),
                default: true,
            },
            FontInfo {
                id: "stix2".to_string(),
                label: "STIX Two Math".to_string(),
                file: "STIXTwoMath.otf".to_string(),
                default: false,
            },
        ],
        font_size,
        features: manifest.features,
        cases: rendered_cases,
    };

    let json = serde_json::to_string_pretty(&payload).expect("serialize json");
    fs::write(gen_dir.join("mathrax-results.json"), json).expect("write mathrax-results.json");
    println!(
        "Generated docs/support-mathml.md, docs/support-latex.md, and docs/generated/mathrax-results.json ({} visual cases x 2 fonts)",
        payload.cases.len()
    );
}
