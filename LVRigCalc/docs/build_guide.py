"""Builds LVRigCalc_LabVIEW_Guide.html from LVRigCalc_LabVIEW_Guide.md and guide_visuals.html.

Usage:  python build_guide.py

The Markdown guide is the single source of the text. This script converts it
to a self-contained HTML page (no internet needed) and inserts the visual
blocks from guide_visuals.html where the Markdown contains <!-- visual:NAME -->.
Only the Markdown features used by the guide are supported: headings, tables,
lists, fenced code, paragraphs, rules, inline code, bold, italic and links.
"""

import html
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SOURCE = os.path.join(HERE, "LVRigCalc_LabVIEW_Guide.md")
VISUALS = os.path.join(HERE, "guide_visuals.html")
OUTPUT = os.path.join(HERE, "LVRigCalc_LabVIEW_Guide.html")

# --artifact <path>: page body for the claude.ai artifact viewer (no document
# wrapper, no theme button, repository links shown as plain text).
ARTIFACT = "--artifact" in sys.argv


# ---------------------------------------------------------------------------
# Markdown subset -> HTML
# ---------------------------------------------------------------------------

def slug(text):
    """GitHub-style heading anchor: '6. Codes' -> '6-codes'."""
    text = re.sub(r"<[^>]+>", "", text).lower()
    text = re.sub(r"[^\w\s-]", "", text)
    return re.sub(r"\s", "-", text.strip())


def inline(text):
    """Inline formatting: code, bold, italic, links (HTML-escaped first)."""
    parts = re.split(r"(`[^`]+`)", text)
    out = []
    for part in parts:
        if part.startswith("`") and part.endswith("`") and len(part) > 1:
            out.append(f"<code>{html.escape(part[1:-1])}</code>")
            continue
        part = html.escape(part, quote=False)
        part = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", part)
        part = re.sub(r"(?<![\w*])\*(?!\s)(.+?)(?<!\s)\*(?![\w*])", r"<em>\1</em>", part)
        part = re.sub(r"\[([^\]]+)\]\(([^)]+)\)", link, part)
        part = re.sub(r"&lt;(https?://[^&]+)&gt;", r'<a href="\1">\1</a>', part)
        out.append(part)
    return "".join(out)


def link(match):
    label, target = match.group(1), match.group(2)
    if target.endswith("LVRigCalc_LabVIEW_Guide.html"):
        target = "#top"
    elif ARTIFACT and not target.startswith(("http", "#")):
        return label  # repository file: not part of the published page
    return f'<a href="{target}">{label}</a>'


def table(lines):
    rows = [[cell.strip() for cell in line.strip().strip("|").split("|")] for line in lines]
    header, body = rows[0], rows[2:]
    head = "".join(f"<th>{inline(cell)}</th>" for cell in header)
    rows_html = "".join(
        "<tr>" + "".join(f"<td>{inline(cell)}</td>" for cell in row) + "</tr>" for row in body
    )
    return f'<div class="table-wrap"><table><thead><tr>{head}</tr></thead><tbody>{rows_html}</tbody></table></div>'


def markdown_to_html(source, visuals):
    lines = source.split("\n")
    out, toc = [], []
    i = 0
    while i < len(lines):
        line = lines[i]
        stripped = line.strip()

        visual = re.fullmatch(r"<!-- visual:(\w+) -->", stripped)
        if visual:
            out.append(visuals[visual.group(1)])
            i += 1
        elif stripped.startswith("```"):
            code = []
            i += 1
            while not lines[i].strip().startswith("```"):
                code.append(lines[i])
                i += 1
            out.append(f"<pre><code>{html.escape(chr(10).join(code))}</code></pre>")
            i += 1
        elif re.match(r"#{1,4} ", stripped):
            level = len(stripped.split(" ")[0])
            text = stripped[level + 1:]
            anchor = slug(text)
            if level == 2:
                toc.append((anchor, text))
            out.append(f'<h{level} id="{anchor}">{inline(text)}</h{level}>')
            i += 1
        elif stripped == "---":
            out.append("<hr>")
            i += 1
        elif stripped.startswith("|"):
            block = []
            while i < len(lines) and lines[i].strip().startswith("|"):
                block.append(lines[i])
                i += 1
            out.append(table(block))
        elif re.match(r"(- |\d+\. )", stripped):
            ordered = bool(re.match(r"\d+\. ", stripped))
            items = []
            while i < len(lines) and lines[i].strip():
                item = lines[i].strip()
                if re.match(r"(- |\d+\. )", item):
                    items.append(re.sub(r"^(- |\d+\. )", "", item))
                else:
                    items[-1] += " " + item  # continuation line
                i += 1
            tag = "ol" if ordered else "ul"
            out.append(f"<{tag}>" + "".join(f"<li>{inline(item)}</li>" for item in items) + f"</{tag}>")
        elif not stripped:
            i += 1
        else:
            paragraph = []
            while i < len(lines) and lines[i].strip() and not re.match(
                    r"(#{1,4} |\||```|- |\d+\. |<!-- visual:|---$)", lines[i].strip()):
                paragraph.append(lines[i].strip())
                i += 1
            out.append(f"<p>{inline(' '.join(paragraph))}</p>")
    return "\n".join(out), toc


def load_visuals():
    text = open(VISUALS, encoding="utf-8").read()
    blocks = re.findall(r"<!-- begin:(\w+) -->(.*?)<!-- end:\1 -->", text, re.S)
    return {name: body.strip() for name, body in blocks}


# ---------------------------------------------------------------------------
# Page
# ---------------------------------------------------------------------------

STYLE = r"""
:root {
  --bg: #f5f6f8; --panel: #ffffff; --panel-2: #eef1f4; --line: #d7dce2;
  --text: #1b2028; --muted: #5d6877; --accent: #1f6feb; --accent-soft: #dbe8fd;
  --ok: #15803d; --warn: #b45309; --bad: #c62828; --bad-soft: #fde8e8;
  --w-bool: #13893b; --w-int: #1f5fd6; --w-float: #d9730d; --w-err: #c9a400; --w-clu: #8b5a2b;
  --code-bg: #f0f2f5;
  color-scheme: light;
}
@media (prefers-color-scheme: dark) {
  :root:not([data-theme="light"]) {
    --bg: #0f1216; --panel: #171b21; --panel-2: #1f242c; --line: #2d343e;
    --text: #e6e9ee; --muted: #95a1b1; --accent: #58a6ff; --accent-soft: #1b2d45;
    --ok: #4ade80; --warn: #f5a524; --bad: #f87171; --bad-soft: #3a1d1f;
    --w-bool: #3ccf6e; --w-int: #5b9bff; --w-float: #ff9f43; --w-err: #f2d03b; --w-clu: #c99a6b;
    --code-bg: #1c2128; color-scheme: dark;
  }
}
:root[data-theme="dark"] {
  --bg: #0f1216; --panel: #171b21; --panel-2: #1f242c; --line: #2d343e;
  --text: #e6e9ee; --muted: #95a1b1; --accent: #58a6ff; --accent-soft: #1b2d45;
  --ok: #4ade80; --warn: #f5a524; --bad: #f87171; --bad-soft: #3a1d1f;
  --w-bool: #3ccf6e; --w-int: #5b9bff; --w-float: #ff9f43; --w-err: #f2d03b; --w-clu: #c99a6b;
  --code-bg: #1c2128; color-scheme: dark;
}
* { box-sizing: border-box; }
html { scroll-behavior: smooth; }
body { margin: 0; background: var(--bg); color: var(--text);
  font: 15px/1.6 system-ui, -apple-system, "Segoe UI", sans-serif; }
code, pre { font-family: ui-monospace, "Cascadia Mono", Consolas, monospace; font-size: 0.9em; }
code { background: var(--code-bg); padding: 1px 5px; border-radius: 4px; }
pre { background: var(--code-bg); padding: 14px 16px; border-radius: 8px; overflow-x: auto;
  border: 1px solid var(--line); line-height: 1.45; }
pre code { background: none; padding: 0; }
a { color: var(--accent); }
header.top { background: var(--panel); border-bottom: 1px solid var(--line); padding-block: 18px;
  padding-left: max(24px, env(safe-area-inset-left, 0px)); padding-right: max(24px, env(safe-area-inset-right, 0px)); }
header.top h1 { margin: 0; font-size: 22px; }
header.top p { margin: 4px 0 0; color: var(--muted); }
.layout { display: grid; grid-template-columns: 250px minmax(0, 1fr); gap: 32px;
  max-width: 1280px; margin: 0 auto; padding-block: 24px;
  padding-left: max(24px, env(safe-area-inset-left, 0px)); padding-right: max(24px, env(safe-area-inset-right, 0px)); }
nav.toc { position: sticky; top: 16px; align-self: start; max-height: calc(100vh - 32px); overflow-y: auto;
  font-size: 14px; }
nav.toc a { display: block; padding: 5px 10px; border-radius: 6px; color: var(--text); text-decoration: none; }
nav.toc a:hover, nav.toc a.active { background: var(--accent-soft); color: var(--accent); }
main { min-width: 0; }
main h1 { display: none; }
main h2 { margin-top: 44px; padding-top: 8px; border-top: 1px solid var(--line); font-size: 21px; }
main h3 { margin-top: 28px; font-size: 17px; }
main hr { display: none; }
.table-wrap { overflow-x: auto; margin: 12px 0; border: 1px solid var(--line); border-radius: 8px; }
table { border-collapse: collapse; width: 100%; background: var(--panel); font-size: 14px; }
th, td { text-align: left; padding: 7px 10px; border-bottom: 1px solid var(--line); vertical-align: top; }
th { background: var(--panel-2); font-weight: 600; }
tr:last-child td { border-bottom: none; }
figure.visual { margin: 20px 0; padding: 16px; background: var(--panel); border: 1px solid var(--line);
  border-radius: 12px; }
figure.visual svg { width: 100%; height: auto; display: block; }
figcaption { margin-top: 10px; font-size: 13px; color: var(--muted); }
.muted { color: var(--muted); }
/* diagram classes */
.zone { fill: var(--panel-2); stroke: var(--line); }
.zone.dll { fill: var(--accent-soft); }
.zone-title { fill: var(--text); font-size: 15px; font-weight: 650; }
.box { fill: var(--panel); stroke: var(--line); }
.box.accent { stroke: var(--accent); stroke-width: 2; }
.box-title { fill: var(--text); font-size: 13.5px; font-weight: 600; }
.box-text { fill: var(--muted); font-size: 12.5px; }
.arrowhead { fill: var(--muted); }
.flow { stroke: var(--accent); stroke-width: 2.5; fill: none; }
.flow.back { stroke: var(--ok); }
.flow-text { fill: var(--muted); font-size: 12px; }
.lv-node { fill: #fffbe6; stroke: #a08a3c; }
.lv-node.io { fill: #e8f3ff; stroke: #5b84b8; }
.lv-node.dll { fill: #fff0e0; stroke: #d9730d; stroke-width: 2; }
.lv-node-text { fill: #1b2028; font-size: 13px; font-weight: 600; }
.lv-small { fill: var(--muted); font-size: 11.5px; }
.lv-node + .lv-small, .lv-node ~ .lv-small { }
.lv-loop { fill: none; stroke: #8d8d8d; stroke-width: 6; }
.lv-loop.timed { stroke: #6f7ea0; }
.lv-sr { fill: #8d8d8d; }
.wire { fill: none; stroke-width: 3; }
.wire.bool { stroke: var(--w-bool); } .wire.int, .wire.u8 { stroke: var(--w-int); }
.wire.err { stroke: var(--w-err); stroke-width: 4; }
.state { stroke-width: 2; }
.state.ok { fill: color-mix(in srgb, var(--ok) 14%, var(--panel)); stroke: var(--ok); }
.state.run { fill: var(--accent-soft); stroke: var(--accent); }
.state.wait { fill: color-mix(in srgb, var(--warn) 14%, var(--panel)); stroke: var(--warn); }
.state.fault { fill: var(--bad-soft); stroke: var(--bad); }
.state.stop { fill: var(--panel-2); stroke: var(--muted); stroke-dasharray: 5 4; }
.state-title { fill: var(--text); font-size: 14px; font-weight: 650; }
.state-text { fill: var(--muted); font-size: 11.5px; }
.edge { stroke: var(--muted); stroke-width: 1.8; fill: none; }
.edge.dashed { stroke-dasharray: 5 4; }
.edge-text { fill: var(--text); font-size: 12px; }
.lane { fill: var(--muted); font-size: 12px; text-anchor: end; }
.sig { fill: none; stroke-width: 2.2; }
.sig.out { stroke: var(--w-float); } .sig.in { stroke: var(--w-int); } .sig.done { stroke: var(--ok); }
.sig.num { stroke: var(--muted); }
.cmd-idle { fill: var(--panel-2); } .cmd-run { fill: color-mix(in srgb, var(--w-float) 22%, var(--panel)); }
.cmd-label, .num-label { fill: var(--text); font-size: 12px; }
.note { fill: var(--muted); font-size: 11.5px; }
.mark { stroke: var(--bad); stroke-dasharray: 3 3; stroke-width: 1.5; }
/* interactive */
.tabs { display: flex; gap: 6px; flex-wrap: wrap; margin-bottom: 12px; }
.tab { font: inherit; font-size: 14px; padding: 6px 12px; border-radius: 8px; border: 1px solid var(--line);
  background: var(--panel-2); color: var(--text); cursor: pointer; }
.tab.active { background: var(--accent); border-color: var(--accent); color: #fff; }
.clfn-layout { display: grid; grid-template-columns: minmax(0, 1.5fr) minmax(220px, 1fr); gap: 16px; align-items: start; }
.clfn-detail { background: var(--panel-2); border-radius: 10px; padding: 14px; font-size: 14px; position: sticky; top: 16px; }
.clfn-detail h4 { margin: 0 0 6px; font-family: ui-monospace, Consolas, monospace; font-size: 15px; }
.clfn-detail dl { display: grid; grid-template-columns: auto 1fr; gap: 4px 10px; margin: 8px 0 0; }
.clfn-detail dt { color: var(--muted); }
.clfn-detail dd { margin: 0; }
.term { cursor: pointer; }
.term-label { fill: var(--text); font-size: 13px; font-family: ui-monospace, Consolas, monospace; }
.term-label.sensor { fill: var(--w-float); }
.term:hover .term-label, .term.selected .term-label { font-weight: 700; }
.term-dot { stroke: var(--panel); stroke-width: 1.5; }
.clfn-body { fill: #fff8e1; stroke: #a08a3c; stroke-width: 2; }
.clfn-title { fill: #1b2028; font-size: 14px; font-weight: 700; }
.bytemap { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 6px; }
.byte-cell { border-radius: 6px; padding: 6px 8px; font-size: 12px; border: 1px solid var(--line); cursor: default; }
.byte-cell b { display: block; font-family: ui-monospace, Consolas, monospace; font-size: 12px; word-break: break-all; }
.byte-cell span { color: var(--muted); }
.byte-cell.g0 { background: var(--panel-2); }
.byte-cell.g1 { background: color-mix(in srgb, var(--w-int) 14%, var(--panel)); }
.byte-cell.g2 { background: color-mix(in srgb, var(--w-float) 16%, var(--panel)); }
.byte-cell.g3 { background: color-mix(in srgb, var(--w-bool) 14%, var(--panel)); }
.byte-cell.hot { outline: 2px solid var(--accent); }
.legend { display: flex; flex-wrap: wrap; gap: 6px; margin: 0 0 10px; }
.legend .byte-cell { padding: 2px 8px; }
.bytemap-info { min-height: 3em; margin: 10px 0 0; font-size: 14px; }
.decoder-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(170px, 1fr)); gap: 12px; align-items: end; }
.decoder-grid label { display: grid; gap: 4px; font-size: 13px; color: var(--muted); }
.decoder-grid input, .decoder-grid select { font: inherit; padding: 6px 8px; border-radius: 6px;
  border: 1px solid var(--line); background: var(--panel); color: var(--text); }
.decoder-out { font-weight: 650; padding: 8px 10px; border-radius: 8px; background: var(--panel-2); }
.theme-toggle { float: right; font: inherit; font-size: 13px; padding: 5px 10px; border-radius: 8px;
  border: 1px solid var(--line); background: var(--panel-2); color: var(--text); cursor: pointer; }
@media (max-width: 860px) {
  .layout { grid-template-columns: 1fr; padding-block: 16px; gap: 8px;
    padding-left: max(16px, env(safe-area-inset-left, 0px)); padding-right: max(16px, env(safe-area-inset-right, 0px)); }
  nav.toc { position: static; max-height: none; display: flex; flex-wrap: wrap; gap: 4px; }
  nav.toc a { padding: 4px 8px; background: var(--panel-2); }
  .clfn-layout { grid-template-columns: 1fr; }
  .clfn-detail { position: static; }
  header.top { padding-block: 14px; padding-left: max(16px, env(safe-area-inset-left, 0px));
    padding-right: max(16px, env(safe-area-inset-right, 0px)); }
}
@media print {
  nav.toc, .theme-toggle { display: none; }
  .layout { grid-template-columns: 1fr; }
  figure.visual { break-inside: avoid; }
}
"""

SCRIPT = r"""
(function () {
  "use strict";
  // ---------------- Theme toggle ----------------
  const toggle = document.getElementById("theme-toggle");
  if (toggle) toggle.addEventListener("click", () => {
    const dark = document.documentElement.dataset.theme === "dark" ||
      (!document.documentElement.dataset.theme && matchMedia("(prefers-color-scheme: dark)").matches);
    document.documentElement.dataset.theme = dark ? "light" : "dark";
  });

  // ---------------- Table of contents highlight ----------------
  const links = [...document.querySelectorAll("nav.toc a")];
  const observer = new IntersectionObserver((entries) => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      links.forEach((a) => a.classList.toggle("active", a.hash === "#" + entry.target.id));
    }
  }, { rootMargin: "0px 0px -70% 0px" });
  document.querySelectorAll("main h2").forEach((h) => observer.observe(h));

})();
"""


def build():
    source = open(SOURCE, encoding="utf-8").read()
    body, toc = markdown_to_html(source, load_visuals())
    title_match = re.search(r"^# (.+)$", source, re.M)
    title = title_match.group(1) if title_match else "LVRigCalc LabVIEW Guide"
    toc_html = "".join(f'<a href="#{anchor}">{html.escape(text)}</a>' for anchor, text in toc
                       if anchor != "contents")
    content = f"""<header class="top" id="top">
  {"" if ARTIFACT else '<button class="theme-toggle" id="theme-toggle" type="button">Light / dark</button>'}
  <h1>{html.escape(title)}</h1>
  <p>DLL version 0.2.0 · Call Library Function Node setup, configuration and result layout. Source: docs/LVRigCalc_LabVIEW_Guide.md.</p>
</header>
<div class="layout">
  <nav class="toc" aria-label="Contents">{toc_html}</nav>
  <main>
{body}
  </main>
</div>
<script>{SCRIPT}</script>"""
    if ARTIFACT:
        page = f"""<title>LVRigCalc LabVIEW Guide</title>
<meta name="claude:viewport-fit-sides" content="cover">
<style>{STYLE}</style>
{content}
"""
        output = sys.argv[sys.argv.index("--artifact") + 1]
    else:
        page = f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>LVRigCalc LabVIEW Guide</title>
<style>{STYLE}</style>
</head>
<body>
{content}
</body>
</html>
"""
        output = OUTPUT
    open(output, "w", encoding="utf-8").write(page)
    print(f"Written {output}")


if __name__ == "__main__":
    build()
