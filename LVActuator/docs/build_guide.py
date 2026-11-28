"""Builds LVActuator_Guide.html from LVActuator_Guide.md and guide_visuals.html.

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
SOURCE = os.path.join(HERE, "LVActuator_Guide.md")
VISUALS = os.path.join(HERE, "guide_visuals.html")
OUTPUT = os.path.join(HERE, "LVActuator_Guide.html")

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
    if target.endswith("LVActuator_Guide.html"):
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
  const NS = "http://www.w3.org/2000/svg";
  const el = (tag, attrs, parent) => {
    const node = document.createElementNS(NS, tag);
    for (const [key, value] of Object.entries(attrs || {})) node.setAttribute(key, value);
    if (parent) parent.appendChild(node);
    return node;
  };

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

  // ---------------- Call Library Function Node ----------------
  // [name, C type, LabVIEW type, CLFN setting, wire, meaning, sensorOnly]
  const T = {
    u32: ["uint32_t", "U32", "Numeric U32, Pass: Value", "int"],
    i32: ["int32_t", "I32", "Numeric I32, Pass: Value", "int"],
    u8v: ["uint8_t", "U8 (Boolean → 0/1)", "Numeric U8, Pass: Value", "bool"],
    i8a: ["const int8_t *", "I8 array", "Array I8, Array Data Pointer", "int"],
    u8a: ["const uint8_t *", "U8 array (Boolean → 0/1)", "Array U8, Array Data Pointer", "bool"],
    f32a: ["const float *", "SGL array", "Array 4-byte Single, Array Data Pointer", "float"],
    ou8b: ["uint8_t *", "U8 array → Boolean", "Array U8, Array Data Pointer (pre-allocate)", "bool"],
    ou8: ["uint8_t *", "U8 array", "Array U8, Array Data Pointer (pre-allocate)", "int"],
    ou16: ["uint16_t *", "U16 array", "Array U16, Array Data Pointer (pre-allocate)", "int"],
    ou32: ["uint32_t *", "U32 array", "Array U32, Array Data Pointer (pre-allocate)", "int"],
    of32: ["float *", "SGL array", "Array 4-byte Single, Array Data Pointer (pre-allocate)", "float"],
    pu16: ["uint16_t *", "U16", "Numeric U16, Pass: Pointer to Value", "int"],
  };
  const inputs = [
    ["time_ms", "u32", "LabVIEW Tick Count (ms). Roll-over is handled."],
    ["system_health", "u8v", "FALSE: all outputs OFF, nothing processed."],
    ["fault_reset", "u8v", "Common: rising edge clears faults and retry warnings of all actuators."],
    ["count", "i32", "Number of actuators; must equal the LVA_Init count."],
    ["command[]", "i8a", "-1 no activity, 0 disengage, 1 engage, 2 mid. A command starts when it changes."],
    ["engaged_feedback[]", "u8a", "Engaged limit switch / top proximity sensor."],
    ["disengaged_feedback[]", "u8a", "Disengaged limit switch / bottom proximity sensor."],
    ["mid_feedback[]", "u8a", "Mid limit switch / proximity sensor."],
    ["interlock[]", "u8a", "TRUE = OK. FALSE turns the outputs OFF immediately."],
    ["permissive[]", "u8a", "TRUE = a new command may start."],
    ["position_raw[]", "f32a", "Analog position sensor value in mA or V.", true],
  ];
  const outputs = [
    ["return value", "i32", "Error code, 0 = OK. Convert a non-zero value to an error cluster."],
    ["engage[]", "ou8b", "Engage solenoid / motor up output → digital output."],
    ["disengage[]", "ou8b", "Disengage solenoid / motor down output → digital output."],
    ["task_over[]", "ou8b", "TRUE = command completed."],
    ["solenoid_timer_ms[]", "ou32", "Remaining solenoid pulse time (counts down)."],
    ["feedback_timer_ms[]", "ou32", "Remaining feedback delay / maximum run time (counts down)."],
    ["position[]", "ou8", "0 Unknown, 1 Disengaged, 2 Engaged, 3 Mid, 4 Moving."],
    ["travel_time_ms[]", "ou32", "Measured travel time of the last completed command."],
    ["cycle_count[]", "ou32", "Completed engage commands (maintenance)."],
    ["fault_id[]", "ou16", "0 = no fault, otherwise ID × 8 + n."],
    ["command_error[]", "ou8", "Error of the last command, 0 = OK (e.g. 7 PERMISSIVE_MISSING)."],
    ["retry_attempt[]", "ou8", "0 = first try, 1 = first retry, ..."],
    ["retry_total[]", "ou32", "All retries since start."],
    ["retry_warning[]", "ou8b", "TRUE after any retry, until a fault reset."],
    ["actual_position_pct[]", "of32", "Sensor position in % of stroke.", true],
    ["speed_pct_per_s[]", "of32", "Speed in %/s, positive towards engaged.", true],
    ["sensor_fault[]", "ou8", "0 none, 1 out of range, 2 no movement, 3 disagreement.", true],
    ["first_out_fault_id", "pu16", "First fault since everything was last OK (one value)."],
  ];

  const svg = document.getElementById("clfn-svg");
  const detail = document.getElementById("clfn-detail");
  let variant = "execute";

  function showDetail(entry, direction) {
    const [name, typeKey, meaning, sensorOnly] = entry;
    const [cType, lvType, setting] = T[typeKey];
    detail.innerHTML = `<h4>${name}</h4><p>${meaning}</p><dl>
      <dt>Direction</dt><dd>${direction}</dd>
      <dt>C type</dt><dd><code>${cType}</code></dd>
      <dt>LabVIEW</dt><dd>${lvType}</dd>
      <dt>CLFN</dt><dd>${setting}</dd>
      ${sensorOnly ? "<dt>Only in</dt><dd>LVA_ExecuteSensor</dd>" : ""}</dl>`;
  }

  function drawNode() {
    svg.innerHTML = "";
    const shownIn = inputs.filter((e) => variant === "sensor" || !e[3]);
    const shownOut = outputs.filter((e) => variant === "sensor" || !e[3]);
    const rows = Math.max(shownIn.length, shownOut.length);
    const top = 56, step = 30, height = top + rows * step + 20;
    svg.setAttribute("viewBox", `0 0 640 ${height}`);
    el("rect", { class: "clfn-body", x: 250, y: 20, width: 140, height: height - 30, rx: 6 }, svg);
    const title = variant === "sensor" ? "LVA_ExecuteSensor" : "LVA_Execute";
    el("text", { class: "clfn-title", x: 320, y: 42, "text-anchor": "middle" }, svg).textContent = title;

    const addTerminal = (entry, index, side) => {
      const y = top + index * step;
      const [name, typeKey, , sensorOnly] = entry;
      const wire = T[typeKey][3];
      const isArray = name.endsWith("[]");
      const group = el("g", { class: "term", tabindex: 0, role: "button",
        "aria-label": `${name}, ${side === "in" ? "input" : "output"}` }, svg);
      const x1 = side === "in" ? 200 : 390, x2 = side === "in" ? 250 : 440;
      el("line", { x1, x2, y1: y, y2: y, stroke: `var(--w-${wire})`, "stroke-width": isArray ? 5 : 2.5 }, group);
      if (isArray) el("line", { x1, x2, y1: y, y2: y, stroke: "var(--panel)", "stroke-width": 1.5 }, group);
      el("circle", { class: "term-dot", cx: side === "in" ? 250 : 390, cy: y, r: 5, fill: `var(--w-${wire})` }, group);
      const label = el("text", { class: "term-label" + (sensorOnly ? " sensor" : ""),
        x: side === "in" ? 192 : 448, y: y + 4, "text-anchor": side === "in" ? "end" : "start" }, group);
      label.textContent = name;
      el("rect", { x: side === "in" ? 0 : 390, y: y - 13, width: 250, height: 26, fill: "transparent" }, group);
      const select = () => {
        svg.querySelectorAll(".term").forEach((t) => t.classList.remove("selected"));
        group.classList.add("selected");
        showDetail(entry, side === "in" ? "Input" : "Output");
      };
      group.addEventListener("click", select);
      group.addEventListener("keydown", (event) => { if (event.key === "Enter" || event.key === " ") select(); });
    };
    shownIn.forEach((entry, index) => addTerminal(entry, index, "in"));
    shownOut.forEach((entry, index) => addTerminal(entry, index, "out"));
  }

  document.querySelectorAll("#clfn .tab").forEach((tab) => tab.addEventListener("click", () => {
    document.querySelectorAll("#clfn .tab").forEach((t) => t.classList.toggle("active", t === tab));
    variant = tab.dataset.variant;
    drawNode();
  }));
  drawNode();

  // ---------------- Cluster byte map ----------------
  const commandFields = [
    ["solenoid_on_time_ms", "U32", "Pulse length; Bypass completion time"],
    ["feedback_delay_ms", "U32", "Feedback timeout / maximum run time"],
    ["feedback_mode", "U32", "0 Bypass, 1 Feedback only, 2 Feedback + Time"],
    ["feedback_check_enable", "U32", "0 = behaves as Bypass"],
    ["fault_enable", "U32", "0 = no fault for this command"],
    ["solenoid_mode", "U32", "0 Pulse, 1 Hold until feedback"],
    ["simulated_travel_ms", "U32", "Simulation mode only"],
    ["feedback_type", "U32", "0 Continuous, 1 Momentary"],
    ["retry_count", "U32", "0..10 extra attempts"],
    ["retry_delay_ms", "U32", "Pause between attempts"],
  ];
  const clusters = {
    actuator: [
      ...[["medium", "U32", "0 Hydraulic, 1 Pneumatic"], ["acting_type", "U32", "0 Single, 1 Double"],
        ["feedback_count", "U32", "0, 2 or 3"], ["max_solenoid_on_ms", "U32", "Coil protection, 0 = off"],
        ["fault_type_enable", "U32", "Bit mask, 255 = all"], ["interlock_latch", "U32", "1 = latch as fault 8"]
      ].map((f) => [...f, 0, "actuator"]),
      ...commandFields.map((f) => [...f, 1, "commands[0] disengage"]),
      ...commandFields.map((f) => [...f, 2, "commands[1] engage"]),
      ...commandFields.map((f) => [...f, 3, "commands[2] mid"]),
    ],
    sensor: [
      ["feedback_source", "U32", "0 switches, 1 sensor, 2 sensor + switches"],
      ["raw_at_disengaged", "SGL", "Raw value at 0 %"], ["raw_at_engaged", "SGL", "Raw value at 100 %"],
      ["disengaged_limit_pct", "SGL", "e.g. 2"], ["engaged_limit_pct", "SGL", "e.g. 98"],
      ["mid_center_pct", "SGL", "e.g. 50"], ["mid_window_pct", "SGL", "e.g. 3"],
      ["range_low_pct", "SGL", "e.g. -5"], ["range_high_pct", "SGL", "e.g. 105"],
      ["out_of_range_delay_ms", "U32", "e.g. 200"], ["no_movement_distance_pct", "SGL", "e.g. 2"],
      ["no_movement_time_ms", "U32", "e.g. 500, 0 = off"], ["disagreement_delay_ms", "U32", "e.g. 300"],
      ["sensor_fault_enable", "U32", "bit 0 range, 1 movement, 2 disagreement"],
    ].map((f) => [...f, f[1] === "SGL" ? 2 : 0, "sensor"]),
  };
  const map = document.getElementById("bytemap");
  const info = document.getElementById("bytemap-info");
  const legend = document.getElementById("bytemap-legend");
  function drawCluster(name) {
    map.innerHTML = "";
    legend.hidden = name !== "actuator";
    clusters[name].forEach(([field, type, meaning, group, part], index) => {
      const offset = index * 4;
      const cell = document.createElement("div");
      cell.className = `byte-cell g${group}`;
      cell.tabIndex = 0;
      cell.innerHTML = `<span>+${offset} · ${type}</span><b>${field}</b>`;
      const show = () => {
        map.querySelectorAll(".hot").forEach((c) => c.classList.remove("hot"));
        cell.classList.add("hot");
        info.innerHTML = `<b>${part}.${field}</b>: byte offset ${offset}, ${type} (4 bytes). ${meaning}.`;
      };
      cell.addEventListener("mouseenter", show);
      cell.addEventListener("focus", show);
      cell.addEventListener("click", show);
      map.appendChild(cell);
    });
  }
  document.querySelectorAll("#cluster .tab").forEach((tab) => tab.addEventListener("click", () => {
    document.querySelectorAll("#cluster .tab").forEach((t) => t.classList.toggle("active", t === tab));
    drawCluster(tab.dataset.cluster);
  }));
  drawCluster("actuator");

  // ---------------- Fault ID decoder ----------------
  const FAULTS = ["", "Engage timeout", "Disengage timeout", "Mid timeout", "Multiple feedbacks",
    "Feedback mismatch", "Position lost", "Max solenoid ON time", "Interlock trip"];
  const decodeIn = document.getElementById("decode-in");
  const decodeOut = document.getElementById("decode-out");
  const encodeId = document.getElementById("encode-id");
  const encodeN = document.getElementById("encode-n");
  const encodeOut = document.getElementById("encode-out");
  FAULTS.slice(1).forEach((name, i) => {
    const option = document.createElement("option");
    option.value = i + 1;
    option.textContent = `${i + 1} · ${name}`;
    encodeN.appendChild(option);
  });
  function decode() {
    const id = Math.floor(Number(decodeIn.value));
    if (!Number.isFinite(id) || id < 0) { decodeOut.textContent = "Enter a fault ID"; return; }
    if (id === 0) { decodeOut.textContent = "0 = no fault"; return; }
    const actuator = Math.floor((id - 1) / 8), n = ((id - 1) % 8) + 1;
    decodeOut.textContent = actuator > 255 ? "Outside 1–2048" : `Actuator ${actuator}: ${FAULTS[n]} (n = ${n})`;
  }
  function encode() {
    const id = Math.min(255, Math.max(0, Math.floor(Number(encodeId.value) || 0)));
    const n = Number(encodeN.value);
    encodeOut.textContent = `Fault ID = ${id} × 8 + ${n} = ${id * 8 + n}`;
  }
  decodeIn.addEventListener("input", decode);
  encodeId.addEventListener("input", encode);
  encodeN.addEventListener("change", encode);
  decode();
  encode();
})();
"""


def build():
    source = open(SOURCE, encoding="utf-8").read()
    body, toc = markdown_to_html(source, load_visuals())
    title_match = re.search(r"^# (.+)$", source, re.M)
    title = title_match.group(1) if title_match else "LVActuator Guide"
    toc_html = "".join(f'<a href="#{anchor}">{html.escape(text)}</a>' for anchor, text in toc
                       if anchor != "contents")
    content = f"""<header class="top" id="top">
  {"" if ARTIFACT else '<button class="theme-toggle" id="theme-toggle" type="button">Light / dark</button>'}
  <h1>{html.escape(title)}</h1>
  <p>DLL version 1.4.0 · API usage, LabVIEW integration and diagrams. Source: docs/LVActuator_Guide.md.</p>
</header>
<div class="layout">
  <nav class="toc" aria-label="Contents">{toc_html}</nav>
  <main>
{body}
  </main>
</div>
<script>{SCRIPT}</script>"""
    if ARTIFACT:
        page = f"""<title>LVActuator Integration Guide</title>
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
<title>LVActuator Integration Guide</title>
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
