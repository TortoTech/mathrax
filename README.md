# Mathrax

**A Native Rust Mathematical Processing and Typesetting Engine**

Mathrax is an open-source mathematical processing engine written in Rust. Inspired by the architecture and capabilities of MathJax, it aims to provide native support for mathematical markup parsing, format conversion, typesetting, rendering, and accessibility.

Rather than porting MathJax's JavaScript implementation, Mathrax builds on existing Rust infrastructure and initially reuses [RaTeX](https://github.com/erweixin/RaTeX) as its mathematical typesetting backend.

The long-term goal is to make mathematical content a first-class, reusable component of the Rust ecosystem.

## Vision

Mathematical content appears throughout ebooks, academic papers, technical documentation, scientific applications, and educational software. Yet the Rust ecosystem lacks a broadly reusable, native solution that combines multiple mathematical input formats, reliable typesetting, format conversion, and accessibility.

Mathrax aims to bridge this gap.

Design goals:

- **Native Rust:** no mandatory JavaScript runtime, browser engine, or WebView.
- **Multiple formats:** support mathematical content from LaTeX and Presentation MathML, with additional formats considered later.
- **Shared representation:** separate input syntax from mathematical structure and rendering.
- **Reusable typesetting:** build on RaTeX rather than duplicate its existing layout infrastructure.
- **Standards-oriented:** use measurable standards-based compatibility targets.
- **Accessibility-first:** preserve structure and semantics for speech, navigation, and assistive technologies.
- **Cross-platform:** keep the core suitable for desktop, mobile, server, and WebAssembly environments.

## Architecture

Mathrax follows a multi-format processing architecture inspired by MathJax.

```text
                 Mathematical Inputs
          +-------------+-------------+
          |             |             |
        LaTeX      Presentation    AsciiMath
                     MathML        (future)
          |             |             |
          v             v             v
      RaTeX Parser  MathML Parser  AsciiMath Parser
          |             |             |
          +-------------+-------------+
                        |
                        v
              Mathematical Core AST
             / Normalization / Semantics
                        |
                        v
                RaTeX Layout Backend
                        |
                        v
                    DisplayList
                        |
          +-------------+-------------+
          |             |             |
       Native          SVG       Other outputs
      Rendering       Output       (future)
```

The architecture separates mathematical input formats from the typesetting backend. New parsers and serializers should be addable without implementing a separate rendering engine for every format.

## Core Components

### 1. Mathematical Core

A shared mathematical representation, independent of the original input syntax.

Responsibilities:

- Mathematical expression structures.
- Identifiers, numbers, operators, and text.
- Fractions, radicals, scripts, accents, and arrays.
- Mathematical styles and presentation attributes.
- Source metadata and annotations.
- Normalization and structural transformations.
- Preservation of format-specific information that cannot be represented directly by the shared core.

The shared representation should not force every MathML feature into a LaTeX-shaped model. MathML-specific attributes and source information may need to remain attached to nodes or in a parallel metadata layer.

### 2. Input Formats

#### LaTeX

Reuse RaTeX's existing parser and AST wherever practical. Avoid maintaining a second LaTeX parser.

#### Presentation MathML

Implement a native Rust parser, initially targeting [MathML Core](https://www.w3.org/TR/mathml-core/), then expand toward broader MathML 3 Presentation compatibility.

Important elements to investigate include:

- Token and row elements: `mi`, `mn`, `mo`, `mtext`, `mrow`, `mstyle`.
- Fractions and radicals: `mfrac`, `msqrt`, `mroot`.
- Scripts and limits: `msub`, `msup`, `msubsup`, `mover`, `munder`, `munderover`.
- Fences and tables: `mfenced`, `mtable`, `mtr`, `mtd`.
- Spacing and layout: `mspace`, `mpadded`, `mphantom`.
- Additional structures: `menclose`, `mmultiscripts`, `semantics`, and annotations.

This list is a development checklist, not a claim that all listed features belong to MathML Core or are already supported.

#### AsciiMath (future)

Consider AsciiMath as an optional lightweight textual input format after the initial LaTeX and MathML paths are established.

### 3. Output Formats

Planned output capabilities:

- **Presentation MathML:** serialize mathematical structures into interoperable MathML.
- **LaTeX:** export supported structures into LaTeX compatible with RaTeX.
- **DisplayList:** reuse RaTeX's native rendering representation.
- **SVG:** provide scalable vector output through the existing rendering infrastructure.
- **Accessibility representations:** generate structured speech and navigation information from the mathematical representation.

Round-trip conversion is not expected to be lossless for every format. Where necessary, preserve source annotations and format-specific metadata.

### 4. Typesetting Backend

Initially reuse [RaTeX](https://github.com/erweixin/RaTeX).

RaTeX already provides important infrastructure:

- LaTeX parsing and a structured AST.
- Mathematical layout and layout boxes.
- Fractions, radicals, scripts, operators, and arrays.
- Mathematical font metrics and OpenType MATH-related mechanisms.
- DisplayList output.
- SVG and other rendering outputs.

Mathrax should extend this infrastructure where necessary rather than duplicate existing mathematical layout algorithms.

MathML-specific layout behavior may require extensions, especially for operator dictionary properties, spacing dimensions, padding, table alignment, and other Presentation MathML attributes. Compatibility must be validated feature by feature.

### 5. Accessibility

Accessibility is a first-class design objective. The mathematical representation should support more than visual rendering.

Planned capabilities:

- Mathematical speech descriptions.
- Hierarchical formula navigation.
- Navigation into fractions, numerators, denominators, scripts, and table cells.
- Screen reader integration.
- Braille mathematical output.
- Preservation of semantic annotations and source structure.

The accessibility layer should operate on mathematical structures rather than attempting to infer meaning from rendered SVG or pixels.

## Standards and Compatibility Strategy

Mathrax will adopt an incremental standards strategy.

| Format / Standard | Strategy |
|---|---|
| LaTeX | Reuse RaTeX capabilities; document compatibility boundaries |
| MathML Core | Initial MathML implementation target |
| MathML 3 Presentation | Gradual expansion and compatibility testing |
| Content MathML | Future semantic-processing research |
| AsciiMath | Optional future input |

MathML Core is the initial target because it provides a practical, testable subset for native mathematical rendering.

MathML 3 Presentation is a longer-term compatibility goal. Supporting MathML Core must not be presented as full MathML 3 or MathML 4 support.

Full Content MathML support is not an initial requirement.

## Proposed Workspace Structure

The crate boundaries are provisional and should be validated against the actual shared AST and RaTeX integration design.

```text
mathrax/
├── Cargo.toml
├── README.md
├── crates/
│   ├── mathrax-core/
│   │   ├── ast/
│   │   ├── normalize/
│   │   └── semantics/
│   ├── mathrax-mathml/
│   │   ├── parser/
│   │   ├── serializer/
│   │   └── normalize/
│   ├── mathrax-asciimath/       # future
│   ├── mathrax-a11y/
│   │   ├── speech/
│   │   ├── navigation/
│   │   └── braille/
│   └── mathrax-ratex/
│       └── adapter/
└── tests/
    ├── mathml-core/
    ├── conversion/
    ├── accessibility/
    └── visual-regression/
```

## Development Roadmap

### Phase 1 — Foundation

- Establish the Rust workspace and project conventions.
- Study RaTeX's existing AST, layout boxes, and public APIs.
- Define the shared mathematical representation.
- Implement LaTeX-to-Presentation-MathML serialization from the RaTeX AST.
- Establish structural conversion tests.

### Phase 2 — Native MathML

- Implement a MathML XML parser.
- Support common MathML Core structures.
- Map parsed structures to the shared mathematical representation.
- Integrate with the RaTeX layout backend.
- Produce native DisplayList output.
- Validate against W3C MathML Core tests.

### Phase 3 — Compatibility and Conversion

- Expand MathML 3 Presentation support.
- Implement MathML-specific layout extensions.
- Improve operator dictionary behavior, matrix layout, and equation alignment.
- Implement MathML-to-LaTeX conversion where a faithful mapping exists.
- Preserve annotations and source metadata when conversion is lossy.

### Phase 4 — Accessibility

- Mathematical speech generation.
- Hierarchical mathematical navigation.
- Screen reader integration.
- Braille output.
- Semantic annotations and structured representations.

### Phase 5 — Ecosystem

- Optional AsciiMath input.
- Content MathML research.
- Additional output backends.
- Stable public APIs.
- Integration with Rust document, publishing, and scientific applications.

## Testing Strategy

Mathrax should prioritize standards-based tests and real-world documents.

Important references:

- [W3C MathML repository](https://github.com/w3c/mathml)
- [MathML Core specification](https://www.w3.org/TR/mathml-core/)
- [MathJax](https://github.com/mathjax/MathJax)
- [RaTeX](https://github.com/erweixin/RaTeX)
- [Pandoc texmath](https://github.com/jgm/texmath)
- [transpect/mml2tex](https://github.com/transpect/mml2tex)

Testing should cover:

1. Parsing correctness.
2. Structural conversion correctness.
3. MathML attribute and source metadata preservation.
4. RaTeX parser/layout compatibility.
5. Visual comparison against reference renderers.
6. Accessibility and semantic preservation.
7. Malformed input handling and resource safety.
8. Real-world EPUB and document samples.

MathJax can serve as an important reference implementation for comparison, but it should not be treated as a perfect implementation of every MathML feature.

## Design Principles

- **Native Rust:** no mandatory JavaScript runtime or browser engine.
- **Standards-oriented:** prioritize interoperable mathematical formats.
- **Backend reuse:** reuse RaTeX instead of duplicating typesetting infrastructure.
- **Separation of concerns:** keep parsing, semantic representation, layout, and rendering independent.
- **Accessibility-first:** preserve mathematical structure and meaning.
- **Incremental compatibility:** prefer measurable compatibility targets over unsupported claims of complete standards coverage.
- **Cross-platform:** make the core reusable across desktop, mobile, server, and WebAssembly applications.

## Related Projects

- [Torto](https://github.com/TortoTech/torto) — Native Rust ebook reader.
- [RaTeX](https://github.com/erweixin/RaTeX) — Native Rust LaTeX-compatible mathematical typesetting engine.
- [MathJax](https://github.com/mathjax/MathJax) — Multi-format mathematical typesetting framework.
- [KaTeX](https://github.com/KaTeX/KaTeX) — Web-based mathematical typesetting.
- [Pandoc texmath](https://github.com/jgm/texmath) — Mathematical format conversion library.

## Project Status

Early design and research.

The initial focus is establishing the mathematical core, LaTeX-to-MathML serialization, native MathML parsing, and integration with RaTeX.

APIs, crate boundaries, and compatibility targets may evolve during implementation.
