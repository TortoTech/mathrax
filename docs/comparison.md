# MathRax Visual & Feature Comparison

This page summarizes how MathRax compares against established third-party math rendering engines on the shared manifest (`tests/fixtures/compat.toml`).

- **Interactive GitHub Pages comparison site:** `docs/index.html`
- **MathML Support Matrix:** [support-mathml.md](support-mathml.md)
- **LaTeX Support Matrix:** [support-latex.md](support-latex.md)

## Benchmark Configuration

| Engine | Version | Role | Font / Output |
|---|---|---|---|
| **MathRax** | `v0.1.1` | Subject under test | Default: `NewCMMath-Book.otf` (switchable to `STIXTwoMath.otf`) → `DisplayList` → SVG |
| **MathJax** | `v4.1.3` | Visual reference (MathML + LaTeX) | Default `mathjax-newcm` Node SVG (`fontCache: "none"`) |

## Summary (31 Visual Cases)

| Case | Format | Display | MathRax (NewCM) | MathJax v4.1.3 |
|---|---|---|---|---|
| `quadratic_latex` | latex | display | ✅ SVG (w=170.9) | ✅ SVG |
| `quadratic_mathml` | mathml | display | ✅ SVG (w=170.9) | ✅ SVG |
| `indexed_radical_latex` | latex | display | ✅ SVG (w=99.0) | ✅ SVG |
| `indexed_radical_mathml` | mathml | display | ✅ SVG (w=99.0) | ✅ SVG |
| `sum_display_latex` | latex | display | ✅ SVG (w=120.4) | ✅ SVG |
| `sum_display_mathml` | mathml | display | ✅ SVG (w=120.4) | ✅ SVG |
| `sum_inline_latex` | latex | inline | ✅ SVG (w=78.8) | ✅ SVG |
| `sum_inline_mathml` | mathml | inline | ✅ SVG (w=78.8) | ✅ SVG |
| `integral_limits_latex` | latex | display | ✅ SVG (w=191.1) | ✅ SVG |
| `integral_limits_mathml` | mathml | display | ✅ SVG (w=102.4) | ✅ SVG |
| `prefix_vs_infix_latex` | latex | inline | ✅ SVG (w=132.7) | ✅ SVG |
| `prefix_vs_infix_mathml` | mathml | inline | ✅ SVG (w=132.7) | ✅ SVG |
| `explicit_spacing_latex` | latex | inline | ✅ SVG (w=103.3) | ✅ SVG |
| `explicit_spacing_mathml` | mathml | inline | ✅ SVG (w=65.7) | ✅ SVG |
| `tall_pmatrix_latex` | latex | display | ✅ SVG (w=85.2) | ✅ SVG |
| `tall_pmatrix_mathml` | mathml | display | ✅ SVG (w=85.2) | ✅ SVG |
| `column_align_latex` | latex | display | ✅ SVG (w=115.2) | ✅ SVG |
| `column_align_mathml` | mathml | display | ✅ SVG (w=115.2) | ✅ SVG |
| `styles_variants_latex` | latex | inline | ✅ SVG (w=164.8) | ✅ SVG |
| `styles_variants_mathml` | mathml | inline | ✅ SVG (w=164.8) | ✅ SVG |
| `accents_bars_latex` | latex | display | ✅ SVG (w=176.5) | ✅ SVG |
| `accents_bars_mathml` | mathml | display | ✅ SVG (w=176.5) | ✅ SVG |
| `arrow_scripts_mathml` | mathml | display | ✅ SVG (w=205.2) | ✅ SVG |
| `overarrow_accents_latex` | latex | display | ✅ SVG (w=205.2) | ✅ SVG |
| `underarrow_accents_latex` | latex | display | ✅ SVG (w=205.2) | ✅ SVG |
| `wide_accents_arrows_latex` | latex | display | ✅ SVG (w=180.9) | ✅ SVG |
| `wide_accents_arrows_mathml` | mathml | display | ✅ SVG (w=166.5) | ✅ SVG |
| `cases_binom_latex` | latex | display | ✅ SVG (w=292.7) | ✅ SVG |
| `cases_binom_mathml` | mathml | display | ✅ SVG (w=292.7) | ✅ SVG |
| `boxed_enclose_latex` | latex | display | ✅ SVG (w=157.0) | ✅ SVG |
| `boxed_enclose_mathml` | mathml | display | ✅ SVG (w=173.5) | ✅ SVG |
