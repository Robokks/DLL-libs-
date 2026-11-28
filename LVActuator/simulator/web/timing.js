/*
 * Timing diagram renderer (SVG), shared by the live dashboard and the report.
 *
 * rows: [[time_ms, command, engage, disengage, fb_dis, fb_eng, fb_mid,
 *         task_over, fault_id, stroke, sensor_fault], ...]   (see simulator.py SIGNALS)
 */
(function () {
  "use strict";

  const COLUMN = { time: 0, command: 1, engage: 2, disengage: 3, fbDis: 4, fbEng: 5,
                   fbMid: 6, taskOver: 7, fault: 8, stroke: 9, sensorFault: 10 };
  const SENSOR_FAULT_TEXT = { 1: "Out of range", 2: "No movement", 3: "Disagreement" };
  const COMMAND_TEXT = { "-1": "No activity", "0": "Disengage", "1": "Engage", "2": "Mid" };

  const LEFT = 132, RIGHT = 12, TOP = 8, LANE = 26, DIGITAL_HIGH = 15, ANALOG = 70;

  function escapeText(text) {
    return String(text).replace(/[&<>]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" })[c]);
  }

  /** Step path for a 0/1 signal. */
  function digitalPath(rows, column, x, baseY) {
    let d = "", previous = null;
    for (const row of rows) {
      const y = baseY - (row[column] ? DIGITAL_HIGH : 0);
      const px = x(row[COLUMN.time]).toFixed(1);
      if (previous === null) d += `M${px},${y}`;
      else if (y !== previous) d += `H${px}V${y}`;
      previous = y;
    }
    return d + `H${x(rows[rows.length - 1][COLUMN.time]).toFixed(1)}`;
  }

  /** Segments where `column` keeps the same value: [{start, end, value}]. */
  function segments(rows, column) {
    const result = [];
    for (const row of rows) {
      const last = result[result.length - 1];
      if (last && last.value === row[column]) last.end = row[COLUMN.time];
      else result.push({ start: row[COLUMN.time], end: row[COLUMN.time], value: row[column] });
    }
    return result;
  }

  /**
   * Draws the diagram into `container`.
   * options: { showMid: bool, showSensor: bool, windowMs: number|null (last N ms only) }
   */
  function drawTiming(container, allRows, options) {
    options = options || {};
    let rows = allRows;
    if (!rows || rows.length < 2) {
      container.innerHTML = '<p class="timing-empty">No data yet</p>';
      return;
    }
    const tEnd = rows[rows.length - 1][COLUMN.time];
    const tStart = options.windowMs ? Math.max(rows[0][COLUMN.time], tEnd - options.windowMs)
                                    : rows[0][COLUMN.time];
    if (options.windowMs) rows = rows.filter((r) => r[COLUMN.time] >= tStart);

    const lanes = [
      { label: "Engage solenoid", column: COLUMN.engage, cls: "sig-out" },
      { label: "Disengage solenoid", column: COLUMN.disengage, cls: "sig-out" },
      { label: "FB disengaged", column: COLUMN.fbDis, cls: "sig-in" },
      { label: "FB engaged", column: COLUMN.fbEng, cls: "sig-in" },
    ];
    if (options.showMid) lanes.push({ label: "FB mid", column: COLUMN.fbMid, cls: "sig-in" });
    lanes.push({ label: "Task Over", column: COLUMN.taskOver, cls: "sig-done" });

    const width = Math.max(320, container.clientWidth || 800);
    const plotWidth = width - LEFT - RIGHT;
    const span = Math.max(1, tEnd - tStart);
    const x = (t) => LEFT + ((t - tStart) / span) * plotWidth;

    const commandY = TOP;
    const laneTop = commandY + LANE + 6;
    const faultY = laneTop + lanes.length * LANE;
    const sensorFaultY = faultY + LANE;
    const analogTop = (options.showSensor ? sensorFaultY + LANE : sensorFaultY) + 8;
    const axisY = analogTop + ANALOG + 6;
    const height = axisY + 22;

    const parts = [];
    parts.push(`<svg class="timing" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" role="img" aria-label="Timing diagram">`);

    // Command band
    parts.push(`<text class="lane-label" x="${LEFT - 8}" y="${commandY + 15}">Command</text>`);
    for (const seg of segments(rows, COLUMN.command)) {
      const x1 = x(seg.start), x2 = Math.max(x(seg.end), x1 + 1);
      parts.push(`<rect class="cmd cmd${seg.value}" x="${x1}" y="${commandY}" width="${x2 - x1}" height="${LANE - 6}" rx="3"/>`);
      if (x2 - x1 > 54) {
        parts.push(`<text class="cmd-text" x="${x1 + 6}" y="${commandY + 14}">${COMMAND_TEXT[seg.value]}</text>`);
      }
    }

    // Digital lanes
    lanes.forEach((lane, index) => {
      const baseY = laneTop + index * LANE + LANE - 6;
      parts.push(`<text class="lane-label" x="${LEFT - 8}" y="${baseY - 3}">${lane.label}</text>`);
      parts.push(`<line class="lane-base" x1="${LEFT}" x2="${width - RIGHT}" y1="${baseY}" y2="${baseY}"/>`);
      parts.push(`<path class="${lane.cls}" d="${digitalPath(rows, lane.column, x, baseY)}"/>`);
    });

    // Fault band
    parts.push(`<text class="lane-label" x="${LEFT - 8}" y="${faultY + 15}">Fault ID</text>`);
    for (const seg of segments(rows, COLUMN.fault)) {
      if (!seg.value) continue;
      const x1 = x(seg.start), x2 = Math.max(x(seg.end), x1 + 2);
      parts.push(`<rect class="fault-band" x="${x1}" y="${faultY}" width="${x2 - x1}" height="${LANE - 6}" rx="3"/>`);
      parts.push(`<text class="fault-text" x="${x1 + 5}" y="${faultY + 14}">${escapeText(seg.value)}</text>`);
    }

    // Sensor fault band
    if (options.showSensor) {
      parts.push(`<text class="lane-label" x="${LEFT - 8}" y="${sensorFaultY + 15}">Sensor fault</text>`);
      for (const seg of segments(rows, COLUMN.sensorFault)) {
        if (!seg.value) continue;
        const x1 = x(seg.start), x2 = Math.max(x(seg.end), x1 + 2);
        parts.push(`<rect class="fault-band" x="${x1}" y="${sensorFaultY}" width="${x2 - x1}" height="${LANE - 6}" rx="3"/>`);
        parts.push(`<text class="fault-text" x="${x1 + 5}" y="${sensorFaultY + 14}">${SENSOR_FAULT_TEXT[seg.value] || seg.value}</text>`);
      }
    }

    // Stroke (analog)
    parts.push(`<text class="lane-label" x="${LEFT - 8}" y="${analogTop + 12}">Stroke %</text>`);
    for (const level of [0, 50, 100]) {
      const y = analogTop + ANALOG - (level / 100) * ANALOG;
      parts.push(`<line class="grid" x1="${LEFT}" x2="${width - RIGHT}" y1="${y}" y2="${y}"/>`);
      parts.push(`<text class="tick" x="${LEFT + 4}" y="${y - 3}">${level}</text>`);
    }
    const points = rows.map((r) => `${x(r[COLUMN.time]).toFixed(1)},${(analogTop + ANALOG - (r[COLUMN.stroke] / 100) * ANALOG).toFixed(1)}`);
    parts.push(`<polyline class="stroke-line" points="${points.join(" ")}"/>`);

    // Time axis
    const step = niceStep(span);
    for (let t = Math.ceil(tStart / step) * step; t <= tEnd; t += step) {
      parts.push(`<line class="grid" x1="${x(t)}" x2="${x(t)}" y1="${laneTop}" y2="${axisY}"/>`);
      parts.push(`<text class="tick" text-anchor="middle" x="${x(t)}" y="${axisY + 15}">${(t / 1000).toFixed(step < 1000 ? 1 : 0)} s</text>`);
    }

    parts.push("</svg>");
    container.innerHTML = parts.join("");
  }

  function niceStep(span) {
    for (const step of [100, 200, 500, 1000, 2000, 5000, 10000, 30000, 60000]) {
      if (span / step <= 10) return step;
    }
    return 120000;
  }

  window.drawTiming = drawTiming;
})();
