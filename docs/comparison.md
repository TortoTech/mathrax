# Mathrax Visual & Feature Comparison

This page summarizes how Mathrax compares against established third-party math rendering engines on the shared manifest (`tests/fixtures/compat.toml`).

- **Interactive GitHub Pages comparison site:** `docs/index.html`
- **MathML Support Matrix:** [support-mathml.md](support-mathml.md)
- **LaTeX Support Matrix:** [support-latex.md](support-latex.md)

## Benchmark Configuration

| Engine | Version | Role | Font / Output |
|---|---|---|---|
| **Mathrax** | `v0.1.0` | Subject under test | Default: `NewCMMath-Regular.otf` (switchable to `STIXTwoMath.otf`) → `DisplayList` → SVG |
| **MathJax** | `v4.1.3` | Visual reference (MathML + LaTeX) | Default `mathjax-newcm` Node SVG (`fontCache: "none"`) |
| **KaTeX** | `v0.19.1` | LaTeX feature probe | `renderToString` (`throwOnError: true`) |

## Summary (28 Visual Cases)

| Case | Format | Display | Mathrax (NewCM) | MathJax v4.1.3 | KaTeX v0.19.1 |
|---|---|---|---|---|---|
| `quadratic_latex` | latex | display | ✅ SVG (w=170.9) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `quadratic_mathml` | mathml | display | ✅ SVG (w=170.9) | ✅ SVG | N/A (MathML input) |
| `indexed_radical_latex` | latex | display | ✅ SVG (w=99.0) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `indexed_radical_mathml` | mathml | display | ✅ SVG (w=99.0) | ✅ SVG | N/A (MathML input) |
| `sum_display_latex` | latex | display | ✅ SVG (w=120.4) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `sum_display_mathml` | mathml | display | ✅ SVG (w=120.4) | ✅ SVG | N/A (MathML input) |
| `sum_inline_latex` | latex | inline | ✅ SVG (w=78.8) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `sum_inline_mathml` | mathml | inline | ✅ SVG (w=78.8) | ✅ SVG | N/A (MathML input) |
| `integral_limits_latex` | latex | display | ✅ SVG (w=191.1) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `integral_limits_mathml` | mathml | display | ✅ SVG (w=102.4) | ✅ SVG | N/A (MathML input) |
| `prefix_vs_infix_latex` | latex | inline | ✅ SVG (w=132.7) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `prefix_vs_infix_mathml` | mathml | inline | ✅ SVG (w=132.7) | ✅ SVG | N/A (MathML input) |
| `explicit_spacing_latex` | latex | inline | ✅ SVG (w=103.3) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `explicit_spacing_mathml` | mathml | inline | ✅ SVG (w=65.7) | ✅ SVG | N/A (MathML input) |
| `tall_pmatrix_latex` | latex | display | ✅ SVG (w=85.2) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `tall_pmatrix_mathml` | mathml | display | ✅ SVG (w=85.2) | ✅ SVG | N/A (MathML input) |
| `column_align_latex` | latex | display | ✅ SVG (w=115.2) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `column_align_mathml` | mathml | display | ✅ SVG (w=115.2) | ✅ SVG | N/A (MathML input) |
| `styles_variants_latex` | latex | inline | ✅ SVG (w=164.8) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `styles_variants_mathml` | mathml | inline | ✅ SVG (w=164.8) | ✅ SVG | N/A (MathML input) |
| `accents_bars_latex` | latex | display | ✅ SVG (w=176.9) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `accents_bars_mathml` | mathml | display | ✅ SVG (w=176.9) | ✅ SVG | N/A (MathML input) |
| `wide_accents_arrows_latex` | latex | display | ✅ SVG (w=180.9) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `wide_accents_arrows_mathml` | mathml | display | ✅ SVG (w=180.9) | ✅ SVG | N/A (MathML input) |
| `cases_binom_latex` | latex | display | ✅ SVG (w=292.7) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `cases_binom_mathml` | mathml | display | ✅ SVG (w=292.7) | ✅ SVG | N/A (MathML input) |
| `boxed_enclose_latex` | latex | display | ✅ SVG (w=146.1) | ✅ SVG | ✅ Supported (KaTeX 0.19.1 tested) |
| `boxed_enclose_mathml` | mathml | display | ✅ SVG (w=172.2) | ✅ SVG | N/A (MathML input) |
