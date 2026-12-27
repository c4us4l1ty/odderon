#!/usr/bin/env node
/**
 * Validate the M2 benchmark manifest without pretending a partial manifest is scientific validation.
 *
 * `docs/M2-REFERENCES.json` registers the candidate reference sources and carries the accepted records.
 * Since 2026-12-22 the atomic leg is populated from the MIT-licensed mendeleev-data redistribution
 * (Z=1..108 first-IE, the 11 EA sentinels, 118 ground configurations) after the rights seam blocked the
 * all-rights-reserved NIST export from tracked files; Z=109..118 have no measured neutral first
 * ionisation energy anywhere and stay absent. The molecule half of this manifest is enumerated-empty
 * by design (DECISIONS D17): the molecule reference ledger of record is the fidelity matrix, whose
 * measured values cite 27 primary compilations and papers, not the two NIST seams package 0 guessed.
 * The manifest therefore claims `partial` for the unmeasurable atomic tail and the unassessed
 * licences, and this checker refuses a `complete` claim until the molecule requirements and a
 * predeclared tolerance block are present. It does not fetch data or certify a source.
 *
 * Usage: node tools/check-m2-references.mjs [--selftest]
 */

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const MANIFEST_PATH = `${ROOT}/docs/M2-REFERENCES.json`;
const OBSERVABLES = ["reaction_energy", "vibrational_spectrum", "optical_absorption"];
const MOLECULES = ["h2", "h2o", "co2", "co", "n2", "o2", "nh3", "ch4", "nacl", "benzene"];
const EA_SENTINEL_Z = [1, 2, 4, 9, 10, 12, 17, 18, 36, 54, 86];
const BOUND_EA_Z = [1, 9, 17];
const UNBOUND_EA_Z = [2, 4, 10, 12, 18, 36, 54, 86];
const SHA256 = /^[0-9a-f]{64}$/;
const DATE = /^\d{4}-\d{2}-\d{2}$/;

function is_record(value) {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

function nonempty(value) {
  return typeof value === "string" && value.trim().length > 0;
}

function is_finite_scalar(value) {
  return typeof value === "number" && Number.isFinite(value);
}

function check_record(
  record,
  sourceIds,
  expectedSource,
  label,
  errors,
  requireValue = true,
  allowUnboundNull = false,
  requireUnit = true,
) {
  if (!is_record(record)) {
    errors.push(`${label}: record must be an object`);
    return;
  }
  const requiredFields = ["source_id", "source_record_id", "reference_url", "retrieved_at", "conditions"];
  if (requireUnit) requiredFields.push("unit");
  for (const key of requiredFields) {
    if (!nonempty(record[key])) errors.push(`${label}: ${key} is required`);
  }
  if (record.source_id !== expectedSource) errors.push(`${label}: source_id must be ${expectedSource}`);
  if (!sourceIds.has(record.source_id))
    errors.push(`${label}: source_id ${record.source_id} is not registered`);
  if (nonempty(record.reference_url) && !record.reference_url.startsWith("https://")) {
    errors.push(`${label}: reference_url must use HTTPS`);
  }
  if (nonempty(record.retrieved_at) && !DATE.test(record.retrieved_at)) {
    errors.push(`${label}: retrieved_at must be YYYY-MM-DD`);
  }
  const unboundWithoutNumericAffinity =
    allowUnboundNull &&
    record.binding_status === "unbound" &&
    record.value == null &&
    record.uncertainty == null;
  const notPublished = record.uncertainty_status === "not_published";
  if (notPublished && record.uncertainty !== null)
    errors.push(`${label}: uncertainty_status "not_published" requires uncertainty: null, not a number`);
  if (record.uncertainty_status != null && !notPublished)
    errors.push(`${label}: uncertainty_status must be "not_published" when present`);
  if (
    requireValue &&
    !unboundWithoutNumericAffinity &&
    !is_finite_scalar(record.value) &&
    !Array.isArray(record.value)
  ) {
    errors.push(`${label}: value must be finite, except an unbound case may have no numeric affinity`);
  }
  if (
    requireValue &&
    Array.isArray(record.value) &&
    (record.value.length === 0 || !record.value.every(is_finite_scalar))
  ) {
    errors.push(`${label}: value array must be non-empty and finite`);
  }
  if (
    requireValue &&
    !unboundWithoutNumericAffinity &&
    !notPublished &&
    !is_finite_scalar(record.uncertainty) &&
    !Array.isArray(record.uncertainty)
  ) {
    errors.push(
      `${label}: uncertainty must be non-negative, or null with uncertainty_status "not_published" when the source publishes none`,
    );
  }
  if (
    requireValue &&
    Array.isArray(record.uncertainty) &&
    (record.uncertainty.length === 0 || !record.uncertainty.every((x) => is_finite_scalar(x) && x >= 0))
  ) {
    errors.push(`${label}: uncertainty array must be non-empty and non-negative`);
  }
  if (requireValue && is_finite_scalar(record.uncertainty) && record.uncertainty < 0) {
    errors.push(`${label}: uncertainty must not be negative`);
  }
  if (record.evidence_sha256 != null && !SHA256.test(record.evidence_sha256)) {
    errors.push(`${label}: evidence_sha256 must be a lowercase SHA-256 digest`);
  }
}

function check_external_computation(computation, label, expectedUnit, errors) {
  if (!is_record(computation)) {
    errors.push(`${label}: independent_computation is required`);
    return;
  }
  for (const key of ["program", "version", "method", "basis", "geometry_id", "unit"]) {
    if (!nonempty(computation[key])) errors.push(`${label}.independent_computation: ${key} is required`);
  }
  if (computation.unit !== expectedUnit) errors.push(`${label}.independent_computation: unit mismatch`);
  if (!is_finite_scalar(computation.value) && !Array.isArray(computation.value)) {
    errors.push(`${label}.independent_computation: value must be finite or an array`);
  }
  if (
    Array.isArray(computation.value) &&
    (computation.value.length === 0 || !computation.value.every(is_finite_scalar))
  ) {
    errors.push(`${label}.independent_computation: value array must be non-empty and finite`);
  }
}

function validate(manifest) {
  const errors = [];
  if (!is_record(manifest) || manifest.schema_version !== 1) {
    return { errors: ["manifest must be an object with schema_version 1"], coverage: null };
  }
  if (!new Set(["inventory_only", "partial", "complete"]).has(manifest.manifest_status)) {
    errors.push("manifest_status must be inventory_only, partial, or complete");
  }
  if (!DATE.test(manifest.last_updated ?? "")) errors.push("last_updated must be YYYY-MM-DD");
  if (!Array.isArray(manifest.sources) || manifest.sources.length === 0) {
    errors.push("sources must be a non-empty array");
  }

  const sources = Array.isArray(manifest.sources) ? manifest.sources : [];
  const sourceIds = new Set();
  for (const [index, source] of sources.entries()) {
    const label = `sources[${index}]`;
    if (!is_record(source)) {
      errors.push(`${label}: must be an object`);
      continue;
    }
    if (!nonempty(source.id) || sourceIds.has(source.id))
      errors.push(`${label}: id is missing or duplicated`);
    else sourceIds.add(source.id);
    for (const key of ["title", "publisher", "scope"]) {
      if (!nonempty(source[key])) errors.push(`${label}: ${key} is required`);
    }
    if (!nonempty(source.url) || !source.url.startsWith("https://"))
      errors.push(`${label}: url must use HTTPS`);
    if (
      !new Set(["not_assessed", "public_domain", "permissive", "restricted", "needs_review"]).has(
        source.license_status,
      )
    )
      errors.push(`${label}: license_status is not a recognized explicit state`);
    if (source.artifact_sha256 != null && !SHA256.test(source.artifact_sha256)) {
      errors.push(`${label}: artifact_sha256 must be a lowercase SHA-256 digest`);
    }
    if (source.retrieved_at != null && !DATE.test(source.retrieved_at)) {
      errors.push(`${label}: retrieved_at must be YYYY-MM-DD or null`);
    }
    if (source.artifact_path != null && !nonempty(source.artifact_path)) {
      errors.push(`${label}: artifact_path must be a non-empty path or null`);
    }
    if (source.artifact_path != null && (source.retrieved_at == null || source.artifact_sha256 == null)) {
      errors.push(`${label}: a captured artifact path requires retrieval date and SHA-256`);
    }
    if (source.artifact_sha256 != null && source.artifact_path == null) {
      errors.push(`${label}: artifact_sha256 requires an artifact_path`);
    }
  }

  const atomic = manifest.atomic;
  const requiredZ = Array.isArray(atomic?.required_z) ? atomic.required_z : [];
  if (requiredZ.length !== 118 || requiredZ.some((z, i) => z !== i + 1)) {
    errors.push("atomic.required_z must enumerate every atomic number 1 through 118 exactly once in order");
  }
  const requiredEaZ = Array.isArray(atomic?.required_ea_z) ? atomic.required_ea_z : [];
  if (requiredEaZ.length !== EA_SENTINEL_Z.length || requiredEaZ.some((z, i) => z !== EA_SENTINEL_Z[i])) {
    errors.push("atomic.required_ea_z must include the positive and unbound sentinel atoms");
  }
  const requiredUnboundEaZ = Array.isArray(atomic?.required_unbound_ea_z) ? atomic.required_unbound_ea_z : [];
  if (
    requiredUnboundEaZ.length !== UNBOUND_EA_Z.length ||
    requiredUnboundEaZ.some((z, i) => z !== UNBOUND_EA_Z[i])
  ) {
    errors.push("atomic.required_unbound_ea_z must include He, Be, Ne, Mg, Ar, Kr, Xe, and Rn");
  }

  const expectedEaBinding = atomic?.expected_ea_binding;
  if (
    !is_record(expectedEaBinding) ||
    !Array.isArray(expectedEaBinding.bound) ||
    expectedEaBinding.bound.some((z, i) => z !== BOUND_EA_Z[i]) ||
    expectedEaBinding.bound.length !== BOUND_EA_Z.length ||
    !Array.isArray(expectedEaBinding.unbound) ||
    expectedEaBinding.unbound.some((z, i) => z !== UNBOUND_EA_Z[i]) ||
    expectedEaBinding.unbound.length !== UNBOUND_EA_Z.length
  ) {
    errors.push("atomic.expected_ea_binding must explicitly separate positive-bound and unbound sentinels");
  }

  const atomicSets = [
    ["first_ionization_energy", "mendeleev-data-atomic", new Set(requiredZ), true, false],
    ["electron_affinity", "mendeleev-data-atomic", new Set(requiredEaZ), true, true],
    ["ground_configuration", "mendeleev-data-atomic", new Set(requiredZ), false, false],
  ];
  const atomicCoverage = {};
  for (const [key, expectedSource, required, hasValue, allowUnboundNull] of atomicSets) {
    const dataset = atomic?.[key];
    if (!is_record(dataset) || dataset.source_id !== expectedSource || !Array.isArray(dataset.records)) {
      errors.push(`atomic.${key} must name ${expectedSource} and provide a records array`);
      atomicCoverage[key] = 0;
      continue;
    }
    if (hasValue && !nonempty(dataset.unit)) errors.push(`atomic.${key}.unit is required`);
    const seen = new Set();
    for (const [index, record] of dataset.records.entries()) {
      const label = `atomic.${key}.records[${index}]`;
      if (!Number.isInteger(record?.z) || !required.has(record.z)) {
        errors.push(`${label}: z is not in the required coverage set`);
        continue;
      }
      if (seen.has(record.z)) errors.push(`${label}: duplicate Z=${record.z}`);
      seen.add(record.z);
      check_record(record, sourceIds, expectedSource, label, errors, hasValue, allowUnboundNull, hasValue);
      if (hasValue && record.unit !== dataset.unit)
        errors.push(`${label}: unit does not match the dataset unit`);
      if (key === "first_ionization_energy" && is_finite_scalar(record.value) && record.value <= 0) {
        errors.push(`${label}: first ionization energy must be positive`);
      }
      if (
        hasValue &&
        (!is_finite_scalar(record.tolerance) || record.tolerance <= 0 || !nonempty(record.tolerance_basis))
      ) {
        errors.push(`${label}: positive tolerance and tolerance_basis are required`);
      }
      if (key === "electron_affinity") {
        const expectedBinding = BOUND_EA_Z.includes(record.z) ? "bound" : "unbound";
        if (record.binding_status !== expectedBinding) {
          errors.push(`${label}: binding_status must be ${expectedBinding} for Z=${record.z}`);
        }
        if (expectedBinding === "bound" && (!is_finite_scalar(record.value) || record.value <= 0)) {
          errors.push(`${label}: a bound sentinel must have a positive measured affinity`);
        }
        if (expectedBinding === "unbound" && is_finite_scalar(record.value) && record.value >= 0) {
          errors.push(`${label}: an unbound sentinel's signed affinity, when available, must be negative`);
        }
      }
      if (!hasValue && !nonempty(record.configuration)) errors.push(`${label}: configuration is required`);
    }
    atomicCoverage[key] = seen.size;
  }

  let localNistNeutralCoverage = 0;
  const localSourceAudit = atomic?.first_ionization_energy?.local_source_audit;
  if (localSourceAudit != null) {
    const unavailable = [109, 110, 111, 112, 113, 114, 115, 116, 117, 118];
    if (!is_record(localSourceAudit)) {
      errors.push("atomic.first_ionization_energy.local_source_audit must be an object");
    } else {
      if (localSourceAudit.status !== "local_only_not_accepted")
        errors.push("local NIST audit must remain local_only_not_accepted until rights/provenance are cleared");
      if (!nonempty(localSourceAudit.source_version)) errors.push("local NIST audit requires a source version");
      if (!/^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$/.test(localSourceAudit.reported_retrieved_at ?? ""))
        errors.push("local NIST audit requires the reported retrieval timestamp");
      if (localSourceAudit.retrieved_at_verified !== true)
        errors.push("local NIST audit must record the same-session retrieval timestamp as verified");
      if (localSourceAudit.redistribution_rights_cleared !== false)
        errors.push("local NIST audit must not claim redistribution rights are cleared");
      if (!nonempty(localSourceAudit.artifact_path) || !localSourceAudit.artifact_path.startsWith("data/nist-asd/"))
        errors.push("local NIST artifact must remain under the ignored data/nist-asd seam");
      if (!SHA256.test(localSourceAudit.artifact_sha256 ?? ""))
        errors.push("local NIST audit requires the full export SHA-256");
      if (
        !Array.isArray(localSourceAudit.neutral_z_range) ||
        localSourceAudit.neutral_z_range.length !== 2 ||
        localSourceAudit.neutral_z_range[0] !== 1 ||
        localSourceAudit.neutral_z_range[1] !== 108 ||
        localSourceAudit.neutral_count !== 108
      ) {
        errors.push("local NIST neutral coverage must report exactly Z=1–108 (108 records)");
      }
      if (
        !Array.isArray(localSourceAudit.unavailable_neutral_z) ||
        localSourceAudit.unavailable_neutral_z.length !== unavailable.length ||
        localSourceAudit.unavailable_neutral_z.some((z, i) => z !== unavailable[i])
      ) {
        errors.push("local NIST audit must explicitly mark neutral Z=109–118 unavailable");
      }
      if (
        !Array.isArray(localSourceAudit.missing_uncertainty_z) ||
        localSourceAudit.missing_uncertainty_z.length !== 1 ||
        localSourceAudit.missing_uncertainty_z[0] !== 86
      ) {
        errors.push("local NIST audit must preserve the unreported uncertainty at Z=86");
      }
      if (localSourceAudit.crosschecked_against_derived_csv !== true)
        errors.push("local NIST audit requires the derived-CSV parity check");
      if (localSourceAudit.html_parity !== "unavailable_tooling_renders_markdown")
        errors.push("local NIST audit must state that HTML parity is unavailable with the current tooling");
      localNistNeutralCoverage = localSourceAudit.neutral_count ?? 0;
    }
  }

  const moleculeRows = Array.isArray(manifest.molecules) ? manifest.molecules : [];
  const moleculeIds = moleculeRows.map((row) => row?.id);
  if (moleculeIds.length !== MOLECULES.length || MOLECULES.some((id, i) => moleculeIds[i] !== id)) {
    errors.push(`molecules must enumerate the fixed ten-molecule set in order: ${MOLECULES.join(", ")}`);
  }
  let moleculeObservableRecords = 0;
  for (const row of moleculeRows) {
    const label = `molecule ${row?.id ?? "(missing id)"}`;
    if (
      !Array.isArray(row.required_observables) ||
      OBSERVABLES.some((observable, i) => row.required_observables[i] !== observable) ||
      row.required_observables.length !== OBSERVABLES.length
    ) {
      errors.push(`${label}: required_observables must contain the three fixed instruments in order`);
    }
    if (!Array.isArray(row.records)) {
      errors.push(`${label}: records must be an array`);
      continue;
    }
    const seen = new Set();
    for (const [index, record] of row.records.entries()) {
      const recordLabel = `${label}.records[${index}]`;
      if (!OBSERVABLES.includes(record?.observable)) {
        errors.push(`${recordLabel}: unknown observable`);
        continue;
      }
      if (seen.has(record.observable)) errors.push(`${label}: duplicate ${record.observable} record`);
      seen.add(record.observable);
      const expectedSource =
        record.observable === "optical_absorption"
          ? "nist-webbook-molecular-spectra"
          : "nist-cccbdb-molecules";
      check_record(record, sourceIds, expectedSource, recordLabel, errors, true);
      check_external_computation(record.independent_computation, recordLabel, record.unit, errors);
      for (const key of ["tolerance", "tolerance_basis"]) {
        if (!nonempty(record[key]) && !is_finite_scalar(record[key]))
          errors.push(`${recordLabel}: ${key} is required`);
      }
      if (is_finite_scalar(record.tolerance) && record.tolerance <= 0) {
        errors.push(`${recordLabel}: tolerance must be positive`);
      }
      moleculeObservableRecords += 1;
    }
    if (manifest.manifest_status === "complete" && OBSERVABLES.some((item) => !seen.has(item))) {
      errors.push(`${label}: complete manifest is missing one or more observable records`);
    }
  }

  const coverage = {
    atomic_first_ionization: `${atomicCoverage.first_ionization_energy ?? 0}/118`,
    atomic_first_ionization_local_source: `${localNistNeutralCoverage}/118 (local-only; not accepted)`,
    atomic_electron_affinity_sentinels: `${atomicCoverage.electron_affinity ?? 0}/${EA_SENTINEL_Z.length}`,
    atomic_ground_configurations: `${atomicCoverage.ground_configuration ?? 0}/118`,
    molecule_observables: `${moleculeObservableRecords}/30`,
  };

  if (manifest.manifest_status === "complete") {
    for (const [index, source] of sources.entries()) {
      if (!nonempty(source.version))
        errors.push(`sources[${index}]: complete manifest requires a pinned source version`);
      if (!["public_domain", "permissive"].includes(source.license_status)) {
        errors.push(
          `sources[${index}]: complete manifest requires an assessed, redistributable license (public_domain or permissive)`,
        );
      }
    }
    if (atomicCoverage.first_ionization_energy !== 118)
      errors.push("complete manifest requires all 118 first-ionization records");
    if (atomicCoverage.ground_configuration !== 118)
      errors.push("complete manifest requires all 118 configuration records");
    if (atomicCoverage.electron_affinity !== EA_SENTINEL_Z.length)
      errors.push("complete manifest is missing required EA sentinels");
    if (moleculeObservableRecords !== 30)
      errors.push("complete manifest requires all 30 molecule-observable records");
    if (!is_record(manifest.tolerances) || Object.keys(manifest.tolerances).length === 0) {
      errors.push("complete manifest requires predeclared tolerances and error budgets");
    }
  }
  return { errors, coverage };
}

function selftest() {
  const manifest = JSON.parse(readFileSync(MANIFEST_PATH, "utf8"));
  const cases = [
    ["current manifest is valid but incomplete", (m) => m, false, "incomplete"],
    [
      "cannot claim complete with empty data",
      (m) => ({ ...m, manifest_status: "complete" }),
      true,
      "incomplete",
    ],
    [
      "cannot hide the audited NIST neutral-coverage gap",
      (m) => ({
        ...m,
        atomic: {
          ...m.atomic,
          first_ionization_energy: {
            ...m.atomic.first_ionization_energy,
            local_source_audit: {
              ...m.atomic.first_ionization_energy.local_source_audit,
              unavailable_neutral_z: m.atomic.first_ionization_energy.local_source_audit.unavailable_neutral_z.slice(1),
            },
          },
        },
      }),
      true,
      "inventory_only",
    ],
    [
      "cannot omit an element",
      (m) => ({ ...m, atomic: { ...m.atomic, required_z: m.atomic.required_z.slice(1) } }),
      true,
      "incomplete",
    ],
    [
      "cannot omit an observable",
      (m) => ({
        ...m,
        molecules: m.molecules.map((row, i) =>
          i === 0 ? { ...row, required_observables: ["reaction_energy", "vibrational_spectrum"] } : row,
        ),
      }),
      true,
      "incomplete",
    ],
    [
      "cannot assign a nonnegative affinity to an unbound sentinel",
      (m) => ({
        ...m,
        atomic: {
          ...m.atomic,
          electron_affinity: {
            ...m.atomic.electron_affinity,
            records: [
              {
                z: 2,
                binding_status: "unbound",
                value: 0.1,
                uncertainty: 0.01,
                unit: "eV",
                source_id: "mendeleev-data-atomic",
                source_record_id: "synthetic-selftest",
                reference_url: "https://github.com/lmmentel/mendeleev-data",
                retrieved_at: "2026-12-19",
                conditions: "synthetic self-test only",
                tolerance: 0.02,
                tolerance_basis: "synthetic self-test only",
              },
            ],
          },
        },
      }),
      true,
      "incomplete",
    ],
    [
      "cannot mark a captured artifact without its digest",
      (m) => ({
        ...m,
        sources: m.sources.map((source, i) =>
          i === 0
            ? { ...source, retrieved_at: "2026-12-19", artifact_path: "data/m2/source.json", artifact_sha256: null }
            : source,
        ),
      }),
      true,
      "incomplete",
    ],
  ];
  let passed = true;
  for (const [label, change, wantErrors, wantCoverage] of cases) {
    const result = validate(change(structuredClone(manifest)));
    const ok =
      result.errors.length > 0 === wantErrors &&
      (wantCoverage !== "incomplete" || manifest.manifest_status !== "complete");
    console.log(`${ok ? "ok  " : "FAIL"}  ${label}${result.errors.length ? ` — ${result.errors[0]}` : ""}`);
    passed &&= ok;
  }
  const restrictedSourceCase = structuredClone(manifest);
  restrictedSourceCase.manifest_status = "complete";
  restrictedSourceCase.sources[0].license_status = "restricted";
  const restrictedSourceResult = validate(restrictedSourceCase);
  const restrictedSourceRejected = restrictedSourceResult.errors.some((error) =>
    error.includes("assessed, redistributable license"),
  );
  console.log(
    `${restrictedSourceRejected ? "ok  " : "FAIL"}  cannot accept a restricted source license for completion${
      restrictedSourceResult.errors.length ? ` — ${restrictedSourceResult.errors.find((error) => error.includes("assessed, redistributable license")) ?? restrictedSourceResult.errors[0]}` : ""
    }`,
  );
  passed &&= restrictedSourceRejected;
  console.log(
    passed
      ? "\nM2 reference manifest self-test: all cases behaved"
      : "\nM2 reference manifest self-test failed",
  );
  return passed;
}

if (process.argv.includes("--selftest")) process.exit(selftest() ? 0 : 1);

let manifest;
try {
  manifest = JSON.parse(readFileSync(MANIFEST_PATH, "utf8"));
} catch (error) {
  console.error(`M2 reference manifest: cannot read ${MANIFEST_PATH}: ${error.message}`);
  process.exit(1);
}
const result = validate(manifest);
for (const error of result.errors) console.error(`FAIL  ${error}`);
if (result.errors.length) process.exit(1);
console.log("M2 reference manifest: structural and provenance rules valid");
for (const [key, value] of Object.entries(result.coverage)) console.log(`  ${key}: ${value}`);
console.log(`  status: ${manifest.manifest_status} (no scientific completeness claim)`);
