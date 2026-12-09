# Mathrax LaTeX Support Matrix

> Auto-generated from `tests/fixtures/compat.toml` via `cargo run --example gen_compat`. Do not edit manually.

| Category | Feature ID | Syntax | Status | Covered Cases | Notes |
|---|---|---|---|---|---|
| Basic Math | `tex.basic` | `identifiers, numbers, +, -, =, <, >, Greek letters` | ✅ Supported | `quadratic_latex`, `sum_display_latex`, `prefix_vs_infix_latex`, `explicit_spacing_latex`, `styles_variants_latex`, `accents_bars_latex`, `wide_accents_arrows_latex`, `boxed_enclose_latex` | TeX atom spacing table with Bin -> Ord conversion for unary/prefix operators. |
| Fractions & Radicals | `tex.frac_sqrt` | `\frac{a}{b}, \sqrt{x}, \sqrt[n]{x}` | ✅ Supported | `quadratic_latex`, `indexed_radical_latex`, `sum_display_latex`, `cases_binom_latex` | Shares OpenType MATH fraction and radical layout with MathML. |
| Scripts & Limits | `tex.scripts_limits` | `_, ^, \sum, \prod, \int, \limits, \nolimits` | ✅ Supported | `quadratic_latex`, `indexed_radical_latex`, `sum_display_latex`, `sum_inline_latex`, `integral_limits_latex`, `boxed_enclose_latex` | Display-style largeop variants and movable limits; \limits/\nolimits override placement. |
| Delimiters & Matrices | `tex.delimiters` | `\left...\right, pmatrix, bmatrix, Bmatrix, vmatrix, Vmatrix, cases, aligned, \binom, \substack, array{lcr}` | ✅ Supported | `tall_pmatrix_latex`, `column_align_latex`, `cases_binom_latex` | Vertical stretchy delimiters (variants + assembly), piecewise cases, display-style aligned equations (align omits auto-numbering), binomials, substack, and column-aligned matrices. |
| Accents & Stretchy Arrows | `tex.accents` | `\hat, \bar, \tilde, \vec, \dot, \overline, \underline, \widehat, \widetilde, \xrightarrow, \xleftarrow` | ✅ Supported | `accents_bars_latex`, `wide_accents_arrows_latex` | Fixed & wide stretchy accents (flac/dtls, up to font's widest variant), overbar/underbar rules, and horizontal stretchy labeled arrows. |
| Style & Spacing | `tex.styles_space` | `\text, \mathrm, \mathbf, \mathbb, \displaystyle, \!, \,, \:, \;, \quad` | ✅ Supported | `integral_limits_latex`, `explicit_spacing_latex`, `styles_variants_latex` | Maps \mathbf/\mathbb via Unicode Mathematical Alphanumeric Symbols; explicit spaces add to TeX atom glue. |
| Macros & Packages | `tex.macros` | `\newcommand, \def, TikZ, full TeX macro expansion` | ⚪ Out of Scope | — | Mathrax targets a clean math-mode subset rather than a full TeX engine. |
