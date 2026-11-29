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


if __name__ == "__main__":
    rigcalc()
