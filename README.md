# Mathrax

**A Native Rust Mathematical Processing and OpenType MATH Typesetting Engine**

Mathrax is an open-source mathematical processing and typesetting library written in Rust. Inspired by the multi-format architecture of MathJax and the native Rust typesetting ideas of projects like [RaTeX](https://github.com/erweixin/RaTeX), Mathrax owns its own Presentation IR, OpenType `MATH`-driven layout engine, and renderer-agnostic `DisplayList` output.

The long-term goal is to make mathematical content a first-class, reusable component of the Rust ecosystem—usable across SVG, GPU renderers (Vello, wgpu), rasterizers (tiny-skia), UI frameworks (egui, gpui), PDF/publishing pipelines, and WebAssembly.

## Design Goals

- **Native Rust:** no JavaScript runtime, browser engine, or WebView.
- **Multi-format inputs:** Presentation MathML and LaTeX math syntax lowering into a shared Presentation IR, while preserving input-specific layout intent (e.g. MathML operator dictionary vs TeX atom spacing).
- **OpenType `MATH`-driven layout:** font metrics, math axis, script scaling, italic corrections, and stretchy glyph variants/assemblies are read directly from real OpenType math fonts (such as STIX Two Math or Latin Modern Math) via `ttf-parser`.
- **Renderer-agnostic `DisplayList`:** outputs positioned glyph runs (with font face IDs), filled rectangles (for fraction bars / radical vinculums), and filled paths, along with both typographic metrics (`advance_width`, `ascent`, `descent`) and `ink_bounds`.
- **Incremental & modular:** starts as a single feature-gated crate (`mathml`, `latex`, `svg`) with clean internal boundaries.

## Architecture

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
     (MathML op dict / TeX atom rules,          (ttf-parser: constants,
      box model, stretchy variants & assembly)   glyph metrics & outlines)
                    |
                    v
               DisplayList
     (GlyphRun, Rect, Path, Metrics, InkBounds)
                    |
     +--------------+--------------+
     |                             |
SVG Output                 Custom Backends
(built-in)           (Vello, tiny-skia, PDF, UI)
```

## Public API Overview

Mathrax supports both one-shot rendering and a two-stage `parse` -> `layout` pipeline so host applications can cache parsed formulas and re-layout them with different fonts or sizes:

```rust
use mathrax::{FontFace, MathInput, RenderOptions, DisplayStyle};

// Out-of-the-box default font (New Computer Modern Math, matching MathJax v4):
let font = FontFace::default_math()?;
// Or switch to any custom OpenType MATH font (e.g. STIX Two Math, Latin Modern Math):
// let font = FontFace::from_slice(custom_font_bytes, 0)?;

let formula = mathrax::parse(MathInput::Latex(r"\frac{-b \pm \sqrt{b^2 - 4ac}}{2a}"))?;
let options = RenderOptions {
    font_size: 20.0,
    display_style: DisplayStyle::Display,
    ..Default::default()
};
let display_list = mathrax::layout(&formula, &font, &options)?;
let svg = mathrax::to_svg(&display_list, &font);
```

## MVP Scope & Roadmap

### Phase 1 — Core OpenType MATH Engine & Multi-Format MVP
- OpenType `MATH` font adapter via `ttf-parser` (constants, italic correction, vertical variants & glyph assemblies, glyph outlines).
- Presentation IR (`Formula`) with source spans, explicit styles, and input-specific operator metadata.
- Box-model layout engine: rows, tokens (`mi`/`mn`/`mo`/`mtext`), MathML operator dictionary & TeX atom spacing (`Bin -> Ord`), fractions, radicals (with optional index), scripts (`sub`/`sup`/`subsup`), under/over & movable limits (`\sum`), vertical stretchy delimiters (precomposed variants + multi-part assembly), and basic matrices with column alignment.
- Presentation MathML parser (`mathml` feature) and narrow LaTeX math parser (`latex` feature).
- Renderer-agnostic `DisplayList` + built-in SVG path renderer (`svg` feature).
- Dual-font geometric & SVG regression tests (STIX Two Math & Latin Modern Math).

### Phase 2 — Broader Standards Coverage
- Expanded Presentation MathML (MathML Core + common MathML 3 elements like `mpadded`, `menclose`, `mmultiscripts`, `mtable` row/cell alignment).
- Expanded LaTeX math commands, accents, environments (`aligned`, `cases`, `bmatrix`, etc.).
- Horizontal stretchy operators, MathKern, and pluggable `MathFont` trait.

### Phase 3 — Accessibility & Format Conversion
- Structural navigation and speech generation directly from the Presentation IR and preserved annotations.
- MathML <-> LaTeX serialization with explicit lossy-mapping diagnostics.

## Compatibility & Visual Comparison

Mathrax maintains a single manifest ([tests/fixtures/compat.toml](tests/fixtures/compat.toml)) that drives automated regression tests, support matrices, and side-by-side visual comparisons against MathJax v4 and KaTeX:

- **Interactive GitHub Pages Comparison & Support Site:** [docs/index.html](docs/index.html)
- **MathML Support Matrix:** [docs/support-mathml.md](docs/support-mathml.md)
- **LaTeX Support Matrix:** [docs/support-latex.md](docs/support-latex.md)
- **Benchmark Summary:** [docs/comparison.md](docs/comparison.md)

To regenerate the matrices and comparison site locally:

```bash
cargo run --example gen_compat
cd tools/compare && npm install && npm run build
```

## License

MIT — see [LICENSE](LICENSE).
