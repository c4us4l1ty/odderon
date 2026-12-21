const STORAGE_KEY = "helicity-field-lab.v1";
const PHASE_CLOSURE_KM = 25;
const MIN_RETURN_MIN = 30;
const MAX_RETURN_MIN = 240;
const MAX_OBSERVATIONS = 8;
const CLOCK_MAX_MIN = 360;
const TRACK_SAMPLES = 180;

const $ = (id) => document.getElementById(id);
const ui = {
  status: $("kernel-status"), kernelLabel: $("kernel-label"), notice: $("notice"), build: $("build-label"),
  canvas: $("orbit-canvas"), timeline: $("timeline"), clock: $("clock-readout"),
  altitude: $("altitude"), speed: $("speed"), energy: $("energy"), solver: $("solver-state"),
  capture: $("capture-button"), observations: $("observation-list"), count: $("observation-count"),
  match: $("phase-match"), lock: $("commit-lock"), low: $("period-low"), high: $("period-high"),
  submit: $("submit-prediction"), form: $("prediction-form"), result: $("result-card"),
  best: $("best-score"), back: $("back-button"), forward: $("forward-button"), reset: $("reset-clock"),
  newFlight: $("new-flight"), stamp: $("plot-stamp"),
};

let api = null;
let periodSeconds = 0;
let earthRadiusKm = 0;
let trajectory = [];
let observations = [];
let current = { minute: 0, x: 0, y: 0, z: 0, altitude: 0, speed: 0, energy: 0, iterations: 0, valid: false };
let submitted = null;
let bestScoreMinutes = null;
let resizeObserver = null;

function readSaved() {
  try {
    const value = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "null");
    if (!value || value.version !== 1) return;
    observations = Array.isArray(value.observations)
      ? value.observations.filter((item) => item && Number.isFinite(item.minute) && Number.isFinite(item.x)
        && Number.isFinite(item.y) && Number.isFinite(item.z)).slice(0, MAX_OBSERVATIONS)
      : [];
    current.minute = Number.isFinite(value.minute) ? Math.min(CLOCK_MAX_MIN, Math.max(0, value.minute)) : 0;
    bestScoreMinutes = Number.isFinite(value.bestScoreMinutes) ? value.bestScoreMinutes : null;
    if (value.submitted && [value.submitted.low, value.submitted.high, value.submitted.scoreMinutes,
      value.submitted.actualMinutes].every(Number.isFinite)) {
      submitted = { ...value.submitted, containsTruth: Boolean(value.submitted.containsTruth) };
    }
    if (Number.isFinite(value.low)) ui.low.value = String(value.low);
    if (Number.isFinite(value.high)) ui.high.value = String(value.high);
  } catch {
    // A malformed local save is disposable; physics state is always rebuilt from the kernel.
  }
}

function save() {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify({
      version: 1,
      minute: current.minute,
      observations,
      bestScoreMinutes,
      submitted,
      low: Number(ui.low.value),
      high: Number(ui.high.value),
    }));
  } catch {
    // Storage can be disabled. The flight still works in memory.
  }
}

function fmt(value, digits = 1) {
  return new Intl.NumberFormat("en", { minimumFractionDigits: digits, maximumFractionDigits: digits }).format(value);
}

function fmtClock(minutes) {
  const totalSeconds = Math.max(0, Math.round(minutes * 60));
  const hours = Math.floor(totalSeconds / 3600);
  const mins = Math.floor((totalSeconds % 3600) / 60);
  const secs = totalSeconds % 60;
  return `${String(hours).padStart(2, "0")}:${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
}

function setNotice(message) {
  ui.notice.textContent = message;
  ui.notice.hidden = false;
}

function clearNotice() {
  ui.notice.hidden = true;
  ui.notice.textContent = "";
}

async function instantiateKernel() {
  const response = await fetch("/dist/helicity_dmath_wasm.wasm", { cache: "no-store" });
  if (!response.ok) throw new Error(`Kernel file returned HTTP ${response.status}. Build the wasm target and serve dist/helicity_dmath_wasm.wasm.`);
  let loaded;
  if (WebAssembly.instantiateStreaming) {
    try {
      loaded = await WebAssembly.instantiateStreaming(response.clone(), {});
    } catch {
      loaded = await WebAssembly.instantiate(await response.arrayBuffer(), {});
    }
  } else {
    loaded = await WebAssembly.instantiate(await response.arrayBuffer(), {});
  }
  return loaded.instance.exports;
}

function assertKernelContract(exports) {
  const required = [
    "orbit_state_x", "orbit_state_y", "orbit_state_z", "orbit_period_s", "orbit_radius_km",
    "orbit_altitude_km", "orbit_speed_km_s", "orbit_specific_energy_km2_s2", "orbit_iterations",
    "orbit_unconverged", "orbit_phase_separation_km", "orbit_period_crps_minutes",
  ];
  for (const name of required) {
    if (typeof exports[name] !== "function") throw new Error(`Kernel is missing ${name}; rebuild the current wasm artifact.`);
  }
  const period = exports.orbit_period_s();
  const altitude = exports.orbit_altitude_km(0);
  const speed = exports.orbit_speed_km_s(0);
  if (!Number.isFinite(period) || period < 9_000 || period > 11_000
    || !Number.isFinite(altitude) || altitude <= 0 || !Number.isFinite(speed) || speed <= 0) {
    throw new Error("Kernel self-check failed: reference orbit returned an invalid state.");
  }
  const closure = exports.orbit_phase_separation_km(0, period);
  if (!Number.isFinite(closure) || closure > 0.001) throw new Error("Kernel self-check failed: the orbit does not close at its computed period.");
  return period;
}

function sampleTrack() {
  const points = [];
  for (let i = 0; i <= TRACK_SAMPLES; i += 1) {
    const dt = periodSeconds * i / TRACK_SAMPLES;
    const x = api.orbit_state_x(dt);
    const y = api.orbit_state_y(dt);
    if (!Number.isFinite(x) || !Number.isFinite(y) || api.orbit_unconverged(dt) !== 0) {
      throw new Error(`Kernel could not propagate track sample ${i}/${TRACK_SAMPLES}.`);
    }
    points.push({ x, y });
  }
  trajectory = points;
}

function stateAtMinute(minute) {
  const seconds = minute * 60;
  const x = api.orbit_state_x(seconds);
  const y = api.orbit_state_y(seconds);
  const z = api.orbit_state_z(seconds);
  const altitude = api.orbit_altitude_km(seconds);
  const speed = api.orbit_speed_km_s(seconds);
  const energy = api.orbit_specific_energy_km2_s2(seconds);
  const iterations = api.orbit_iterations(seconds);
  const valid = api.orbit_unconverged(seconds) === 0;
  return { minute, x, y, z, altitude, speed, energy, iterations, valid };
}

function getCanvasContext() {
  return ui.canvas.getContext("2d", { alpha: false });
}

function drawOrbit() {
  if (!api || trajectory.length === 0) return;
  const rect = ui.canvas.getBoundingClientRect();
  if (rect.width < 2 || rect.height < 2) return;
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  const width = Math.round(rect.width * dpr);
  const height = Math.round(rect.height * dpr);
  if (ui.canvas.width !== width || ui.canvas.height !== height) {
    ui.canvas.width = width;
    ui.canvas.height = height;
  }
  const ctx = getCanvasContext();
  if (!ctx) return;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  const w = rect.width;
  const h = rect.height;
  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = "#09141f";
  ctx.fillRect(0, 0, w, h);

  const maxExtent = trajectory.reduce((max, point) => Math.max(max, Math.abs(point.x), Math.abs(point.y)), earthRadiusKm);
  const margin = Math.max(32, Math.min(w, h) * 0.12);
  const scale = Math.min((w - margin * 2) / (2 * maxExtent), (h - margin * 2) / (2 * maxExtent));
  const cx = w * 0.5;
  const cy = h * 0.49;
  const px = (x) => cx + x * scale;
  const py = (y) => cy - y * scale;

  // A restrained reference grid: it is a measuring surface, not a textured planet.
  ctx.strokeStyle = "#1a2c39";
  ctx.lineWidth = 1;
  for (let ring = 1; ring <= 3; ring += 1) {
    ctx.beginPath();
    ctx.arc(cx, cy, Math.max(w, h) * ring / 8, 0, Math.PI * 2);
    ctx.stroke();
  }
  ctx.strokeStyle = "#203442";
  ctx.setLineDash([3, 6]);
  ctx.beginPath(); ctx.moveTo(18, cy); ctx.lineTo(w - 18, cy); ctx.stroke();
  ctx.beginPath(); ctx.moveTo(cx, 16); ctx.lineTo(cx, h - 18); ctx.stroke();
  ctx.setLineDash([]);
  ctx.fillStyle = "#526977";
  ctx.font = "9px ui-monospace, monospace";
  ctx.fillText("+X", w - 35, cy - 8);
  ctx.fillText("+Y", cx + 8, 19);

  // Earth is an explicitly scaled disk in an orbital diagram, not a claim to photorealistic rendering.
  const earthR = earthRadiusKm * scale;
  const glow = ctx.createRadialGradient(cx - earthR * 0.25, cy - earthR * 0.32, earthR * 0.06, cx, cy, earthR * 1.2);
  glow.addColorStop(0, "#71a9bc");
  glow.addColorStop(0.58, "#346985");
  glow.addColorStop(0.94, "#16354a");
  glow.addColorStop(1, "#102635");
  ctx.beginPath(); ctx.arc(cx, cy, earthR, 0, Math.PI * 2); ctx.fillStyle = glow; ctx.fill();
  ctx.strokeStyle = "#77aabc99"; ctx.lineWidth = 1; ctx.stroke();
  ctx.beginPath(); ctx.arc(cx, cy, earthR * 1.28, 0, Math.PI * 2); ctx.strokeStyle = "#6e9eae44"; ctx.setLineDash([2, 5]); ctx.stroke(); ctx.setLineDash([]);
  ctx.fillStyle = "#bdd5dc"; ctx.font = "9px ui-monospace, monospace";
  ctx.fillText("EARTH · REFERENCE RADIUS", cx - earthR - 4, cy + earthR + 17);

  ctx.beginPath();
  trajectory.forEach((point, index) => {
    if (index === 0) ctx.moveTo(px(point.x), py(point.y));
    else ctx.lineTo(px(point.x), py(point.y));
  });
  ctx.closePath();
  ctx.strokeStyle = "#74d6c2";
  ctx.globalAlpha = 0.76;
  ctx.lineWidth = 1.4;
  ctx.stroke();
  ctx.globalAlpha = 1;

  observations.forEach((observation, index) => {
    ctx.beginPath(); ctx.arc(px(observation.x), py(observation.y), 4, 0, Math.PI * 2);
    ctx.fillStyle = "#f3b85b"; ctx.fill();
    ctx.beginPath(); ctx.arc(px(observation.x), py(observation.y), 8, 0, Math.PI * 2);
    ctx.strokeStyle = "#f3b85b66"; ctx.lineWidth = 1; ctx.stroke();
    ctx.fillStyle = "#ffe4b0"; ctx.font = "9px ui-monospace, monospace";
    ctx.fillText(`O${index + 1}`, px(observation.x) + 8, py(observation.y) - 7);
  });

  const craftX = px(current.x);
  const craftY = py(current.y);
  ctx.beginPath(); ctx.arc(craftX, craftY, 10, 0, Math.PI * 2); ctx.fillStyle = "#f3b85b22"; ctx.fill();
  ctx.beginPath(); ctx.arc(craftX, craftY, 4, 0, Math.PI * 2); ctx.fillStyle = current.valid ? "#fff2d6" : "#ff7770"; ctx.fill();
  ctx.beginPath(); ctx.arc(craftX, craftY, 7, 0, Math.PI * 2); ctx.strokeStyle = "#f3b85b"; ctx.lineWidth = 1.2; ctx.stroke();

  ctx.fillStyle = "#94a7b2"; ctx.font = "9px ui-monospace, monospace";
  ctx.fillText(`${fmt(current.minute, 2)} MIN`, 14, h - 14);
}

function phasePair() {
  let best = null;
  for (let i = 0; i < observations.length; i += 1) {
    for (let j = i + 1; j < observations.length; j += 1) {
      const first = observations[i];
      const second = observations[j];
      const gap = second.minute - first.minute;
      if (gap < MIN_RETURN_MIN || gap > MAX_RETURN_MIN) continue;
      const separation = api.orbit_phase_separation_km(first.minute * 60, second.minute * 60);
      if (Number.isFinite(separation) && separation <= PHASE_CLOSURE_KM && (!best || separation < best.separation)) {
        best = { firstIndex: i, secondIndex: j, separation, elapsed: gap };
      }
    }
  }
  return best;
}

function renderObservations() {
  ui.count.textContent = `${observations.length} / ${MAX_OBSERVATIONS}`;
  ui.capture.disabled = !current.valid || observations.length >= MAX_OBSERVATIONS || Boolean(submitted);
  if (observations.length === 0) {
    ui.observations.innerHTML = '<li class="empty-row">No observations yet. Start at periapsis.</li>';
  } else {
    ui.observations.replaceChildren(...observations.map((observation, index) => {
      const row = document.createElement("li");
      const label = document.createElement("span");
      label.textContent = `O${String(index + 1).padStart(2, "0")} · ${fmtClock(observation.minute)}`;
      const reading = document.createElement("em");
      reading.textContent = `${fmt(observation.altitude, 0)} km alt`;
      row.append(label, reading);
      return row;
    }));
  }
  const pair = phasePair();
  if (pair) {
    ui.match.classList.add("matched");
    ui.match.innerHTML = `<span class="match-icon">✓</span><span>PHASE CLOSED · O${pair.firstIndex + 1} ↔ O${pair.secondIndex + 1} · ${fmt(pair.separation, 1)} km apart · ${fmt(pair.elapsed, 2)} min</span>`;
    ui.lock.textContent = "UNLOCKED";
    ui.lock.classList.add("unlocked");
    ui.low.disabled = Boolean(submitted);
    ui.high.disabled = Boolean(submitted);
    ui.submit.disabled = Boolean(submitted);
  } else {
    ui.match.classList.remove("matched");
    ui.match.innerHTML = '<span class="match-icon">◎</span><span>Capture the craft again within 25 km of its first recorded phase.</span>';
    ui.lock.textContent = "LOCKED";
    ui.lock.classList.remove("unlocked");
    ui.low.disabled = true;
    ui.high.disabled = true;
    ui.submit.disabled = true;
  }
  drawOrbit();
}

function renderBest() {
  const strong = ui.best.querySelector("strong");
  strong.textContent = bestScoreMinutes === null ? "—" : `${fmt(bestScoreMinutes, 2)} min CRPS`;
}

function updateReadout(minute, persist = true) {
  current = stateAtMinute(minute);
  ui.timeline.value = String(minute);
  ui.clock.textContent = fmtClock(minute);
  ui.altitude.textContent = `${fmt(current.altitude, 1)}`;
  ui.speed.textContent = `${fmt(current.speed, 3)}`;
  ui.energy.textContent = `${fmt(current.energy, 4)}`;
  ui.solver.textContent = current.valid ? `${current.iterations} ITERATIONS · CONVERGED` : "REFUSED · NO CONVERGENCE";
  ui.solver.style.color = current.valid ? "var(--mint)" : "var(--red)";
  ui.stamp.textContent = current.valid ? `KERNEL TRACK · T+${fmt(minute, 2)} MIN` : "KERNEL REFUSED STATE";
  drawOrbit();
  if (persist) save();
}

function captureObservation() {
  if (!current.valid || observations.length >= MAX_OBSERVATIONS || submitted) return;
  observations.push({
    minute: current.minute,
    x: current.x,
    y: current.y,
    z: current.z,
    altitude: current.altitude,
    speed: current.speed,
  });
  submitted = null;
  ui.result.hidden = true;
  ui.low.value = "130";
  ui.high.value = "200";
  renderObservations();
  save();
}

function renderResult(result) {
  const success = result.containsTruth && result.high - result.low <= 15;
  ui.result.className = `result-card ${success ? "success" : "miss"}`;
  ui.result.innerHTML = `<div class="result-head"><span>${success ? "PREDICTION HELD" : "PREDICTION MISSED"}</span><strong>TRUE PERIOD · ${fmt(result.actualMinutes, 2)} MIN</strong></div>
    <p>Your interval: <strong>${fmt(result.low, 2)}–${fmt(result.high, 2)} min</strong> · ${result.containsTruth ? "contains the kernel result" : "does not contain the kernel result"}.</p>
    <p class="score-line">CRPS ${fmt(result.scoreMinutes, 3)} min · lower is better · computed by the mission-scoring kernel</p>`;
  ui.result.hidden = false;
}

function submitPrediction(event) {
  event.preventDefault();
  if (!api || !phasePair() || submitted) return;
  const low = Number(ui.low.value);
  const high = Number(ui.high.value);
  if (!Number.isFinite(low) || !Number.isFinite(high) || low <= 0 || high <= low || high > CLOCK_MAX_MIN) {
    setNotice("Enter a valid period interval: lower bound must be below upper bound, with both in the 0–360 minute flight window.");
    return;
  }
  if (high - low > 15) {
    setNotice("The interval is still wider than the 15-minute mission limit. Tighten your committed range before reveal.");
    return;
  }
  clearNotice();
  const scoreSeconds = api.orbit_period_crps_minutes(low, high);
  const scoreMinutes = scoreSeconds / 60;
  const actualMinutes = periodSeconds / 60;
  if (!Number.isFinite(scoreMinutes) || !Number.isFinite(actualMinutes)) {
    setNotice("The kernel refused this interval. Check the bounds and try again.");
    return;
  }
  const containsTruth = actualMinutes >= low && actualMinutes <= high;
  const success = containsTruth && high - low <= 15;
  submitted = { low, high, scoreMinutes, actualMinutes, containsTruth };
  renderResult(submitted);
  if (success && (bestScoreMinutes === null || scoreMinutes < bestScoreMinutes)) bestScoreMinutes = scoreMinutes;
  ui.low.disabled = true;
  ui.high.disabled = true;
  ui.submit.disabled = true;
  renderBest();
  save();
}

function resetAttempt() {
  observations = [];
  submitted = null;
  ui.low.value = "130";
  ui.high.value = "200";
  ui.low.disabled = true;
  ui.high.disabled = true;
  ui.result.hidden = true;
  ui.result.textContent = "";
  updateReadout(0);
  renderObservations();
  clearNotice();
  save();
}

function bindControls() {
  ui.timeline.addEventListener("input", () => updateReadout(Number(ui.timeline.value)));
  ui.back.addEventListener("click", () => updateReadout(Math.max(0, current.minute - 5)));
  ui.forward.addEventListener("click", () => updateReadout(Math.min(CLOCK_MAX_MIN, current.minute + 5)));
  ui.reset.addEventListener("click", () => updateReadout(0));
  ui.capture.addEventListener("click", captureObservation);
  ui.form.addEventListener("submit", submitPrediction);
  ui.low.addEventListener("input", save);
  ui.high.addEventListener("input", save);
  ui.newFlight.addEventListener("click", resetAttempt);
  window.addEventListener("resize", drawOrbit, { passive: true });
  if ("ResizeObserver" in window) {
    resizeObserver = new ResizeObserver(drawOrbit);
    resizeObserver.observe(ui.canvas);
  }
}

async function boot() {
  readSaved();
  bindControls();
  renderBest();
  try {
    api = await instantiateKernel();
    periodSeconds = assertKernelContract(api);
    earthRadiusKm = api.orbit_radius_km(0) - api.orbit_altitude_km(0);
    sampleTrack();
    ui.status.classList.remove("offline");
    ui.kernelLabel.textContent = "PHYSICS KERNEL ONLINE";
    ui.build.textContent = `WASM · ${api.probe_count()} DETERMINISM PROBES`;
    ui.timeline.disabled = false;
    ui.capture.disabled = false;
    ui.stamp.textContent = "KERNEL TRACK · READY";
    updateReadout(current.minute, false);
    renderObservations();
    if (submitted) {
      renderResult(submitted);
      ui.low.disabled = true;
      ui.high.disabled = true;
      ui.submit.disabled = true;
    }
    save();
  } catch (error) {
    ui.status.classList.add("offline");
    ui.kernelLabel.textContent = "KERNEL OFFLINE";
    ui.build.textContent = "KERNEL NOT LOADED · PHYSICS DISABLED";
    ui.stamp.textContent = "NO KERNEL · NO SIMULATION";
    setNotice(`${error.message} No JavaScript physics fallback is used.`);
    console.error(error);
  }
}

boot();
