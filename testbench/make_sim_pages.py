"""Builds the test bench simulator pages for RigCalc and RGS from their standalone
simulator templates, replacing the WebAssembly calls with calls to the real DLL in the
test bench (see sims/rigcalc.py, sims/rgs.py). Run after changing a template:
    python testbench/make_sim_pages.py
"""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)


def replace(text, old, new, count=1):
    assert text.count(old) == count, f"pattern found {text.count(old)}x, expected {count}: {old[:80]!r}"
    return text.replace(old, new)


def rigcalc():
    s = open(os.path.join(ROOT, "LVRigCalc", "simulator", "simulator_template.html"), encoding="utf-8").read()
    start = s.index("// ---------------------------------------------------------------- WebAssembly DLL")
    end = s.index("// ---------------------------------------------------------------- state")
    s = s[:start] + r'''// ---------------------------------------------------------------- real DLL in the test bench
// Every calculation is done by the LVRigCalc DLL loaded in the test bench (ctypes), not in the page.
const toJson = v => (Number.isFinite(v) ? v : String(v));          // NaN / Infinity as text
const fromJson = v => (v === null ? NaN : v);
async function api(name, body) {
  const r = await fetch(`api/${name}`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
  return r.json();
}
async function loadDll() {
  const i = await (await fetch("api/info")).json();
  if (!i.library) throw new Error("LVRigCalc DLL not found by the test bench");
  const badge = document.getElementById("version");
  badge.textContent = `${i.name} v${i.version} · ${i.platform} · real DLL`;
  badge.title = i.library;
}

function writeConfig(st) {
  const c = new Float64Array(CONFIG_DBL);
  const head = [st.rig, st.pto && ptoAllowed(st.rig) ? 1 : 0, st.gears.length];
  c.set(head, 0); c.set(st.gears.slice(0, 12), 3);
  c.set([st.ds, st.expF, st.expR, st.expP, st.tol, st.minN, st.minP, st.avg, st.midMeas ? 1 : 0,
         st.b2b1, st.agbRear, st.splitTol, st.gears2.length], 15);
  c.set(st.gears2.slice(0, 12), 28);
  st.shafts.forEach((s, i) => {
    const o = 40 + i * 29;
    c.set([s.src, s.tsign, s.ssign, s.sgb.length], o);
    s.sgb.forEach((r, g) => { c[o + 4 + g] = r; c[o + 12 + g] = s.effM; c[o + 20 + g] = s.effU; });
    for (let g = s.sgb.length; g < 8; g++) { c[o + 12 + g] = 1; c[o + 20 + g] = 1; }
    c[o + 28] = s.fric;
  });
  return Array.from(c, toJson);
}

/** Configures (when needed) and executes one cycle in the DLL. Returns the DLL outputs. */
async function calculate(st, configure = true, inputs = null) {
  const values = inputs || st.shafts;
  const out = await api("execute", {
    configure, config: configure ? writeConfig(st) : null, diff_lock: st.diffLock ? 1 : 0,
    speed: values.map(s => toJson(s.speed)), torque: values.map(s => toJson(s.torque)),
    sgb: st.shafts.map(s => toJson(s.sgbGear)) });
  if (out.code !== 0) return out;
  const r = {};
  RESULT_FIELDS.forEach((name, i) => { r[name] = fromJson(out.raw[i]); });
  return { code: 0, r, tq: out.tq.map(fromJson), n: out.n.map(fromJson), p: out.p.map(fromJson), src: out.src, sgbUsed: out.sgbUsed };
}

''' + s[end:]
    s = replace(s, "function recalc() { cycle = 1; renderResults(calculate(state, true), cycle); }",
                "async function recalc() { cycle = 1; renderResults(await calculate(state, true), cycle); }")
    s = replace(s, 'document.getElementById("live").addEventListener("click", e => {',
                'document.getElementById("live").addEventListener("click", async e => {')
    s = replace(s, "  const first = calculate(state, true); cycle = 1; renderResults(first, cycle);",
                "  const first = await calculate(state, true); cycle = 1; renderResults(first, cycle);")
    s = replace(s, """  timer = setInterval(() => {
    const inputs = state.shafts.map(s => ({ speed: s.speed * (1 + noise()), torque: s.torque * (1 + noise()) }));
    cycle += 1; renderResults(calculate(state, false, inputs), cycle);""", """  let busy = false;
  timer = setInterval(async () => {
    if (busy) return; busy = true;
    const inputs = state.shafts.map(s => ({ speed: s.speed * (1 + noise()), torque: s.torque * (1 + noise()) }));
    cycle += 1; renderResults(await calculate(state, false, inputs), cycle); busy = false;""")
    s = replace(s, "function runScenario(sc) {", "async function runScenario(sc) {")
    s = replace(s, """    writeConfig(st); f64(P.config, 2)[1] = 1;
    const code = dll.LRC_Configure(0, P.config);""", """    const config = writeConfig(st); config[1] = 1;
    const { code } = await api("configure_raw", { config });""")
    s = replace(s, "  const out = calculate(st, true);\n  return sc.checks", "  const out = await calculate(st, true);\n  return sc.checks")
    s = replace(s, """function runSuite() {
  if (timer) document.getElementById("live").click();
  const results = SUITE.map(runScenario);
  renderSuite(results);
  recalc(); // restore the simulator's own configuration in the DLL""", """async function runSuite() {
  if (timer) document.getElementById("live").click();
  const results = [];
  for (const sc of SUITE) results.push(await runScenario(sc));
  renderSuite(results);
  await recalc(); // restore the simulator's own configuration in the DLL""")
    s = replace(s, "The WebAssembly module did not load", "The DLL could not be reached")
    s = replace(s, "  generate(state, cond); renderSetup(); recalc(); runSuite();",
                "  generate(state, cond); renderSetup(); await recalc(); await runSuite();")
    s = replace(s, "The page runs the real LVRigCalc code, compiled to WebAssembly from the same Rust source as the DLL.",
                "Every calculation is done by the real LVRigCalc DLL loaded in the test bench (not in this page).")
    assert "WASM" not in s and "dll." not in s, "WebAssembly code left in the page"
    open(os.path.join(HERE, "web", "sim_rigcalc.html"), "w", encoding="utf-8").write(s)
    print("web/sim_rigcalc.html")


def rgs():
    s = open(os.path.join(ROOT, "LVRgs", "simulator", "rgs_template.html"), encoding="utf-8").read()
    start = s.index("// ------------------------------------------------------------ WebAssembly DLL")
    end = s.index("// ------------------------------------------------------------ 2D gate view")
    s = s[:start] + r'''// ------------------------------------------------------------ real DLL in the test bench
// The 10 ms loop, the robot model and every DLL call (RGS_Configure / Execute / GetPath /
// GetTrace / Get*Text) run in the test bench; this page sends inputs and draws the result.
async function api(name, body) {
  const r = body === undefined ? await fetch(`api/${name}`)
    : await fetch(`api/${name}`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
  return r.json();
}
async function load() {
  const i = await api("info");
  if (!i.library) throw new Error("LVRgs DLL not found by the test bench");
  const badge = document.getElementById("version");
  badge.textContent = `${i.name} v${i.version} · ${i.platform} · real DLL`; badge.title = i.library;
}
let texts = {};
const text = (fn, id) => texts[fn + id] ?? "";

// ------------------------------------------------------------ configuration
let table; // [{enabled, high, x, y, z, curve, engage}] x16
async function configure() {
  const p = PRESETS[preset];
  table = Array.from({ length: 16 }, (_, r) => p.rows[r] ? { ...p.rows[r] } : { enabled: 0, high: 0, x: 0, y: 0, z: 0, curve: [], engage: 0 });
  const c = new Float64Array(CFG);
  c[0] = p.shiftY;
  table.forEach((t, r) => {
    const o = 1 + r * ROW;
    c.set([t.enabled, t.high, t.x, t.y, t.z, t.curve.length], o);
    t.curve.forEach(([x, y], i) => { c[o + 6 + 2 * i] = x; c[o + 7 + 2 * i] = y; });
    c[o + 14] = t.engage;
  });
  c[241] = p.neutralCurve.length; p.neutralCurve.forEach(([x, y], i) => { c[242 + 2 * i] = x; c[243 + 2 * i] = y; });
  const s = SETTINGS;
  c.set([s.dis, s.sel, s.eng, ...s.vmax, s.timeout, s.manual, -250, -250, -10, 250, 250, 60], 250);
  for (let i = 0; i < 15; i++) c[264 + i] = s.tq;
  c.set([s.filter, 0, s.retries, s.delay, s.retryPct, 0, 1, 0, 0, s.homeSpeed], 279);
  const n = table[14];
  const r = await api("configure", { config: Array.from(c), start: [n.x + 7, n.y + 5, 0] }); // unknown start position
  if (r.code !== 0) throw new Error(r.error || "RGS_Configure returned " + r.code);
  document.getElementById("axes2d").textContent = p.shiftY ? "shift = Y · select = X" : "shift = X · select = Y";
  renderGears();
}

// ------------------------------------------------------------ state from the test bench
let cycle = 0, robot = { pos: [0, 0, 0], trail: [] }, out = new Array(OUT).fill(0), path = [], target = 15, traceRows = [], traceCount = 0;
let manual = 0, stopHeld = false;
async function poll() {
  const s = await api("inputs", {
    mode: manual, target_gear: GEAR_ID(target), target_range: table[target].high,
    set: ["setX", "setY", "setZ"].map(id => +document.getElementById(id).value), stop: stopHeld ? 1 : 0,
    last_range: +document.getElementById("lastRange").value,
    drive_speed: +document.getElementById("driveSpeed").value, sim_speed: +document.getElementById("simSpeed").value });
  if (s.error) document.getElementById("version").textContent = s.error;
  out = s.out.map(v => (v === null ? NaN : v)); robot.pos = s.robot; robot.trail = s.trail; path = s.path;
  texts = s.texts; cycle = s.cycle; traceRows = s.trace; traceCount = s.trace_count;
  for (const t of s.trace) { texts["RGS_GetLocationText" + t.loc] = t.loc_text; texts["RGS_GetEventText" + t.ev] = t.ev_text; }
}

''' + s[end:]
    trace_start = s.index("  // Trace\n  dll.RGS_GetTrace(")
    trace_end = s.index("  }\n}\n", trace_start) + len("  }\n")
    s = s[:trace_start] + r'''  // Trace (from the DLL ring buffer via the test bench)
  const key = traceCount + ":" + (traceRows[0] ? traceRows[0].ms + "," + traceRows[0].ev : "");
  if (key !== lastTrace) {
    lastTrace = key;
    document.getElementById("trace").innerHTML = `<thead><tr><th class="n">Time</th><th class="n">Loc</th><th>Location</th><th>Event</th><th class="n">Value</th></tr></thead><tbody>${traceRows.map(t =>
      `<tr><td class="n">${(t.ms / 1000).toFixed(2)} s</td><td class="n">${String(t.loc).padStart(4, "0")}</td><td>${esc(t.loc_text)}</td><td>${esc(t.ev_text)}</td><td class="n">${t.value}</td></tr>`).join("")}</tbody>`;
  }
''' + s[trace_end:]
    s = replace(s, 'for (const k of ["start", "home", "ack", "reset"]) document.getElementById(k).addEventListener("click", () => { pulses[k] = 3; });',
                'for (const k of ["start", "home", "ack", "reset"]) document.getElementById(k).addEventListener("click", () => api("pulse", { name: k }));')
    s = replace(s, 'document.getElementById("block").addEventListener("click", () => { robot.blockMs = 20000; });',
                'document.getElementById("block").addEventListener("click", () => api("block", {}));')
    s = replace(s, 'document.getElementById("spike").addEventListener("click", () => { robot.spikeMs = 300; });',
                'document.getElementById("spike").addEventListener("click", () => api("spike", {}));')
    s = replace(s, 'document.getElementById("nudge").addEventListener("click", () => { robot.pos[0] += 9; robot.pos[1] -= 7; });',
                'document.getElementById("nudge").addEventListener("click", () => api("nudge", {}));')
    start = s.index("// ------------------------------------------------------------ start")
    end = s.index("</script>", start)
    s = s[:start] + r'''// ------------------------------------------------------------ start
function frame() { draw2d(); draw3d(); renderPanels(); requestAnimationFrame(frame); }
(async () => {
  try { await load(); await configure(); await poll(); }
  catch (e) { document.getElementById("version").textContent = "DLL not reachable: " + e.message; return; }
  (async function loop() { try { await poll(); } catch (e) { /* test bench stopped */ } setTimeout(loop, 50); })();
  requestAnimationFrame(frame);
})();
''' + s[end:]
    s = replace(s, "The real LVRgs block (compiled to WebAssembly from the DLL source) drives a simulated 3-axis robot.",
                "The real LVRgs DLL, running in the test bench every 10 ms, drives a simulated 3-axis robot.")
    if "const esc" not in s:
        s = s.replace("const fmt = (v, d = 1)", 'const esc = s => String(s ?? "").replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", \'"\': "&quot;" })[c]);\nconst fmt = (v, d = 1)', 1)
    assert "WASM" not in s and "dll." not in s, "WebAssembly code left in the page"
    open(os.path.join(HERE, "web", "sim_rgs.html"), "w", encoding="utf-8").write(s)
    print("web/sim_rgs.html")


if __name__ == "__main__":
    rigcalc()
    rgs()
