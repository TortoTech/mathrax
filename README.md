# MathRax 📐

**A Native Rust Mathematical Processing & OpenType `MATH` Typesetting Engine**

[![Live Comparison](https://img.shields.io/badge/Live_Comparison-GitHub_Pages-0b6bcb?style=flat-square)](https://tortotech.github.io/mathrax/)
[![License: MIT](https://img.shields.io/badge/License-MIT-green?style=flat-square)](LICENSE)

MathRax is an open-source mathematical processing and typesetting library written in pure Rust. Inspired by the multi-format architecture of MathJax and native Rust engines like [RaTeX](https://github.com/erweixin/RaTeX), MathRax owns its own Presentation IR, OpenType `MATH`-driven layout engine, and renderer-agnostic `DisplayList` output.

👉 **Live Visual Comparison & Support Matrix:** [https://tortotech.github.io/mathrax/](https://tortotech.github.io/mathrax/)

---

## ✨ Highlights

- 🦀 **100% Native Rust** — No JavaScript runtime, headless browser, or WebView required.
- 📐 **OpenType `MATH`-Driven Layout** — Reads constants, math axis, italic corrections, `flac`/`dtls` substitutions, and vertical/horizontal stretchy glyph variants & multi-part assemblies directly from real OpenType math fonts via `ttf-parser`.
- 🔀 **Multi-Format Input** — First-class **Presentation MathML** (MathML Core + common MathML 3 elements) and **LaTeX** math syntax lowering into a shared Presentation IR, while preserving input-specific spacing rules (MathML operator dictionary vs. TeX atom spacing).
- 🎨 **Renderer-Agnostic `DisplayList` & SVG** — Outputs positioned glyph runs, rectangles, and paths with typographic metrics (`advance_width`, `ascent`, `descent`) and `ink_bounds`, plus built-in standalone SVG (`to_svg`) and baseline-aligned SVG fragment (`to_svg_fragment`) renderers.
- 🔤 **Bundled Font & Fallback Text Fonts** — Ships out-of-the-box with `NewCMMath-Book.otf` (matching MathJax v4's New Computer Modern Book weight), supports any custom OpenType `MATH` font (e.g. `STIXTwoMath`), and accepts optional fallback text/CJK fonts (`FontFace::from_text_slice`) for `<mtext>` / `\text{...}`.
- 🧩 **Modular & Feature-Gated** — Clean feature flags (`mathml`, `latex`, `svg`, `bundled-font`) so you only compile what you need.

---

## 🚀 Quick Start

```sh
cargo add mathrax@0.2
```

MathRax supports both one-shot rendering and a two-stage `parse` → `layout` pipeline so host applications can cache parsed formulas and re-layout them at different sizes or fonts:

```rust
use mathrax::{DisplayStyle, FontFace, MathInput, RenderOptions};

// Out-of-the-box default font (NewCMMath-Book.otf):
let font = FontFace::default_math()?;
// Or load any custom OpenType MATH font (e.g. STIX Two Math, Latin Modern Math):
// let font = FontFace::from_slice(custom_font_bytes, 0)?;

let formula = mathrax::parse(MathInput::Latex(r"\frac{-b \pm \sqrt{b^2 - 4ac}}{2a}"))?;
let options = RenderOptions {
    font_size: 20.0,
    display_style: DisplayStyle::Display,
    color: Some("#111827".to_string()),
};

let display_list = mathrax::layout(&formula, &font, &options)?;
let svg = mathrax::to_svg(&display_list, &font);

// Baseline-oriented inner SVG fragment (y = 0 at baseline, no <svg> wrapper):
let fragment = mathrax::to_svg_fragment(&display_list, &font);
```

### Using Fallback Text / CJK Fonts

```rust
use mathrax::{DisplayStyle, FontFace, MathInput, RenderOptions};

let math_font = FontFace::default_math()?;
let text_font = FontFace::from_text_slice(cjk_or_body_font_bytes, 0)?;

let dl = mathrax::render_with_fallbacks(
    MathInput::MathMl("<math><mi>E</mi><mo>=</mo><mtext>能量</mtext></math>"),
    &math_font,
    &[&text_font],
    &RenderOptions::default(),
)?;
let svg = mathrax::to_svg_with_fonts(&dl, &[&math_font, &text_font]);
```

---

## 🏗️ Architecture

```text
           Mathematical Inputs
     +--------------+--------------+
     |                             |
Presentation MathML              LaTeX
     |                             |
MathML Parser                LaTeX Parser
(roxmltree)                 (math subset)
     |                             |
     +--------------+--------------+
                    |
                    v
           Presentation IR (Formula)
    (structure, styles, spans, annotations)
                    |
                    v
       Context Resolution & Layout Engine  <--- OpenType MATH Font
     (MathML op dict / TeX atom rules,          (+ optional fallback
      box model, stretchy variants & assembly)   text/CJK fonts)
                    |
                    v
               DisplayList
     (GlyphRun, Rect, Path, Metrics, InkBounds)
                    |
     +--------------+--------------+
     |                             |
SVG / SVG Fragment         Custom Backends
   (built-in)        (Vello, tiny-skia, PDF, UI)
```

---

## 📊 Compatibility & Visual Comparison

MathRax maintains a single manifest ([tests/fixtures/compat.toml](tests/fixtures/compat.toml)) that drives automated dual-font regression tests, support matrices, and side-by-side visual comparisons against **MathJax v4**:

- 🌐 **Interactive Comparison & Support Site:** [https://tortotech.github.io/mathrax/](https://tortotech.github.io/mathrax/)
- 📋 **MathML Support Matrix:** [docs/support-mathml.md](docs/support-mathml.md)
- 📋 **LaTeX Support Matrix:** [docs/support-latex.md](docs/support-latex.md)
- 📈 **Comparison Summary:** [docs/comparison.md](docs/comparison.md)

To regenerate the matrices and comparison site locally:

```bash
cargo run --example gen_compat
cd tools/compare && npm install && npm run build
```

---

## 📄 License

MIT — see [LICENSE](LICENSE).
