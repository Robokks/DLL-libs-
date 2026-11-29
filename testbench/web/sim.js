// Shared helpers of the simulator pages: API calls to the DLL running in the test bench,
// the DLL info line, and a small time chart.
"use strict";
const $ = id => document.getElementById(id);
const css = name => getComputedStyle(document.documentElement).getPropertyValue(name).trim();
const esc = s => String(s ?? "").replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
async function get(name, query = "") { return (await fetch(`api/${name}${query ? "?" + query : ""}`)).json(); }
async function post(name, body) {
  return (await fetch(`api/${name}`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) })).json();
}
async function showDllInfo() {
  const i = await get("info");
  $("dll").textContent = i.library ? `${i.name}${i.version ? " v" + i.version : ""} · ${i.platform} · ${i.library}` : `DLL not found`;
}
// Time chart: series = [{key, color, label, step}] over the last `seconds` of samples.
function drawChart(canvas, samples, series, seconds, unit = "") {
  const g = canvas.getContext("2d"), W = canvas.width, H = canvas.height, L = 64, R = 12, T = 12, B = 26;
  g.clearRect(0, 0, W, H);
  if (!samples.length) return;
  const t1 = samples[samples.length - 1].t, t0 = t1 - seconds;
  const vals = samples.flatMap(s => series.map(x => s[x.key])).filter(v => v !== null && Number.isFinite(v));
  let lo = Math.min(0, ...vals), hi = Math.max(0, ...vals);
  if (hi - lo < 1e-9) { hi += 1; lo -= 1; }
  const pad = (hi - lo) * 0.08; lo -= pad; hi += pad;
  const X = t => L + (t - t0) / seconds * (W - L - R), Y = v => T + (hi - v) / (hi - lo) * (H - T - B);
  g.font = "12px ui-monospace, Consolas, monospace"; g.fillStyle = css("--muted"); g.strokeStyle = css("--grid"); g.lineWidth = 1;
  for (let k = 0; k <= 4; k++) {
    const v = lo + (hi - lo) * k / 4, y = Y(v);
    g.beginPath(); g.moveTo(L, y); g.lineTo(W - R, y); g.stroke();
    g.textAlign = "right"; g.fillText(v.toFixed(Math.abs(hi - lo) < 10 ? 2 : 0), L - 6, y + 4);
  }
  g.textAlign = "center";
  for (let s = Math.ceil(t0); s <= t1; s += Math.max(1, Math.round(seconds / 6))) g.fillText(`${s} s`, X(s), H - 8);
  for (const x of series) {
    g.strokeStyle = css(x.color); g.lineWidth = x.width || 2; g.setLineDash(x.dash || []); g.beginPath();
    let pen = false;
    for (const s of samples) {
      if (s.t < t0) continue;
      const v = s[x.key];
      if (v === null || !Number.isFinite(v)) { pen = false; continue; }
      const px = X(s.t), py = Y(v);
      pen ? g.lineTo(px, py) : g.moveTo(px, py); pen = true;
    }
    g.stroke(); g.setLineDash([]);
  }
}
