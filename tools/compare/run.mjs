import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';
import katex from 'katex';

const require = createRequire(import.meta.url);
const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '../..');
const docsDir = path.join(repoRoot, 'docs');
const resultsPath = path.join(docsDir, 'generated/mathrax-results.json');

if (!fs.existsSync(resultsPath)) {
  console.error(`Missing ${resultsPath}. Run: cargo run --example gen_compat`);
  process.exit(1);
}

const data = JSON.parse(fs.readFileSync(resultsPath, 'utf8'));
const mathjaxPkg = require('mathjax/package.json');
const katexPkg = require('katex/package.json');

// Initialize MathJax v4 in Node (SVG output, TeX + MathML inputs)
const MathJaxPkg = await import('mathjax');
const MathJax = await MathJaxPkg.init({
  loader: { load: ['input/tex', 'input/mml', 'output/svg'] },
  tex: {
    packages: { '[+]': ['ams'] },
  },
  svg: {
    fontCache: 'none',
  },
});

async function renderMathJaxSvg(c) {
  try {
    const opts = { display: c.display === 'display' };
    const node =
      c.format === 'mathml'
        ? await MathJax.mathml2svgPromise(c.input, opts)
        : await MathJax.tex2svgPromise(c.input, opts);
    const adaptor = MathJax.startup.adaptor;
    // MathJax emits width/height in `ex` (assuming NewCM 1ex ≈ 0.431em).
    // Convert `ex` to `px` at the exact same 24px em-size as Mathrax so
    // the browser's sans-serif UI font x-height doesn't inflate MathJax's SVGs.
    const exToPx = data.font_size * 0.431;
    const svgHtml = adaptor.innerHTML(node).replace(
      /(width|height)="([0-9.]+)ex"/g,
      (_, attr, val) => `${attr}="${(parseFloat(val) * exToPx).toFixed(2)}px"`
    );
    const hasError = svgHtml.includes('data-mjx-error') || svgHtml.includes('<merror');
    return {
      ok: svgHtml.includes('<svg') && !hasError,
      svg: svgHtml,
      error: hasError ? 'MathJax emitted error node' : null,
    };
  } catch (err) {
    return { ok: false, svg: '', error: String(err?.message || err) };
  }
}

function probeKatex(c) {
  if (c.format !== 'latex') {
    return { status: 'N/A (MathML input)', ok: null };
  }
  try {
    katex.renderToString(c.input, {
      displayMode: c.display === 'display',
      throwOnError: true,
      strict: 'warn',
    });
    return { status: `✅ Supported (KaTeX ${katexPkg.version} tested)`, ok: true };
  } catch (err) {
    return { status: `❌ Error: ${err?.message || err}`, ok: false };
  }
}

function escapeHtml(s) {
  return String(s)
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;');
}

function statusPill(status) {
  const map = {
    supported: ['✅ Supported', 'pill-ok'],
    approximate: ['🟡 Approximate', 'pill-warn'],
    unsupported: ['❌ Unsupported', 'pill-err'],
    out_of_scope: ['⚪ Out of Scope', 'pill-muted'],
  };
  const [label, cls] = map[status] || [status, 'pill-muted'];
  return `<span class="pill ${cls}">${label}</span>`;
}

const enrichedCases = [];
for (const c of data.cases) {
  enrichedCases.push({
    ...c,
    mathjax: await renderMathJaxSvg(c),
    katex: probeKatex(c),
  });
}

const renderFeatureRows = (format) =>
  data.features
    .filter((f) => f.format === format)
    .map(
      (f) => `<tr>
        <td>${escapeHtml(f.category)}</td>
        <td><code>${escapeHtml(f.id)}</code></td>
        <td><code>${escapeHtml(f.syntax)}</code></td>
        <td>${statusPill(f.status)}</td>
        <td>${escapeHtml(f.notes)}</td>
      </tr>`
    )
    .join('\n');

const defaultFontId = data.default_font || 'newcm';
const fontOptionsHtml = (data.fonts || [])
  .map(
    (f) =>
      `<option value="${escapeHtml(f.id)}"${f.id === defaultFontId ? ' selected' : ''}>${escapeHtml(f.label)}</option>`
  )
  .join('');

const cleanTitle = (t) => t.replace(/\s*\((LaTeX|MathML)\)\s*$/i, '');

const comparisonRows = enrichedCases
  .map((c) => {
    const fontBlocks = Object.entries(c.renders)
      .map(
        ([fid, r]) => `<div class="font-variant" data-font="${escapeHtml(fid)}" style="${fid === defaultFontId ? '' : 'display:none'}">
          <div class="svg-wrap">${r.svg}</div>
        </div>`
      )
      .join('');
    return `<tr>
      <td>
        <div class="case-title">${escapeHtml(cleanTitle(c.title))}</div>
        <div class="case-meta">
          <span class="tag">${escapeHtml(c.format.toUpperCase())}</span>
          <span class="tag">${escapeHtml(c.display)}</span>
          <code>${escapeHtml(c.id)}</code>
        </div>
      </td>
      <td>
        <pre class="code-box">${escapeHtml(c.input)}</pre>
      </td>
      <td class="render-cell">${fontBlocks}</td>
      <td class="render-cell">
        <div class="svg-wrap mjx-wrap">${c.mathjax.ok ? c.mathjax.svg : `<span class="err-msg">${escapeHtml(c.mathjax.error || 'Failed')}</span>`}</div>
      </td>
      <td class="katex-cell">${escapeHtml(c.katex.status)}</td>
    </tr>`;
  })
  .join('\n');

const html = `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>Mathrax — Compatibility & Visual Comparison</title>
  <style>
    :root {
      --bg: #ffffff;
      --fg: #111827;
      --muted: #6b7280;
      --border: #e5e7eb;
      --surface: #f9fafb;
      --accent: #0b6bcb;
    }
    * { box-sizing: border-box; }
    body {
      margin: 0;
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
      color: var(--fg);
      background: var(--bg);
      line-height: 1.5;
    }
    header {
      border-bottom: 1px solid var(--border);
      background: var(--surface);
      padding: 2rem 1.5rem 1.25rem;
    }
    .container { max-width: 1200px; margin: 0 auto; }
    h1 { margin: 0 0 0.4rem; font-size: 1.85rem; }
    .subtitle { color: var(--muted); margin: 0 0 1rem; }
    .badges { display: flex; flex-wrap: wrap; gap: 0.5rem; font-size: 0.85rem; }
    .badge {
      background: #fff;
      border: 1px solid var(--border);
      border-radius: 999px;
      padding: 0.2rem 0.7rem;
      color: #374151;
    }
    nav.tabs {
      display: flex;
      gap: 0.5rem;
      margin-top: 1.25rem;
      flex-wrap: wrap;
    }
    nav.tabs button {
      border: 1px solid var(--border);
      background: #fff;
      color: var(--fg);
      padding: 0.45rem 0.9rem;
      border-radius: 6px;
      cursor: pointer;
      font-size: 0.9rem;
      font-weight: 500;
    }
    nav.tabs button.active {
      background: var(--accent);
      color: #fff;
      border-color: var(--accent);
    }
    main { padding: 1.5rem; }
    .panel { display: none; }
    .panel.active { display: block; }
    table {
      width: 100%;
      border-collapse: collapse;
      font-size: 0.9rem;
    }
    th, td {
      border: 1px solid var(--border);
      padding: 0.75rem;
      vertical-align: top;
      text-align: left;
    }
    th { background: var(--surface); font-weight: 600; }
    .case-title { font-weight: 600; margin-bottom: 0.25rem; }
    .case-meta { display: flex; gap: 0.35rem; align-items: center; margin-bottom: 0.45rem; font-size: 0.8rem; }
    .tag {
      background: #eef2ff;
      color: #3730a3;
      padding: 0.1rem 0.4rem;
      border-radius: 4px;
      font-weight: 600;
    }
    .code-box {
      margin: 0;
      padding: 0.45rem 0.55rem;
      background: var(--surface);
      border: 1px solid var(--border);
      border-radius: 4px;
      font-size: 0.78rem;
      white-space: pre-wrap;
      word-break: break-all;
      max-width: 340px;
    }
    .render-cell { text-align: center; min-width: 220px; }
    .svg-wrap {
      display: inline-flex;
      align-items: center;
      justify-content: center;
      padding: 0.5rem;
      min-height: 54px;
    }
    .mjx-wrap svg { font-size: 24px; }
    .metrics { font-size: 0.75rem; color: var(--muted); margin-top: 0.25rem; }
    .katex-cell { font-size: 0.82rem; min-width: 150px; }
    .pill {
      display: inline-block;
      padding: 0.15rem 0.5rem;
      border-radius: 999px;
      font-size: 0.8rem;
      font-weight: 600;
      white-space: nowrap;
    }
    .pill-ok { background: #ecfdf5; color: #065f46; }
    .pill-warn { background: #fffbeb; color: #92400e; }
    .pill-err { background: #fef2f2; color: #991b1b; }
    .pill-muted { background: #f3f4f6; color: #4b5563; }
    .err-msg { color: #b91c1c; font-size: 0.8rem; }
    footer {
      border-top: 1px solid var(--border);
      padding: 1.25rem 1.5rem;
      color: var(--muted);
      font-size: 0.85rem;
    }
  </style>
</head>
<body>
  <header>
    <div class="container">
      <h1>Mathrax — Compatibility &amp; Visual Comparison</h1>
      <p class="subtitle">Native Rust OpenType <code>MATH</code> typesetting engine for Presentation MathML &amp; LaTeX.</p>
      <div class="badges">
        <span class="badge">Mathrax v${escapeHtml(data.mathrax_version)} (OpenType MATH)</span>
        <span class="badge">MathJax v${escapeHtml(mathjaxPkg.version)} (Default: NewCM SVG)</span>
        <span class="badge">KaTeX v${escapeHtml(katexPkg.version)} (LaTeX probe)</span>
        <span class="badge">Font Size: ${data.font_size}px</span>
      </div>
      <nav class="tabs">
        <button class="active" data-tab="visual">Visual Comparison (${enrichedCases.length})</button>
        <button data-tab="mathml">MathML Support Matrix</button>
        <button data-tab="latex">LaTeX Support Matrix</button>
        <button data-tab="ecosystem">Ecosystem Positioning</button>
      </nav>
    </div>
  </header>

  <main class="container">
    <section id="tab-visual" class="panel active">
      <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:0.75rem;margin-bottom:0.75rem;">
        <p class="subtitle" style="margin:0;">Same raw input rendered by Mathrax (OpenType MATH) and MathJax v4 (default NewCM SVG). Natural widths are preserved.</p>
        <label style="font-size:0.88rem;font-weight:500;">
          Mathrax Font:
          <select id="font-select" style="margin-left:0.35rem;padding:0.3rem 0.55rem;border:1px solid var(--border);border-radius:6px;background:#fff;font-size:0.85rem;">
            ${fontOptionsHtml}
          </select>
        </label>
      </div>
      <table>
        <thead>
          <tr>
            <th>Case</th>
            <th>Input</th>
            <th>Mathrax (Rust / OpenType MATH)</th>
            <th>MathJax v${escapeHtml(mathjaxPkg.version)} (JS / SVG)</th>
            <th>KaTeX Probe</th>
          </tr>
        </thead>
        <tbody>
          ${comparisonRows}
        </tbody>
      </table>
    </section>

    <section id="tab-mathml" class="panel">
      <table>
        <thead>
          <tr><th>Category</th><th>Feature ID</th><th>Syntax</th><th>Status</th><th>Notes</th></tr>
        </thead>
        <tbody>${renderFeatureRows('mathml')}</tbody>
      </table>
    </section>

    <section id="tab-latex" class="panel">
      <table>
        <thead>
          <tr><th>Category</th><th>Feature ID</th><th>Syntax</th><th>Status</th><th>Notes</th></tr>
        </thead>
        <tbody>${renderFeatureRows('latex')}</tbody>
      </table>
    </section>

    <section id="tab-ecosystem" class="panel">
      <table>
        <thead>
          <tr><th>Engine</th><th>Language / Runtime</th><th>Inputs</th><th>Font / Layout Model</th><th>Outputs</th></tr>
        </thead>
        <tbody>
          <tr>
            <td><strong>Mathrax</strong></td>
            <td>Native Rust (no JS/WebView)</td>
            <td>Presentation MathML, LaTeX subset</td>
            <td>OpenType <code>MATH</code> table (<code>ttf-parser</code>)</td>
            <td>Renderer-agnostic <code>DisplayList</code>, SVG</td>
          </tr>
          <tr>
            <td><strong>MathJax v4</strong></td>
            <td>JavaScript (Browser / Node)</td>
            <td>LaTeX, Presentation MathML, AsciiMath</td>
            <td>MathJax font packages</td>
            <td>CHTML, SVG</td>
          </tr>
          <tr>
            <td><strong>KaTeX</strong></td>
            <td>JavaScript (Browser / Node)</td>
            <td>LaTeX</td>
            <td>KaTeX metrics &amp; fonts</td>
            <td>HTML/CSS, MathML</td>
          </tr>
          <tr>
            <td><strong>RaTeX</strong></td>
            <td>Native Rust</td>
            <td>LaTeX</td>
            <td>KaTeX-derived metrics &amp; fonts</td>
            <td>DisplayList, SVG</td>
          </tr>
          <tr>
            <td><strong>Typst</strong></td>
            <td>Native Rust</td>
            <td>Typst markup/math syntax</td>
            <td>OpenType <code>MATH</code> table</td>
            <td>PDF, SVG, PNG</td>
          </tr>
          <tr>
            <td><strong>Chromium MathML</strong></td>
            <td>C++ (Blink)</td>
            <td>MathML Core</td>
            <td>OpenType <code>MATH</code> + CSS</td>
            <td>Browser DOM</td>
          </tr>
        </tbody>
      </table>
    </section>
  </main>

  <footer>
    <div class="container">
      Generated from <code>tests/fixtures/compat.toml</code>. Source: <a href="https://github.com/TortoTech/mathrax">TortoTech/mathrax</a>.
    </div>
  </footer>

  <script>
    document.querySelectorAll('nav.tabs button').forEach((btn) => {
      btn.addEventListener('click', () => {
        document.querySelectorAll('nav.tabs button').forEach((b) => b.classList.remove('active'));
        document.querySelectorAll('main .panel').forEach((p) => p.classList.remove('active'));
        btn.classList.add('active');
        document.getElementById('tab-' + btn.dataset.tab).classList.add('active');
      });
    });
    const fontSelect = document.getElementById('font-select');
    if (fontSelect) {
      fontSelect.addEventListener('change', () => {
        const chosen = fontSelect.value;
        document.querySelectorAll('.font-variant').forEach((el) => {
          el.style.display = el.dataset.font === chosen ? '' : 'none';
        });
      });
    }
  </script>
</body>
</html>
`;

fs.writeFileSync(path.join(docsDir, 'index.html'), html, 'utf8');

const comparisonMd = `# Mathrax Visual & Feature Comparison

This page summarizes how Mathrax compares against established third-party math rendering engines on the shared manifest (\`tests/fixtures/compat.toml\`).

- **Interactive GitHub Pages comparison site:** \`docs/index.html\`
- **MathML Support Matrix:** [support-mathml.md](support-mathml.md)
- **LaTeX Support Matrix:** [support-latex.md](support-latex.md)

## Benchmark Configuration

| Engine | Version | Role | Font / Output |
|---|---|---|---|
| **Mathrax** | \`v${data.mathrax_version}\` | Subject under test | Default: \`NewCMMath-Regular.otf\` (switchable to \`STIXTwoMath.otf\`) → \`DisplayList\` → SVG |
| **MathJax** | \`v${mathjaxPkg.version}\` | Visual reference (MathML + LaTeX) | Default \`mathjax-newcm\` Node SVG (\`fontCache: "none"\`) |
| **KaTeX** | \`v${katexPkg.version}\` | LaTeX feature probe | \`renderToString\` (\`throwOnError: true\`) |

## Summary (${enrichedCases.length} Visual Cases)

| Case | Format | Display | Mathrax (NewCM) | MathJax v${mathjaxPkg.version} | KaTeX v${katexPkg.version} |
|---|---|---|---|---|---|
${enrichedCases
  .map(
    (c) =>
      `| \`${c.id}\` | ${c.format} | ${c.display} | ✅ SVG (w=${c.renders[defaultFontId].advance_width.toFixed(1)}) | ${c.mathjax.ok ? '✅ SVG' : '❌ Error'} | ${c.katex.status} |`
  )
  .join('\n')}
`;

fs.writeFileSync(path.join(docsDir, 'comparison.md'), comparisonMd, 'utf8');
console.log(`Generated docs/index.html and docs/comparison.md (${enrichedCases.length} cases)`);
