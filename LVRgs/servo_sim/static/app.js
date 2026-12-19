// RGS servo console: talks to the Python servo simulator / web server.
// Live state arrives as Server-Sent Events from /api/stream; actions go to /api/hmi and /api/sim.
"use strict";

const $ = id => document.getElementById(id);
const css = n => getComputedStyle(document.documentElement).getPropertyValue(n).trim();
const fmt = (v, d = 2) => (v === null || v === undefined || !Number.isFinite(v) ? "–" : v.toFixed(d));
let cfg = null, st = null, trail = [], target = null;
let path = { rows: [], steps: 0, live: false }, curStep = -1;  // planned path (rgs/path), kept after the move

async function post(url, body) {
  const r = await fetch(url, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok || j.ok === false) console.warn(url, j.error || r.status);
  return j;
}
const hmiSet = fields => post("/api/hmi", { set: fields });
const press = button => post("/api/hmi", { press: button });

// ------------------------------------------------------------ controls
// Gear 0 is a neutral; range 0 = N-L, 1 = N-H, 2 = default neutral N-D (no range button).
const NEUTRAL_NAMES = { 0: "N-L", 1: "N-H", 2: "N (default)" };
function gearLabel(gear, range) {
  if (gear === -99) return "unknown";
  if (gear === 0) return NEUTRAL_NAMES[range] || "N ?";
  return gear < 0 ? "R" + -gear : String(gear);
}
const RANGE_TEXT = { 0: "low", 1: "high", 2: "default" };
// Buttons: every gear of the table, ONE "N", and the range toggles Low / High (both may be off).
// N alone = default neutral N-D (range 2), N + Low = N-L (0), N + High = N-H (1). With a gear the
// toggles show the gear's table range and are locked, so the range sent matches the table.
function selectTarget(gear, range, name) {
  target = { gear, range, name };
  hmiSet({ target_gear: gear, target_range: range });
  renderTarget();
}
function buildGears() {
  const box = $("gears"); box.innerHTML = "";
  const add = (text, cls, onClick, data = {}) => {
    const b = document.createElement("button");
    b.type = "button"; b.textContent = text; b.className = cls;
    Object.assign(b.dataset, data); b.addEventListener("click", onClick); box.appendChild(b); return b;
  };
  for (const t of cfg.table.filter(t => !t.neutral))
    add(t.name, t.range ? "high" : "low", () => selectTarget(t.gear_id, t.range, t.name), { gear: t.gear_id });
  const hasDefault = cfg.table.some(t => t.name === "N-D");
  add("N", "neutral", () => { if (!target || target.gear !== 0) selectTarget(0, 2, NEUTRAL_NAMES[2]); }, { gear: 0 })
    .title = "Neutral: alone = default neutral N-D, with Low = N-L, with High = N-H";
  for (const [r, label] of [[0, "Low"], [1, "High"]])
    add(label, "range", () => {
      if (!target || target.gear !== 0) return;
      const range = target.range === r ? 2 : r;
      selectTarget(0, range, NEUTRAL_NAMES[range]);
    }, { toggle: r });
  $("ndHint").hidden = hasDefault;
}
function renderTarget() {
  const neutral = !!target && target.gear === 0;
  for (const b of $("gears").children) {
    if (b.dataset.toggle !== undefined) {
      const on = !!target && target.range === +b.dataset.toggle;
      b.classList.toggle("on", on); b.setAttribute("aria-pressed", String(on)); b.disabled = !neutral;
    } else b.classList.toggle("sel", !!target && +b.dataset.gear === target.gear);
  }
  $("target").textContent = target ? `${target.name} (gear ID ${target.gear}, range ${target.range})` : "–";
}
$("mode").addEventListener("click", e => {
  const m = e.target.dataset.m; if (m === undefined) return;
  for (const b of $("mode").children) b.classList.toggle("on", b === e.target);
  $("autoBox").hidden = m === "1"; $("manBox").hidden = m !== "1";
  hmiSet({ mode: +m });
});
document.querySelectorAll("[data-press]").forEach(b => b.addEventListener("click", async () => {
  if (b.dataset.press === "start" && !$("manBox").hidden) await hmiSet({ set_x: +$("setX").value, set_y: +$("setY").value, set_z: +$("setZ").value });
  press(b.dataset.press); b.classList.add("flash"); setTimeout(() => b.classList.remove("flash"), cfg ? cfg.pulse_ms : 300);
}));
$("lastRange").addEventListener("change", e => hmiSet({ last_range: +e.target.value }));
$("speed").addEventListener("input", e => { $("speedVal").textContent = e.target.value + " %"; });
$("speed").addEventListener("change", e => post("/api/sim", { speed_pct: +e.target.value }));
$("bBlock").addEventListener("click", () => post("/api/sim", { block_cycles: Math.max(0, +$("blockN").value) }));
$("bUnblock").addEventListener("click", () => post("/api/sim", { block_cycles: 0 }));
$("bReset").addEventListener("click", () => { trail = []; post("/api/sim", { reset: true, start: [+$("stX").value, +$("stY").value, +$("stZ").value] }); });
$("clearTrail").addEventListener("click", () => { trail = []; });

// ------------------------------------------------------------ status rendering
function kv(rows) {
  return rows.map(([k, v, small]) => `<div class="kv"><span>${k}</span><b>${v}${small ? `<small>${esc(small)}</small>` : ""}</b></div>`).join("");
}
function esc(s) { return String(s).replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]); }
function badge(id, text, cls) { const b = $(id); b.textContent = text; b.className = "badge " + (cls || ""); }

function render() {
  if (!st) return;
  const link = st.link || {}, s = link.status, sim = st.sim;
  badge("cDs", st.ds_connected && link.connected ? "DataSocket connected" : "DataSocket down", st.ds_connected && link.connected ? "good" : "bad");
  badge("cHmi", link.hmi_ok ? "HMI writer ok" : "HMI writer: " + (link.error || "not open"), link.hmi_ok ? "good" : "warn");
  badge("cLv", link.labview_alive ? `LabVIEW alive ${fmt(link.status_age_ms, 0)} ms · ${fmt(link.status_rate, 0)}/s` : (link.status_count ? `LabVIEW silent ${fmt(link.status_age_ms / 1000, 1)} s` : "LabVIEW: no status yet"), link.labview_alive ? "good" : "bad");
  const cmdAlive = sim.cmd_age_ms !== null && sim.cmd_age_ms < 500;
  badge("cSim", `Sim ${sim.sync} ${fmt(sim.step_ms_avg, 1)} ms/step · cmd ${cmdAlive ? fmt(sim.cmd_age_ms, 0) + " ms" : "stale"}`, cmdAlive ? "good" : "warn");
  $("pulseHint").textContent = `Buttons hold 1 for ${link.pulse_ms || 300} ms, then 0 (the DLL detects the edge).`;
  $("blocked").textContent = sim.blocked;
  if (document.activeElement !== $("speed")) { $("speed").value = Math.round(sim.speed_pct); $("speedVal").textContent = Math.round(sim.speed_pct) + " %"; }

  if (s) {
    const fault = s.fault_code !== 0, cls = fault ? "bad" : s.busy ? "warn" : s.homed ? "good" : "idle";
    $("statePill").textContent = s.state_text; $("statePill").className = "pill " + cls;
    $("gearBig").textContent = `Gear ${gearLabel(s.current_gear, s.current_range)} · ${RANGE_TEXT[s.current_range] || "?"} range`;
    $("locText").textContent = `${s.location}: ${s.location_text || ""}`;
    const flag = (n, on, c = "good") => `<span class="pill ${on ? c : "idle"}">${n}</span>`;
    $("flags").innerHTML = flag("busy", s.busy, "warn") + flag("in position", s.in_position) + flag("done", s.done) + flag("home done", s.home_done) + flag("homed", s.homed) + flag("fault", fault, "bad");
    $("kvStatus").innerHTML = kv([
      ["Phase", `${s.phase} ${s.phase_text}`], ["Step", `${s.step} / ${s.step_count} · row ${s.position_index}`],
      ["Fault", s.fault_code, s.fault_text], ["Interlock", s.interlock, s.interlock_text],
      ["Location", `${s.location} · ${fmt(s.location_time_ms / 1000, 1)} s`, s.location_text], ["Last event", s.last_event, s.event_text],
      ["Retries (shift / total)", `${s.retry_count} / ${s.total_retries}`],
    ]);
    for (const b of $("gears").children) b.classList.toggle("cur", b.dataset.gear !== undefined && +b.dataset.gear === s.current_gear);
  } else {
    $("statePill").textContent = "no status"; $("statePill").className = "pill idle";
    $("kvStatus").innerHTML = kv([["LabVIEW", "no status received on " + (cfg ? cfg.items.status : "")]]);
  }
  const ax = ["X", "Y", "Z"];
  const av = sim.act_vel || [null, null, null];
  $("axes").innerHTML = ax.map((n, a) => `<tr><th>${n}</th><td>${fmt(sim.cmd.pos[a])}</td><td class="em">${fmt(sim.pos[a])}</td><td>${fmt(sim.cmd.vel[a], 1)}</td><td class="em">${fmt(av[a], 1)}</td><td class="${sim.stalled ? "stall" : ""}">${fmt(sim.torque[a], 0)}</td><td>${fmt(sim.cmd.tlim[a], 0)}</td></tr>`).join("");
  renderPath(link.path, s);
  $("kvSim").innerHTML = kv([
    ["Drives", sim.stalled ? "STALLED (blocked engage)" : "following"], ["Command phase", sim.cmd.phase],
    ["Sim time", fmt(sim.sim_time_ms / 1000, 2) + " s"], ["Commands received", sim.cmd_count],
    ["Step size avg / max", `${fmt(sim.step_ms_avg, 2)} / ${fmt(sim.step_ms_max, 2)} ms`],
  ]);
  const p = sim.pos, last = trail[trail.length - 1];
  if (!last || Math.hypot(p[0] - last[0], p[1] - last[1], p[2] - last[2]) > 0.5) { trail.push([...p]); if (trail.length > 1500) trail.shift(); }
  drawAll();
}

// ------------------------------------------------------------ planned path
// Rows come formatted from the server (rgs_info.path_table_rows). The last non-empty path stays
// until a different one arrives; the current step (RgsOutputs[1]) is highlighted while it runs.
function renderPath(p, s) {
  if (p) path = p;
  curStep = path.live && s && s.busy ? s.step : -1;
  const n = path.steps;
  badge("pathInfo", n ? `${n} STEP${n === 1 ? "" : "S"}${path.live ? "" : " · LAST"}` : "IDLE", n && path.live ? "good" : "");
  $("pathRows").innerHTML = path.rows.map(r => `<tr class="${r.i === curStep ? "cur" : ""}"><td>${r.label}</td><td>${esc(r.phase)}</td><td>${esc(r.position)}</td><td>${r.x}</td><td>${r.y}</td><td>${r.z}</td></tr>`).join("");
  $("path").classList.toggle("stale", !!n && !path.live);
  $("pathHint").hidden = !!n;
  if (!n) $("pathHint").textContent = p && p.count ? "Idle: no move planned." : `No path received yet (item ${cfg && cfg.items.path ? cfg.items.path : "rgs/path"}, written by the RGS host every 10th cycle).`;
}
function drawPath(g, P, dot) {
  const pts = path.rows.map(r => r.xyz);
  if (pts.length < 2) return;
  g.strokeStyle = css("--path"); g.lineWidth = 3; g.globalAlpha = path.live ? 1 : 0.45; g.beginPath();
  pts.forEach((p, i) => { const q = P(p); i ? g.lineTo(q[0], q[1]) : g.moveTo(q[0], q[1]); }); g.stroke();
  pts.forEach((p, i) => { const q = P(p), cur = i === curStep; g.fillStyle = cur ? css("--target") : css("--path"); g.beginPath(); g.arc(q[0], q[1], cur ? dot + 2 : dot, 0, 7); g.fill(); });
  g.globalAlpha = 1;
}

// ------------------------------------------------------------ views
const VIEWS = { iso: [-0.7, 0.55], top: [0, Math.PI / 2], front: [0, 0], side: [-Math.PI / 2, 0] };
const view = { yaw: VIEWS.iso[0], pitch: VIEWS.iso[1], zoom: 1 };
function colorOf(t) { return t.neutral ? css("--neutral") : t.range ? css("--high") : css("--low"); }
function sizeCanvas(cv) {
  const dpr = window.devicePixelRatio || 1, W = cv.clientWidth, H = cv.clientHeight;
  if (cv.width !== Math.round(W * dpr) || cv.height !== Math.round(H * dpr)) { cv.width = Math.round(W * dpr); cv.height = Math.round(H * dpr); }
  const g = cv.getContext("2d"); g.setTransform(dpr, 0, 0, dpr, 0, 0); g.clearRect(0, 0, W, H); return [g, W, H];
}
function scenePoints() {
  const pts = cfg.table.flatMap(t => [[t.x, t.y, t.z], [t.x, t.y, 0]]);
  if (st) { pts.push(st.sim.pos, st.sim.cmd.pos); }
  for (const r of path.rows) pts.push(r.xyz);
  return pts;
}
function rot([x, y, z]) {
  const h = -z, cy = Math.cos(view.yaw), sy = Math.sin(view.yaw), cp = Math.cos(view.pitch), sp = Math.sin(view.pitch);
  const u = x * cy - y * sy, d = x * sy + y * cy;
  return [u, h * cp + d * sp];
}
function draw3d() {
  const [g, W, H] = sizeCanvas($("c3d"));
  const pts = scenePoints().map(rot), us = pts.map(p => p[0]), vs = pts.map(p => p[1]);
  const spanU = Math.max(1, Math.max(...us) - Math.min(...us)), spanV = Math.max(1, Math.max(...vs) - Math.min(...vs));
  const k = Math.min((W - 100) / spanU, (H - 70) / spanV) * view.zoom;
  const cu = (Math.max(...us) + Math.min(...us)) / 2, cvv = (Math.max(...vs) + Math.min(...vs)) / 2;
  const P = pt => { const [u, v] = rot(pt); return [W / 2 + (u - cu) * k, H / 2 - (v - cvv) * k]; };
  const line = (a, b, c, w = 1, dash = []) => { const p = P(a), q = P(b); g.strokeStyle = c; g.lineWidth = w; g.setLineDash(dash); g.beginPath(); g.moveTo(p[0], p[1]); g.lineTo(q[0], q[1]); g.stroke(); g.setLineDash([]); };
  const xs = cfg.table.map(t => t.x), ys = cfg.table.map(t => t.y), zf = Math.max(...cfg.table.map(t => t.z));
  const step = 50, x0 = Math.floor((Math.min(...xs) - 30) / step) * step, x1 = Math.ceil((Math.max(...xs) + 30) / step) * step;
  const y0 = Math.floor((Math.min(...ys) - 30) / step) * step, y1 = Math.ceil((Math.max(...ys) + 30) / step) * step;
  for (let x = x0; x <= x1; x += step) line([x, y0, zf], [x, y1, zf], css("--grid"));
  for (let y = y0; y <= y1; y += step) line([x0, y, zf], [x1, y, zf], css("--grid"));
  g.font = "11px " + css("--font-num"); g.fillStyle = css("--muted");
  for (let x = x0; x <= x1; x += step * 2) { const p = P([x, y0, zf]); g.fillText(x, p[0] - 8, p[1] + 14); }
  for (let y = y0; y <= y1; y += step * 2) { const p = P([x1, y, zf]); g.fillText(y, p[0] + 6, p[1] + 4); }
  const o = [x0, y0, zf];
  [["X", [100, 0, 0], "--target"], ["Y", [0, 100, 0], "--low"], ["Z", [0, 0, -100], "--accent"]].forEach(([n, d, c]) => {
    const e = [o[0] + d[0], o[1] + d[1], o[2] + d[2]]; line(o, e, css(c), 2.5); const p = P(e); g.fillStyle = css(c); g.font = "600 12px " + css("--font-num"); g.fillText(n, p[0] + 4, p[1]);
  });
  for (const t of cfg.table) {
    line([t.x, t.y, 0], [t.x, t.y, t.z], css("--grid"), 1, [3, 3]);
    const p = P([t.x, t.y, t.z]); g.fillStyle = colorOf(t); g.beginPath(); g.arc(p[0], p[1], t.neutral ? 6 : 7, 0, 7); g.fill();
    g.fillStyle = css("--muted"); g.font = "12px " + css("--font-num"); g.fillText(t.name, p[0] + 9, p[1] - 6);
  }
  g.globalAlpha = 0.55; for (let i = 1; i < trail.length; i++) line(trail[i - 1], trail[i], css("--muted"), 1.5); g.globalAlpha = 1;
  drawPath(g, P, 3.5);
  if (!st) return;
  const a = st.sim.pos, c = st.sim.cmd.pos;
  line([a[0], a[1], Math.min(0, a[2]) - 40], a, css("--actual"), 4);
  line(a, [a[0], a[1], zf], css("--actual"), 1, [2, 4]);
  line(a, c, css("--target"), 1.5, [5, 4]);
  const h = P(a); g.fillStyle = st.sim.stalled ? css("--bad") : css("--actual"); g.beginPath(); g.arc(h[0], h[1], 7, 0, 7); g.fill();
  const q = P(c); g.strokeStyle = css("--target"); g.lineWidth = 2.5; g.beginPath(); g.arc(q[0], q[1], 10, 0, 7); g.stroke();
}
function draw2d(id, ia, ib, flipB, labelA, labelB) {
  const [g, W, H] = sizeCanvas($(id));
  const pts = scenePoints(), as = pts.map(p => p[ia]), bs = pts.map(p => p[ib]);
  const minA = Math.min(...as) - 20, maxA = Math.max(...as) + 20, minB = Math.min(...bs) - 20, maxB = Math.max(...bs) + 20;
  const k = Math.min((W - 50) / (maxA - minA), (H - 40) / (maxB - minB));
  const X = v => 30 + (v - minA) * k + ((W - 50) - (maxA - minA) * k) / 2;
  const Y = v => flipB ? 15 + (v - minB) * k + ((H - 40) - (maxB - minB) * k) / 2 : H - 25 - (v - minB) * k - ((H - 40) - (maxB - minB) * k) / 2;
  const P = p => [X(p[ia]), Y(p[ib])];
  g.font = "11px " + css("--font-num"); g.fillStyle = css("--muted"); g.fillText(labelA + " →", W - 50, H - 6); g.fillText(labelB + (flipB ? " ↓" : " ↑"), 4, 12);
  for (const t of cfg.table) {
    const p = P([t.x, t.y, t.z]); g.fillStyle = colorOf(t); g.beginPath(); g.arc(p[0], p[1], t.neutral ? 6 : 8, 0, 7); g.fill();
    g.fillStyle = css("--muted"); g.fillText(t.name, p[0] + 9, p[1] - 7);
  }
  g.strokeStyle = css("--muted"); g.globalAlpha = 0.6; g.lineWidth = 1.5; g.beginPath();
  trail.forEach((p, i) => { const q = P(p); i ? g.lineTo(q[0], q[1]) : g.moveTo(q[0], q[1]); }); g.stroke(); g.globalAlpha = 1;
  drawPath(g, P, 3.5);
  if (!st) return;
  const c = P(st.sim.cmd.pos); g.strokeStyle = css("--target"); g.lineWidth = 2.5; g.beginPath(); g.arc(c[0], c[1], 9, 0, 7); g.stroke();
  const a = P(st.sim.pos); g.fillStyle = st.sim.stalled ? css("--bad") : css("--actual"); g.beginPath(); g.arc(a[0], a[1], 5, 0, 7); g.fill();
}
function drawAll() {
  if (!cfg) return;
  draw3d(); draw2d("cxy", 0, 1, false, "X", "Y"); draw2d("cyz", 1, 2, true, "Y", "Z");
}
$("views").addEventListener("click", e => {
  const v = e.target.dataset.v; if (!v) return;
  [view.yaw, view.pitch] = VIEWS[v]; view.zoom = 1;
  for (const b of $("views").children) b.classList.toggle("on", b === e.target); drawAll();
});
(function dragRotate() {
  const cv = $("c3d"); let drag = null;
  cv.addEventListener("pointerdown", e => { drag = [e.clientX, e.clientY]; cv.setPointerCapture(e.pointerId); });
  cv.addEventListener("pointermove", e => {
    if (!drag) return; view.yaw += (e.clientX - drag[0]) * 0.01; view.pitch = Math.max(-1.5, Math.min(1.57, view.pitch + (e.clientY - drag[1]) * 0.01));
    drag = [e.clientX, e.clientY]; for (const b of $("views").children) b.classList.remove("on"); drawAll();
  });
  cv.addEventListener("pointerup", () => { drag = null; });
  cv.addEventListener("wheel", e => { e.preventDefault(); view.zoom = Math.max(0.3, Math.min(6, view.zoom * (e.deltaY < 0 ? 1.1 : 0.9))); drawAll(); }, { passive: false });
})();
window.addEventListener("resize", drawAll);

// ------------------------------------------------------------ start
async function init() {
  cfg = await (await fetch("/api/config")).json();
  buildGears(); renderTarget();
  [$("stX").value, $("stY").value, $("stZ").value] = cfg.start;
  const first = await (await fetch("/api/state")).json();
  st = first;
  if (first.link) {
    const h = first.link.hmi; $("lastRange").value = String(h.last_range);
    if (h.target_gear === 0 && h.target_range !== 0) { target = { gear: 0, range: h.target_range, name: NEUTRAL_NAMES[h.target_range] || "N" }; renderTarget(); }
    else {
      const t = cfg.table.find(t => !t.neutral && t.gear_id === h.target_gear);
      if (t) { target = { gear: t.gear_id, range: t.range, name: t.name }; renderTarget(); }
    }
    if (h.mode === 1) $("mode").children[1].click();
  }
  trail = (first.sim.trail || []).slice();
  render();
  const es = new EventSource("/api/stream");
  es.onmessage = ev => { st = JSON.parse(ev.data); render(); };
  es.onerror = () => { badge("cDs", "web link lost: retrying", "bad"); };
}
init();
