# tools — the build loop, given no local Rust

This sandbox has Node and a Chromium, and **no `rustup`** — but since 2026-11-24 it *does* have a
working Rust toolchain: `@rustbin/*` npm packages carry `rustc`, `cargo`, the `wasm32` std rlibs and
clippy, and `docs/BUILD-PLAN.md` §2.1 shows how they are assembled. So Rust is compiled **both** here
(1.85.0, for fast iteration) and by **GitHub Actions** (1.83.0, the pinned authority). This directory
holds the scripts that close the loop: push to get a build, pull the artifact back to *run* it.

One consequence worth knowing: because a build now exists locally, `tools/check-orbit.mjs --wasm` can be
run against a real binary without waiting for CI. That is how the orbit boundary was verified before it
was pushed — and CI still re-runs it against the binary the pinned toolchain produced.

The division of labour is deliberate and worth stating, because it is the architectural point:

| Step | Where | Why there |
| --- | --- | --- |
| Compile Rust → wasm | **GitHub Actions** (`ci.yml`) | The only place a toolchain exists |
| Run wasm, compare hashes | **This sandbox** (Node) | Node runs wasm natively; no browser needed |
| Render, benchmark, visual check | **Your machine** (Reference A/B) | SwiftShader here cannot time a frame |

That third row is the whole reason `docs/BUILD-PLAN.md` says *you* are the performance measurement. This
sandbox can prove a shader is **correct**; only your laptop can prove it is **fast**.

---

## 1. Bootstrap (once per clone)

```sh
npm install                 # puppeteer-core + @sparticuz/chromium, pinned in package.json
npm run fetch:wasm          # pull the latest `wasm` artifact into ./dist
```

`fetch:wasm` uses `gh run download`, so it needs the `gh` CLI authenticated (it is, in this sandbox).

### Which of these actually run on every push

A check that only runs when somebody remembers is a claim, not a check — and that is not hypothetical
here: `check-cache.mjs` and `check-ablation.mjs` were both written, both passing, and both **absent from
CI** until 2026-11-24. The table below is the answer to "is this enforced, or is it a ritual?".

It was also wrong for a month after the shell page — and the `shell-claims` job that ran its checks —
were removed: it listed six tools that no longer exist and a job that no longer runs. Corrected
2026-12-15 against the tree, not against memory.

| tool | gate | runs in CI |
| --- | --- | --- |
| `check-workflows.mjs` | every workflow file parses (a bad one fails silently) | `test (dmath)` |
| `check-classes.mjs` + `-selftest` | licence classification, and proof that the gate can fail | `class certification lint` |
| `check-row-count.mjs` + `-selftest` | the battery's row count, counted from the `ROWS` arrays and compared against the five documents that state it | `class certification lint` |
| `check-width.mjs` + `--selftest` | no line over 120 columns in the kernel — the lines rustfmt cannot reflow, which are the ones that grow | `class certification lint` |
| `check-fixtures.mjs` + `--selftest` | every test vector's bytes against its `sha256sum`-format sidecar, so "this is the section the source file had" is a check | `class certification lint` |
| `check-data-seam.mjs` + `--selftest` | only provenance READMEs may be tracked under `data/`; the non-redistributable bytes stay ignored (a gate, not just a `.gitignore`, which `git add -f` would bypass) | `class certification lint` |
| `determinism.mjs` | native↔wasm agreement on the golden hash | step inside `build (wasm32)` |
| `check-lambert.mjs` | the Lambert solver against its independent anchors | local (`node tools/check-lambert.mjs`) |
| `check-static-path.mjs` | the path resolver: no traversal out of `web/` or `dist/` | local (`npm run check:paths`) |
| `check-serve-dist.mjs` | the preview can serve the kernel from a git-ignored `dist/` | local |
| `verify-math.mjs` | `helicity-dmath`'s numerics re-derived in JavaScript, without Rust | local |
| `screenshot.mjs`, `capture-page.mjs`, `png-decode.mjs` | frames for a human to look at, and the decoder the pixel gates need | local |
| `serve.mjs`, `gl-info.mjs`, `unpack-chromium.mjs` | the browser preview and the sandbox's headless browser | local |

"Local" means a person or an agent can run it and it gates nothing. What can fail a branch is what
runs in `.github/workflows/ci.yml` — ten checks across eight jobs — and `docs/BUILD-PLAN.md`'s "CI as the
compiler" row is the list of them.

### The failure that is silent

A workflow file that does not parse is the worst kind of CI failure: GitHub runs **nothing**, reports
**no** red job, annotates **nothing**, and `gh pr checks` says *"no checks reported"* — which looks
exactly like "CI has not started yet". On 2026-11-24 a step name containing `(before: blit only)` did
this, because an unquoted `: ` is invalid YAML inside a plain scalar, and the cost was a push that
appeared to do nothing at all.

`node tools/check-workflows.mjs` (`npm run check:workflows`) loads every file in `.github/workflows`,
prints the parser's line and column when one fails, and is a step of **`test (dmath)`** — so
the file being validated is the branch under test, not the one on `main`. It also names the colon case
specifically, because the generic parser message does not say "quote it".

It deliberately does not check action versions, step inputs, or whether a step needs `npm install`.
Claiming to validate more than YAML would be the same overreach as a test that cannot fail.

Not in CI, deliberately: `serve.mjs` (a dev server), `capture-page.mjs` (needs a human to press a
button), `gl-info.mjs` (prints the renderer), `verify-math.mjs` (a pre-compile scratchpad — the same
numerics are gated by the real Rust tests), and `unpack-chromium.mjs` (a setup step the browser jobs
call themselves).

### The static server, and a real bug it had

`tools/serve.mjs` is the preview server; `tools/check-shell.mjs` and `tools/check-cache.mjs` each start
one too, so their browser runs are self-contained. That is **three** static servers, and on 2026-11-22 a
bug hunt found that all three handled paths differently, and **two leaked files**:

| file | behaviour before the fix |
| --- | --- |
| `serve.mjs` | `GET /dist/../.git/config` returned **the repository's own git config, status 200, 435 bytes**. The `/dist/` prefix was tested on the *raw* request path, before normalising, and the containment check that followed was a bare `startsWith`. |
| `check-cache.mjs` | `GET /../.git/config` returned the same file. It had **no containment check at all** — just `readFile(join(webRoot, req.url))`. |
| `check-shell.mjs` | Correct, but only by accident: it happened to use `new URL()` first, which collapsed the `..`. Nothing in that file said the URL parser was load-bearing for security. |

All three now call one resolver, `tools/static-path.mjs`, and `node tools/check-static-path.mjs` (also a
CI step, and `npm run check:paths`) asserts the property that actually matters — **containment**: every
resolved path lies inside `web/` or `dist/`, or the request is refused. It also greps every file that
imports `node:http` and fails if any of them hand-rolls `join(root, req.url)` again, because the bug was
a copy-paste problem rather than a typo.

Two notes on how the test is written, both learned the hard way while writing it:

- It asserts *containment*, not "returns null". A traversal that normalises to `web/.git/config` is
  **safe** — the file does not exist — so asserting null would fail on correct code and would push the
  resolver toward conflating "forbidden" with "absent".
- It strips comments before scanning source. The first version flagged the comments that *explain* the
  bug, and a checker that fails on prose is one people learn to ignore.

---

## 2. Cross-platform determinism check

The claim that matters: **the same transcendentals produce the same bits natively and in wasm.** This
script is the proof, and it needs no browser because Node runs the wasm module directly.

```sh
npm run determinism
```

It loads `dist/helicity_dmath_wasm.wasm`, drives the exported `golden()` over the probe set, and compares the
result against `crates/helicity-dmath/tests/golden.txt` — the same file the native test checks. Two
platforms, one number, or a failure with the first divergent input named.

**This is the highest-value test in the project.** If it passes, determinism is real and Esse is
achievable. If it fails, everything downstream of a trajectory hash is unverifiable, and we find out now
rather than after building a rating system on sand.

---

## 3. Rendering harness

Not needed until there is something to render, but the capability is verified working, so here is what was
actually tested on 2026-11-22 rather than assumed:

- `@sparticuz/chromium` ships a compressed headless Chromium; unpack it with `chromium.executablePath()`.
- Its `.so` dependencies come from the same package as a Brotli'd tar; extract them and point
  `LD_LIBRARY_PATH` at them, or the binary exits 127 on `libnspr4.so`.
- WebGL2 **works**: `ANGLE (Google, Vulkan 1.3.0, SwiftShader Device)` — a *software* rasteriser via
  `--use-gl=angle --use-angle=swiftshader --enable-unsafe-swiftshader`.

So this sandbox can take screenshots and verify visual correctness. It must never be used to claim a
frame time. `npm run gl:info` prints the renderer string so a screenshot never gets mistaken for a
benchmark.

---

## 4. The licensing gate that runs here, not in Rust

`npm run check:classes` — and a hard job in `ci.yml` — reads `src/classes.json` and compares it to the
kernel tree. This is the one compliance check that does not need a compiler, because the question is
*"may this record be in the binary at all"*, and that is a property of the source, not of a data file.

`tools/check-classes.mjs` is the gate; `tools/check-classes-selftest.mjs` injects ten violations and
requires each to be caught, including the comment-only case that must **not** be caught. Run both, or
just `npm run check:classes`, which runs both.

The rendered table in `docs/CLASSES.md` is generated by `node tools/check-classes.mjs --table`. Edit
`src/classes.json`, then regenerate; CI fails if the document and the list disagree.

What it deliberately does not do is in `docs/CLASSES.md` §3, and the first item is the important one: it
cannot verify a licence. It enforces that every record *has* a classification, and that the
classification was made by a named person. The reading of the terms page is still a human act, recorded
with a URL and a date.

---

## 5. Seeing the view — including from a phone

Claim 5 ("the window view is the best-looking thing on your laptop") is a judgement, and the only way to
put a judgement in front of somebody is to put the **pixels** in front of them. There are two capture
paths because there are two very different places the picture can come from.

### 5a. From this sandbox (desktop, headless)

```sh
node tools/screenshot.mjs                      # -> .artifacts/shell.png, 1600x1000
node tools/screenshot.mjs --out .artifacts/big.png --width 2560 --height 1600
node tools/screenshot.mjs --url http://127.0.0.1:8080/ --hide-ui
```

It starts and stops its own server. It refuses to hand you a picture that is not settled: exit 1 on any
console error, exit 2 if frames never stop arriving, exit 3 if it drew while idle. **The renderer here is
SwiftShader**, so this is the right *picture* and the wrong *timing* — never quote a frame time from it.

### 5b. From the phone

The page captures **itself**, because the device whose picture matters has no debugging cable:

1. Open the page (`python -m http.server 8080 -d web` in Termux, then `http://127.0.0.1:8080`).
2. Set the quality you want to show: render scale, shadow taps, full/simple geometry.
3. Press **`capture this frame as a PNG`**. It measures first, then saves a PNG to Downloads.

The saved file is the **scene** with a provenance strip burned into the bottom edge:

```
helicity 2026-11-24T08:42:42.577Z
canvas 420 x 760 (0.32 Mpx)
scale 1.00 taps 4 full geometry
renderer ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device ...
R2 GPU timer returned no samples R3 12.0 / 32
gpu timer no-samples
```

That strip is not decoration. A frame at 0.50x render scale is a quarter of the pixels of the same frame
at 1.00x, and the two look identical in a PNG — so a picture without its scale is a picture that cannot
be argued with. Hide the panel first (`hide`) if you want to judge the art rather than the instrument;
the strip is added either way.

Why it is captured in-page rather than with `page.screenshot()`: `preserveDrawingBuffer` is `false` (it
costs bandwidth, and this renderer is about bandwidth), so the drawing buffer is cleared as soon as the
frame is composited. A readback from outside a draw returns an empty buffer. The only honest way to
sample the image is from inside the frame that drew it — the same rule the pixel probe has always
followed.

### 5c. Reading a PNG that came back

```sh
node tools/capture-page.mjs ~/Downloads/helicity-1764000000000.png --stamp "scale 0.50 taps 4 simple"
```

Prints the real dimensions read out of the PNG header, the shaded megapixels at that scale, and echoes the
provenance stamp. `--json` for machine-readable output. It **does not** score the image: claim 5 is a
human verdict, and a tool that produced a number for it would be inventing a metric to stand in for a
judgement.

### Why no screenshot is ever committed

`ci/kernel-policy.sh` R5 forbids binary assets in `git ls-files`, and `GRAPHICS.md` R1 gives the reason:
every surface must be a function S(u,v,t), not a stored bitmap. A screenshot *is* a stored bitmap. The
rule has no documentation exception — an exception is how a rule stops being a rule — so captures go to
`.artifacts/`, which `.gitignore` covers. What gets committed is the **numbers and the stamp**, quoted as
text, which is why the strip is burned into the image in the first place.
