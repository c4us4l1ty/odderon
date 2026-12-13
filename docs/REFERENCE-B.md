# Helicity — Running Reference B: the measurement runbook

> **The renderer this document describes was deleted on 2026-12-13** — the room, its materials, its
> windows, and the 17,711-line page that carried them. This file is kept as judgement, not as a
> description of the codebase. What replaces it is [`PHYSICS.md`](PHYSICS.md): one state, many readings.

**What this is.** The exact instruments, in order, to produce a number on Reference B (**Android 8+,
HiSilicon Kirin 710 / Mali-G51 MP4, 2–3 GB RAM, Chrome** — the reference phone in
`GAME-DESIGN-BIBLE.md` §reference hardware) — and how to write the result down so it stays honest.

**What this is not.** A way to get a per-frame measurement. Reference B has **no
`EXT_disjoint_timer_query_webgl2`** — `directBlitMs()` in `web/index.html` therefore refuses and says
why, and `tools/check-cache.mjs` asserts that refusal. No row in this runbook is a measured frame time,
and any session that prints one has manufactured it. The standing instruction from `GRAPHICS.md` is
unchanged: **a missing measurement is reported as missing, never as a number.**

---

## 1. What has been measured on this device, and when

| quantity | value | source |
| --- | --- | --- |
| flat fill, no memory access | **0.67 ms** @ 1.04 Mpx | 2026-11-24 re-measure, "Two Reference B numbers" in `GRAPHICS.md` |
| `blitFramebuffer` | **1.27 ms** | same run; corroborated by the renderer's amortised bound **≤ 1.20 ms** |
| one texture read (not the shipped path) | 1.58 ms | same table |
| **the shipped per-frame texture-read pass (pre-blit build)** | **1.65 ms** | same run — R2 not met on that path |
| full shade | **26.63 ms** | same run; an earlier 48.71 ms was under thermal load |
| control-vs-baseline error bar (laptop instrument, not Mali) | 2.8 % | ablation rewrite, laptop run — **Mali-G51 has never been run through this instrument** |

Two things follow. The Mali-G51 run of `web/ablate.html` — the full ablation matrix on the
device — **has not been done**, and it is the point of this runbook. And claim 4's last step is a
hardware question, not an engineering one: `GRAPHICS.md` says so explicitly, and nothing here changes it.

---

## 2. The instruments, in the order to use them

| # | instrument | what it answers | runs on |
| --- | --- | --- | --- |
| 1 | `tools/check-pixel-budget.mjs` | Is the clause arithmetic still derived (1.068 Mpx)? No device needed; run first so a laptop failure is caught before the phone is involved. | any |
| 2 | `tools/check-cache.mjs` | Does the page take the blit path, is the blit pixel-identical to the fallback, what does `upperBoundBlit()` report (`per frame k=64`, and the floor when the device has no timer), and does `directBlitMs()` refuse honestly? | needs Chrome/SwiftShader in CI or the device itself |
| 3 | `web/ablate.html` | The ablation matrix — **never run on Mali-G51**. 7 interleaved rounds, medians with min–max spreads, a control row that is the instrument's own error bar. | the phone, in its own Chrome |
| 4 | `tools/screenshot.mjs` + `tools/check-hud-capture.mjs` | Claim 5's artifact: the saved picture, the HUD rasterised with its stylesheet, IoU vs the live page at **dpr 1 and dpr 2**. | the phone at dpr 2; scores live on the laptop |
| 5 | `tools/check-ablation.mjs` | Not a device tool: it feeds the ablator matrices with known answers (including the 43 % failure shape) and gates the verdict wiring in CI. Run on the laptop before trusting anything the phone prints. | any |
| 6 | `tools/check-shell.mjs` | Render-on-demand behaviour: 0 frames drawn while idle, claim 1 + claim 3. CI runs it on SwiftShader — it says nothing about Mali speed, only about boot/idle behaviour. | CI |

Nothing in CI substitutes for Reference B. The runner is SwiftShader: it executes the same shaders and
measures none of the same hardware.

---

## 3. The run

### 3.0 Prepare the device — this decides whether the numbers mean anything

- Battery **≥ 80 %**; **unplug the charger** for the whole run. (The earlier full-shade reading of
  48.71 ms vs 26.63 ms was thermal state, not shader code.)
- Let the phone idle and cool for 10 minutes before starting; close every other app.
- Same orientation and resolution as the reference measurements (1.04 Mpx, landscape), same Chrome.
- If the device warms visibly mid-run, stop and restart from step 3.1 on a cooler phone. Record the
  thermal condition of every row set you publish.

### 3.1 Laptop, before the phone

```
npm install
node tools/check-pixel-budget.mjs
LD_LIBRARY_PATH=/tmp/al2023/lib node tools/check-cache.mjs
node tools/check-ablation.mjs
```

All three must be green. If the cache check fails, do not proceed to the phone — you would be
measuring a page that is already known to be wrong.

### 3.2 Serve the tree to the phone

```
node tools/serve.mjs 8080
```

From the phone's Chrome, on the same LAN:

- the room: `http://<laptop-lan-ip>:8080/?sun=2026-12-03T12:00:00Z`
- the ablator: `http://<laptop-lan-ip>:8080/ablate.html`

(The serve root is `web/`; both pages are in it. The `?sun=` pin is deliberate — the gates were
tuned against the December sun, and an unpinned calendar makes the numbers incomparable across days.)

### 3.3 The cache probe on the phone (2 minutes)

Open the room page, let it settle, open the instrument panel if your build needs it, and note from
the panel:

- the `per frame k=64` row (the amortised throughput bound; **not** a frame time),
- whether the device reports a timer (it will not — the panel prints the refusal and the floor),
- whether the room renders, and whether it stops drawing when idle (it must).

Screenshot the panel. Do not transcribe from memory; the panel row text is the evidence.

### 3.4 The ablation matrix on the phone (the headline step)

Open `ablate.html`, tap **run full matrix**, and wait. It runs 7 interleaved rounds of every variant.
Record, verbatim, in this order:

1. **The control error bar** — the page prints it first. If it is above ~3 %, the run is not
   evidence; note it and re-run on a cooler device before quoting any row.
2. Every row's **median with its min–max spread**, especially: the **baseline**, the
   **`blitFramebuffer` floor row**, the **texture-read row**, and **full shade**.
3. Rows whose spread exceeds their delta — the instrument refuses to call those findings; keep the
   refusal text, do not "read between the lines" of a spread row.
4. The page's verdict line, quoted, plus one sentence of your own about what you saw.

### 3.5 Claim 5's artifact on the phone

Capture the room with `tools/screenshot.mjs` at a **dpr 2** viewport (the phone's native case), copy
the PNG into `.artifacts/` (which stays uncommitted — the tree contains no binary assets, see
`ci/kernel-policy.sh` R5), and score it from the laptop:

```
node tools/check-hud-capture.mjs
```

Record both IoU numbers (panel-vs-panel and the whole-frame grid) at dpr 2.

### 3.6 What this runbook cannot produce

A measured per-frame time. Not from the fence path (the scheduler's tick is the floor, ~4 ms, and
the code refuses once the floor exceeds the budget), not from the amortised bound (throughput, not
one frame), and not from wishful thinking at a `1.27 ms` figure. Claim 4 stays **supported, not
passed** until a timer exists. Write it down that way.

---

## 4. Recording the result

1. `docs/GRAPHICS.md` — add a dated subsection under the Reference B sections. Quote the numbers with
   their spreads and the device's thermal condition. If a number supersedes an earlier one, mark the
   old one **retracted in place** — the house pattern; never delete a row silently.
2. `docs/BUILD-PLAN.md` — update the claim row's status sentence in the same wording style as the
   existing entries (measured / supported / missing, and exactly which instrument produced it).
3. PNGs and panel captures go to `.artifacts/` only. Nothing with pixels is committed.
4. If the Mali-G51 matrix contradicts the laptop, **the phone wins** — and the contradiction is the
   finding; record it as such, the way the 43 % self-disagreement was recorded rather than averaged
   away.

A run that produced the control bar, the rows with spreads, both IoU numbers, and the thermal note
is a complete run. A run that produced "it felt smooth" is not, and must not be written into the
claim rows.
