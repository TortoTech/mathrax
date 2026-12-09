# Mathrax MathML Support Matrix

> Auto-generated from `tests/fixtures/compat.toml` via `cargo run --example gen_compat`. Do not edit manually.

| Category | Feature ID | Syntax | Status | Covered Cases | Notes |
|---|---|---|---|---|---|
| Tokens & Rows | `mml.tokens` | `<math>, <mrow>, <mi>, <mn>, <mo>, <mtext>` | ✅ Supported | `quadratic_mathml`, `styles_variants_mathml` | Single-char <mi> defaults to italic; multi-char <mi> defaults to normal; <math display="block\|inline"> and alttext preserved. |
| Fractions & Radicals | `mml.mfrac` | `<mfrac>, linethickness` | ✅ Supported | `quadratic_mathml`, `sum_display_mathml`, `mfenced_custom_mathml` | Uses OpenType MATH fraction/stack constants; linethickness="0" renders a stack without a bar. |
| Fractions & Radicals | `mml.radicals` | `<msqrt>, <mroot>` | ✅ Supported | `quadratic_mathml`, `indexed_radical_mathml` | Stretches radical surd via OpenType MATH vertical variants/assembly with vinculum and optional degree. |
| Scripts & Limits | `mml.scripts` | `<msub>, <msup>, <msubsup>` | ✅ Supported | `quadratic_mathml`, `indexed_radical_mathml`, `sum_display_mathml`, `sum_inline_mathml`, `styles_variants_mathml` | OpenType MATH script scaling, italic correction, and sub/sup gap enforcement. |
| Scripts & Limits | `mml.underover` | `<munder>, <mover>, <munderover>, movablelimits` | ✅ Supported | `sum_display_mathml`, `sum_inline_mathml`, `integral_limits_mathml` | Distinguishes always-stacked limits from movablelimits (inline side vs display above/below). |
| Operators & Delimiters | `mml.op_spacing` | `<mo> form, lspace, rspace, embellished operators, invisible ops` | ✅ Supported | `quadratic_mathml`, `integral_limits_mathml`, `prefix_vs_infix_mathml`, `explicit_spacing_mathml`, `styles_variants_mathml` | Skips space-like elements for form inference, applies embellished operator spacing once at core <mo> font size, and renders U+2061–U+2064 with zero ink. |
| Operators & Delimiters | `mml.fences` | `<mfenced>, fenced <mrow><mo>(</mo>...<mo>)</mo></mrow>` | ✅ Supported | `prefix_vs_infix_mathml`, `tall_pmatrix_mathml`, `mfenced_custom_mathml` | Supports vertical stretchy delimiters (precomposed variants + multi-part assembly) and custom open/close/separators. |
| Tables & Matrices | `mml.mtable` | `<mtable columnalign>, <mtr>, <mtd>` | 🟡 Approximate | `tall_pmatrix_mathml`, `column_align_mathml` | Column-level left/center/right alignment supported; per-cell columnalign, rowalign, and spanning cells are not yet implemented. |
| Style & Spacing | `mml.style_space` | `<mstyle>, <mspace width>, <mphantom>, <semantics>` | 🟡 Approximate | `integral_limits_mathml`, `explicit_spacing_mathml`, `styled_color_mathml` | Supports displaystyle, mathvariant, mathcolor, horizontal mspace, mphantom, and semantics first child; arbitrary fontsize/scriptlevel deltas pending. |
| Style & Spacing | `mml.mpadded` | `<mpadded>, <menclose>, <mmultiscripts>` | ❌ Unsupported | `unsupported_menclose_mathml` | Emits an Unsupported diagnostic and falls back to laying out children. |
| Content MathML | `mml.content` | `<apply>, <ci>, <cn>, <csymbol>` | ⚪ Out of Scope | — | Core engine targets Presentation MathML; Content MathML requires a separate Content-to-Presentation converter. |
