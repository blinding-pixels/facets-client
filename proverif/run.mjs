#!/usr/bin/env node
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { proverifBinary, proverifCases, proverifVersion, runProverifCase } from "./cases.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");
const [manifestPath, ...args] = process.argv.slice(2);
if (!manifestPath) {
  console.error("usage: node proverif/run.mjs proverif/models.json [--filter <regex>]");
  process.exit(2);
}
const manifest = JSON.parse(readFileSync(resolve(manifestPath), "utf8"));
const filter = args.includes("--filter") ? new RegExp(args[args.indexOf("--filter") + 1]) : null;

const { version, install } = manifest.proverif;
const found = proverifVersion();
if (found !== version) {
  console.error(`ProVerif ${version} is required at ${proverifBinary()} (found ${found ?? "none"}). Install it with:\n  ${install}\nor set FACETS_PROVERIF to a ProVerif ${version} binary.`);
  process.exit(2);
}

const work = mkdtempSync(join(tmpdir(), "facets-proverif-"));
const rows = [];
for (const model of manifest.models) {
  for (const entry of proverifCases(root, model)) {
    if (filter && !filter.test(model.id) && !filter.test(entry.name)) continue;
    const { row } = runProverifCase(root, model, entry, work);
    rows.push(row);
    console.log(`${row.ok ? "ok  " : "FAIL"} ${row.case} expected=${row.expect} got=${row.got} ${row.seconds}s${row.detail ? ` ${row.detail}` : ""}`);
  }
}
rmSync(work, { recursive: true, force: true });
const failed = rows.filter((row) => !row.ok).length;
console.log(`${rows.length} cases, ${failed} mismatches.`);
process.exit(failed === 0 && rows.length > 0 ? 0 : 1);
