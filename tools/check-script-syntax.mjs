#!/usr/bin/env node
/**
 * The page's module script must parse.
 *
 * ## The failure this exists for, measured four times in one sitting
 *
 * `web/index.html` holds its fragment shader in a JavaScript TEMPLATE LITERAL. That means a backtick
 * anywhere inside the GLSL -- including in a comment, where it reads as typography -- terminates the
 * literal early. What follows is parsed as JavaScript, and the browser throws
 * `Unexpected identifier 'patch'` with a line number pointing into a shader.
 *
 * Four separate edits to the room hit this. Each one cost a render cycle to find, because the symptom
 * is a completely blank canvas and no console error from WebGL: the module never ran at all. A search
 * for unbalanced backticks does not catch it, because the count stays even -- one stray backtick closes
 * the literal and the next one re-opens it.
 *
 * So this does not count anything. It extracts the script and asks Node to parse it, which is the same
 * question the browser asks, in one tenth of a second, with no browser and no GPU.
 *
 * Usage: node tools/check-script-syntax.mjs
 */
import { readFile, writeFile, mkdtemp } from "node:fs/promises";
import { execFile } from "node:child_process";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

const run = promisify(execFile);
const HERE = dirname(fileURLToPath(import.meta.url));
const PAGE = join(HERE, "..", "web", "index.html");

const html = await readFile(PAGE, "utf8");
const m = /<script type="module">([\s\S]*?)<\/script>/.exec(html);
if (!m) {
  console.log("  FAIL no <script type=\"module\"> in web/index.html");
  process.exit(1);
}
const src = m[1];

// THE MARKUP HAS TO PARSE AS XML TOO, AND NOTHING WAS CHECKING THAT.
//
// `capturePicture()` reads the instrument panel with `XMLSerializer` and rasterises it through an SVG
// `<foreignObject>` to make the saved PNG. XML is stricter than HTML, and a stray `--` inside an HTML
// comment is the trap: the browser's HTML parser accepts it happily, so the page looks perfect, but the
// serialiser emits an ill-formed comment, the raster throws, `capturePicture()`'s catch drops the
// overlay, and every saved picture silently loses its panel. A comment written in this very panel did
// exactly that -- it contained "left lit" -- "a number", and the whole panel disappeared from the artifact
// claim 5 is judged from. `check-hud-capture` catches it, but only after a browser launch; this does not.
{
  const bad = [];
  for (const c of html.matchAll(/<!--([\s\S]*?)-->/g)) {
    if (c[1].includes("--")) bad.push(html.slice(0, c.index).split("\n").length);
  }
  if (bad.length) {
    console.log(`  FAIL web/index.html has an HTML comment containing "--" at line(s) ${bad.join(", ")}`);
    console.log("");
    console.log("  XML comments may not contain a double hyphen. The page parses anyway -- HTML is");
    console.log("  forgiving -- but the panel is serialised as XML to make the saved PNG, and one such");
    console.log("  comment drops the whole panel from every capture, silently.");
    process.exit(1);
  }
  console.log(`  ok   no HTML comment contains "--" (${[...html.matchAll(/<!--/g)].length} comments)`);
}

// The HTML holds the script at a line offset; report the page's own line numbers, not the extract's.
const offset = html.slice(0, m.index).split("\n").length - 1;

// --- a direct backtick scan, added 2026-12-03 after the fifth occurrence -----------------------
//
// The parse below catches the defect but reports it as a JavaScript syntax error in the middle of GLSL,
// which is confusing enough that the same mistake kept being made. This scan finds the actual cause and
// names the page line: any backtick inside a GLSL template literal is a bug, wherever it appears, because
// it terminates the literal -- in a comment it reads as typography and is invisible.
{
  const fragStart = html.indexOf("const FRAG = `");
  if (fragStart >= 0) {
    const bodyStart = fragStart + "const FRAG = `".length;
    // THE END OF THE LITERAL IS THE LINE THAT CLOSES IT, NOT THE FIRST ONE THAT LOOKS LIKE A CLOSING BRACE.
    //
    // This scan searched for `}`;` from the start of the shader, and the check it exists to protect defeats
    // exactly that: a stray backtick in a comment closes the template literal EARLY, so the shader's real
    // terminator -- `};` on a line of its own -- is no longer inside the region this searched. The scan then
    // examined a short prefix, found no backtick in it, and passed a page whose module threw a SyntaxError.
    // Measured on 2026-12-03: the page was broken, `check-script-syntax` was green, and it reported "module
    // script parses" because a DIFFERENT parser call was reading a DIFFERENT slice.
    //
    // A line that is exactly `}`;` cannot occur inside the shader except as the close, which is why the scan
    // anchors to it, and why the slice is then checked to contain no backtick at all rather than only to
    // have no odd count.
    const close = html.indexOf("\n}`;", bodyStart);
    if (close > bodyStart) {
      const body = html.slice(bodyStart, close);
      const hits = [];
      body.split("\n").forEach((line, i) => {
        if (line.includes("`")) {
          hits.push({ line: html.slice(0, bodyStart).split("\n").length + i, text: line.trim().slice(0, 90) });
        }
      });
      if (hits.length) {
        for (const h of hits) console.error(`  FAIL backtick inside the GLSL template literal, page line ${h.line}: ${h.text}`);
        console.error(`\n${hits.length} stray backtick(s). The count can stay even while the literal breaks;`);
        console.error("move the character out of the comment (write 'emit' or the like, not a quoted form).");
        process.exit(1);
      }
    }
  }
}

const dir = await mkdtemp(join(tmpdir(), "helicity-syntax-"));
const file = join(dir, "module.mjs");
await writeFile(file, src);

try {
  await run(process.execPath, ["--check", file]);
  console.log(`  ok   web/index.html module script parses (${src.split("\n").length} lines)`);
} catch (e) {
  const msg = (e.stderr || e.message || "").trim().split("\n");
  // Node reports "file:LINE" and then the offending line; map it back onto the page.
  const loc = msg.find((l) => l.includes("module.mjs:"));
  const n = loc ? Number(loc.split(":")[1]) : null;
  console.log(`  FAIL web/index.html module script does not parse${n ? ` (page line ${n + offset})` : ""}`);
  for (const l of msg.slice(0, 6)) console.log(`       ${l}`);
  console.log("");
  console.log("  A stray backtick inside a GLSL template literal is the usual cause: GLSL comments are");
  console.log("  full of words like `patch`, and one backtick ends the literal early.");
  process.exit(1);
}
