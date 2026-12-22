#!/usr/bin/env node
/**
 * Audit a user-supplied NIST ASD Ionization Energies export without copying its values into the repository.
 *
 * Usage:
 *   node tools/audit-nist-asd-ionization.mjs <full-export.csv> <neutral-derived.csv> <query_details.txt> [results.html]
 *   node tools/audit-nist-asd-ionization.mjs --selftest
 *
 * This validates file integrity and stated coverage only. It does not assess redistribution rights, certify NIST
 * scientific evaluations, or generate benchmark records. Review the NIST terms and per-record caveats separately.
 */
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

const REQUIRED_HEADERS = [
  "At. num",
  "Sp. Name",
  "Ion Charge",
  "El. Name",
  "Ionization Energy (b) (eV)",
  "Uncertainty (c) (eV)",
  "References",
];

function parseCsv(text) {
  const rows = [];
  let row = [];
  let field = "";
  let quoted = false;
  for (let i = 0; i < text.length; i += 1) {
    const ch = text[i];
    if (quoted) {
      if (ch === '"' && text[i + 1] === '"') {
        field += '"';
        i += 1;
      } else if (ch === '"') {
        quoted = false;
      } else {
        field += ch;
      }
    } else if (ch === '"') {
      quoted = true;
    } else if (ch === ",") {
      row.push(field);
      field = "";
    } else if (ch === "\n") {
      row.push(field.replace(/\r$/, ""));
      rows.push(row);
      row = [];
      field = "";
    } else {
      field += ch;
    }
  }
  if (quoted) throw new Error("CSV ends inside a quoted field");
  if (field.length || row.length) {
    row.push(field.replace(/\r$/, ""));
    rows.push(row);
  }
  return rows;
}

function normalize(value) {
  const trimmed = String(value ?? "").trim();
  if (trimmed.startsWith('="') && trimmed.endsWith('"')) {
    return trimmed.slice(2, -1).replace(/""/g, '"');
  }
  return trimmed;
}

function htmlAtomicRows(htmlText) {
  const rows = [];
  const stripMarkup = (html) =>
    html
      .replace(/<br\s*\/?\s*>/gi, " ")
      .replace(/<[^>]*>/g, " ")
      .replace(/&nbsp;|&#160;/gi, " ")
      .replace(/&amp;/gi, "&")
      .replace(/&lt;/gi, "<")
      .replace(/&gt;/gi, ">")
      .replace(/&#(\d+);/g, (_, code) => String.fromCodePoint(Number(code)))
      .replace(/&#x([0-9a-f]+);/gi, (_, code) => String.fromCodePoint(parseInt(code, 16)))
      .replace(/\s+/g, " ")
      .trim();
  for (const match of htmlText.matchAll(/<tr\b[^>]*>([\s\S]*?)<\/tr>/gi)) {
    const cells = [...match[1].matchAll(/<(?:td|th)\b[^>]*>([\s\S]*?)<\/(?:td|th)>/gi)].map((cell) =>
      stripMarkup(cell[1]),
    );
    if (cells.length === 11 && /^\d+$/.test(cells[0])) rows.push(cells);
  }
  return rows;
}
function objects(csvText, label) {
  const rows = parseCsv(csvText);
  if (rows.length < 2) throw new Error(`${label}: expected a header and at least one row`);
  const headers = rows[0].map((header) => normalize(header));
  if (new Set(headers.filter(Boolean)).size !== headers.filter(Boolean).length) {
    throw new Error(`${label}: duplicate non-empty column names`);
  }
  const data = rows
    .slice(1)
    .filter((cells) => cells.some((cell) => String(cell ?? "").trim() !== ""))
    .map((cells) => {
      const record = {};
      headers.forEach((header, index) => {
        if (header) record[header] = normalize(cells[index] ?? "");
      });
      return record;
    });
  return { headers, data };
}

function audit(fullText, derivedText, queryText, htmlText = null) {
  const errors = [];
  const full = objects(fullText, "full export");
  const derived = objects(derivedText, "derived neutral export");
  for (const header of REQUIRED_HEADERS) {
    if (!full.headers.includes(header)) errors.push(`full export missing column ${JSON.stringify(header)}`);
    if (!derived.headers.includes(header)) errors.push(`derived export missing column ${JSON.stringify(header)}`);
  }

  const numericRows = full.data.filter((record) => /^\d+$/.test(record["At. num"] ?? ""));
  const footerRows = full.data.length - numericRows.length;
  const neutralRows = numericRows.filter((record) => record["Ion Charge"] === "0");
  const neutralByZ = new Map();
  const invalidNeutral = [];
  const missingUncertainty = [];
  const prefixCounts = new Map();
  const suffixCounts = new Map();
  for (const record of neutralRows) {
    const z = Number(record["At. num"]);
    if (neutralByZ.has(z)) errors.push(`duplicate neutral record for Z=${z}`);
    neutralByZ.set(z, record);
    const value = Number(record["Ionization Energy (b) (eV)"]);
    const uncertaintyText = record["Uncertainty (c) (eV)"];
    const uncertainty = uncertaintyText === "" ? null : Number(uncertaintyText);
    if (!Number.isFinite(value) || value <= 0) invalidNeutral.push(`Z=${z}: invalid IE`);
    if (uncertaintyText === "") missingUncertainty.push(z);
    else if (!Number.isFinite(uncertainty) || uncertainty < 0) invalidNeutral.push(`Z=${z}: invalid uncertainty`);
    if (!record.References) invalidNeutral.push(`Z=${z}: missing NIST reference identifier`);
    const prefix = record.Prefix || "(blank)";
    const suffix = record.Suffix || "(blank)";
    prefixCounts.set(prefix, (prefixCounts.get(prefix) ?? 0) + 1);
    suffixCounts.set(suffix, (suffixCounts.get(suffix) ?? 0) + 1);
  }
  for (const item of invalidNeutral) errors.push(item);

  const expectedNeutralZ = Array.from({ length: 108 }, (_, index) => index + 1);
  const actualNeutralZ = [...neutralByZ.keys()].sort((a, b) => a - b);
  if (actualNeutralZ.length !== expectedNeutralZ.length || actualNeutralZ.some((z, i) => z !== expectedNeutralZ[i])) {
    errors.push(`neutral Z coverage is not exactly 1–108 (found ${actualNeutralZ.length} distinct Z values)`);
  }
  const anyAbove110 = numericRows.some((record) => Number(record["At. num"]) > 110);
  if (anyAbove110) errors.push("full export contains a numeric atomic number above 110");
  const hasNeutral109or110 = neutralRows.some((record) => Number(record["At. num"]) === 109 || Number(record["At. num"]) === 110);
  if (hasNeutral109or110) errors.push("neutral export unexpectedly contains Z=109 or Z=110");

  const derivedClean = derived.data.filter((record) => /^\d+$/.test(record["At. num"] ?? ""));
  const compareHeaders = derived.headers.filter(Boolean);
  const expectedDerived = neutralRows.slice().sort((a, b) => Number(a["At. num"]) - Number(b["At. num"]));
  const derivedMatches =
    derivedClean.length === expectedDerived.length &&
    compareHeaders.every((header) => full.headers.includes(header)) &&
    expectedDerived.every((record, index) => compareHeaders.every((header) => record[header] === derivedClean[index]?.[header]));
  if (!derivedMatches) errors.push("derived neutral CSV does not exactly match filtering ion charge 0 from the full export");

  let htmlNumericRows = null;
  let htmlNeutralMatches = null;
  if (htmlText != null) {
    const htmlRows = htmlAtomicRows(htmlText);
    htmlNumericRows = htmlRows.length;
    const htmlNeutral = htmlRows.filter((row) => row[2] === "0");
    const cleanNumber = (value) =>
      value.replaceAll(" ", "").replaceAll("(", "").replaceAll(")", "").replaceAll("[", "").replaceAll("]", "");
    htmlNeutralMatches =
      htmlNeutral.length === neutralRows.length &&
      neutralRows.every((record) => {
        const z = record["At. num"];
        const htmlRecord = htmlNeutral.find((row) => row[0] === z);
        return (
          htmlRecord &&
          htmlRecord[1] === record["Sp. Name"] &&
          cleanNumber(htmlRecord[8]) === cleanNumber(record["Ionization Energy (b) (eV)"]) &&
          cleanNumber(htmlRecord[9]) === cleanNumber(record["Uncertainty (c) (eV)"]) &&
          htmlRecord[10].replaceAll(" ", "") === record.References.replaceAll(" ", "")
        );
      });
    if (htmlNumericRows !== numericRows.length) {
      errors.push(`saved HTML has ${htmlNumericRows} numeric rows, expected ${numericRows.length}`);
    }
    if (!htmlNeutralMatches) errors.push("neutral records do not exactly match the saved NIST HTML rendering");
  }

  const dateLine = queryText.split("\n").find((line) => line.startsWith("Retrieval date (UTC):"));
  const dateMatch = dateLine ? [dateLine, dateLine.slice("Retrieval date (UTC):".length).trim()] : null;
  const urlMatch = queryText.match(/Exact query URL used \(unedited export\):\s*\n(\S+)/);
  const versionMatch = queryText.match(/NIST Standard Reference Database\s*78,\s*(v[\d.]+),\s*data updated\s*([^)\n]+)/i);
  const queryUrl = urlMatch?.[1] ?? null;
  if (!queryUrl || !queryUrl.startsWith("https://physics.nist.gov/cgi-bin/ASD/ie.pl?")) {
    errors.push("query details do not contain the expected HTTPS NIST ASD ionization-energy URL");
  }

  return {
    errors,
    report: {
      full_csv_physical_data_rows: full.data.length,
      numeric_atomic_records: numericRows.length,
      nonrecord_footer_rows: footerRows,
      neutral_records: neutralRows.length,
      neutral_z_range: actualNeutralZ.length ? [actualNeutralZ[0], actualNeutralZ.at(-1)] : null,
      neutral_coverage_exactly_z1_to_108: actualNeutralZ.length === 108 && actualNeutralZ.every((z, i) => z === i + 1),
      absent_neutral_z: [109, 110, 111, 112, 113, 114, 115, 116, 117, 118],
      missing_uncertainty_z: missingUncertainty,
      derived_csv_matches_filtered_full_export: derivedMatches,
      html_numeric_atomic_records: htmlNumericRows,
      html_neutral_records_match_csv: htmlNeutralMatches,
      retrieved_at_reported_by_export: dateMatch?.[1] ?? null,
      source_version: versionMatch ? `${versionMatch[1]}, data updated ${versionMatch[2].trim()}` : null,
      source_query_url: queryUrl,
      full_export_sha256: createHash("sha256").update(fullText).digest("hex"),
      derived_export_sha256: createHash("sha256").update(derivedText).digest("hex"),
      prefix_marker_counts: Object.fromEntries(prefixCounts),
      suffix_marker_counts: Object.fromEntries(suffixCounts),
      license_review: "required; this audit does not grant redistribution rights",
    },
  };
}

function selftest() {
  const headers = "At. num,Sp. Name,Ion Charge,El. Name,Isoel. Seq.,Ground Shells (a),Ground Level,Ionized Level,Prefix,Ionization Energy (b) (eV),Suffix,Uncertainty (c) (eV),References,\n";
  const rows = Array.from({ length: 108 }, (_, i) => {
    const z = i + 1;
    const symbol = z === 1 ? "H" : `E${z}`;
    const data = [z, `${symbol} I`, 0, `Element ${z}`, symbol, "1s", "2S<1/2>", "", "", `${20 - z / 10}`, "", z === 86 ? "" : "0.001", "L1", ""];
    return `"=""${data[0]}""","=""${data[1]}""","=""${data[2]}""","=""${data[3]}""","=""${data[4]}""","=""${data[5]}""","=""${data[6]}""","=""${data[7]}""","=""${data[8]}""","=""${data[9]}""","=""${data[10]}""","=""${data[11]}""","=""${data[12]}""","="""`;
  });
  const full = headers + rows.join("\n") + "\nNotes:,footer\n";
  const derivedHeaders = headers.trimEnd().replace(/,$/, "") + "\n";
  const derived = derivedHeaders + rows.map((row) => row.replace(/=""/g, "").replace(/""(?=,|$)/g, "")).join("\n") + "\n";
  const query = "Retrieval date (UTC): 2026-12-19T00:00:00Z\nExact query URL used (unedited export):\nhttps://physics.nist.gov/cgi-bin/ASD/ie.pl?spectra=H-Og\nNIST Standard Reference Database 78, v5.12, data updated Nov 2024\n";
  const htmlRows = Array.from({ length: 108 }, (_, i) => {
    const z = i + 1;
    const symbol = z === 1 ? "H" : `E${z}`;
    const cells = [z, `${symbol} I`, 0, `Element ${z}`, symbol, "1s", "2S<1/2>", "", `${20 - z / 10}`, z === 86 ? "" : "0.001", "L1"];
    return `<tr>${cells.map((cell) => `<td>${cell}</td>`).join("")}</tr>`;
  }).join("");
  const result = audit(full, derived, query, `<table>${htmlRows}</table>`);
  const ok =
    result.errors.length === 0 &&
    result.report.neutral_records === 108 &&
    result.report.missing_uncertainty_z[0] === 86 &&
    result.report.html_neutral_records_match_csv;
  console.log(`${ok ? "ok" : "FAIL"}  parses wrapped CSV, checks derived/HTML parity, and preserves unknown uncertainty`);
  if (!ok) console.error(result.errors);
  return ok;
}

if (process.argv.includes("--selftest")) process.exit(selftest() ? 0 : 1);
if (process.argv.length < 5 || process.argv.length > 6) {
  console.error("Usage: node tools/audit-nist-asd-ionization.mjs <full-export.csv> <neutral-derived.csv> <query_details.txt> [results.html]");
  process.exit(2);
}
try {
  const [fullPath, derivedPath, queryPath, htmlPath] = process.argv.slice(2);
  const result = audit(
    readFileSync(fullPath, "utf8"),
    readFileSync(derivedPath, "utf8"),
    readFileSync(queryPath, "utf8"),
    htmlPath ? readFileSync(htmlPath, "utf8") : null,
  );
  for (const error of result.errors) console.error(`FAIL  ${error}`);
  console.log(JSON.stringify(result.report, null, 2));
  if (result.errors.length) process.exit(1);
  console.log("NIST ASD export structure and neutral coverage audit: PASS (rights/provenance still require human review)");
} catch (error) {
  console.error(`NIST ASD export audit: ${error.message}`);
  process.exit(1);
}
