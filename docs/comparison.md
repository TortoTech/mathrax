# Mathrax Visual & Feature Comparison

This page summarizes how Mathrax compares against established third-party math rendering engines on the shared manifest (`tests/fixtures/compat.toml`).

- **Interactive GitHub Pages comparison site:** `docs/index.html`
- **MathML Support Matrix:** [support-mathml.md](support-mathml.md)
- **LaTeX Support Matrix:** [support-latex.md](support-latex.md)

## Benchmark Configuration

| Engine | Version | Role | Font / Output |
|---|---|---|---|
| **Mathrax** | `v0.1.0` | Subject under test | `STIXTwoMath.otf (SIL OFL 1.1)` → `DisplayList` → SVG |
| **MathJax** | `v4.1.3` | Visual reference (MathML + LaTeX) | Node SVG (`fontCache: "none"`) |
| **KaTeX** | `v0.19.1` | LaTeX feature probe | `renderToString` (`throwOnError: true`) |

## Summary (14 Visual Cases)

| Case | Format | Display | Mathrax | MathJax v4.1.3 | KaTeX v0.19.1 |
|---|---|---|---|---|---|
| `quadratic_latex` | latex | display | ✅ SVG (w=165.5) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `quadratic_mathml` | mathml | display | ✅ SVG (w=165.5) | ✅ SVG | N/A (MathML input) |
| `indexed_radical_latex` | latex | display | ✅ SVG (w=91.9) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `indexed_radical_mathml` | mathml | display | ✅ SVG (w=91.9) | ✅ SVG | N/A (MathML input) |
| `sum_display_latex` | latex | display | ✅ SVG (w=109.8) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `sum_inline_latex` | latex | inline | ✅ SVG (w=71.4) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `sum_display_mathml` | mathml | display | ✅ SVG (w=46.9) | ✅ SVG | N/A (MathML input) |
| `prefix_vs_infix_latex` | latex | inline | ✅ SVG (w=129.5) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `explicit_op_spacing_mathml` | mathml | inline | ✅ SVG (w=71.8) | ✅ SVG | N/A (MathML input) |
| `tall_pmatrix_latex` | latex | display | ✅ SVG (w=66.2) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `mtable_columnalign_mathml` | mathml | display | ✅ SVG (w=114.2) | ✅ SVG | N/A (MathML input) |
| `mfenced_custom_mathml` | mathml | display | ✅ SVG (w=57.6) | ✅ SVG | N/A (MathML input) |
| `styles_and_variants_latex` | latex | inline | ✅ SVG (w=159.5) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `styled_color_mathml` | mathml | inline | ✅ SVG (w=65.4) | ✅ SVG | N/A (MathML input) |
