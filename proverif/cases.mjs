import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

export function proverifResults(log) {
  return [...log.matchAll(/^(?:(A trace has been found\.)\n)?RESULT .* (is true|is false|cannot be proved)\.?$/gm)].map(([, trace, verdict]) =>
    verdict === "is true" ? "true" : verdict === "is false" ? "false" : trace ? "attack" : "cannot",
  );
}

export function judgeProverifRun(log, expect) {
  const got = proverifResults(log);
  return { ok: got.length === expect.length && got.every((result, index) => result === expect[index]), got };
}

export function applyControl(source, control) {
  return control.edits.reduce((text, [before, after]) => text.replace(before, () => after), source);
}

export function reachabilityProjection(source, side) {
  let out = "";
  let index = 0;
  for (let open = source.indexOf("choice[", index); open !== -1; open = source.indexOf("choice[", index)) {
    out += source.slice(index, open);
    const parts = [];
    let depth = 0;
    let start = open + 7;
    let cursor = start;
    for (; depth > 0 || source[cursor] !== "]"; cursor += 1) {
      if ("([".includes(source[cursor])) depth += 1;
      else if (")]".includes(source[cursor])) depth -= 1;
      else if (source[cursor] === "," && depth === 0) [parts[parts.length], start] = [source.slice(start, cursor), cursor + 1];
    }
    parts.push(source.slice(start, cursor));
    out += parts[side].trim();
    index = cursor + 1;
  }
  out += source.slice(index);
  const tags = [...new Set([...out.matchAll(/\(\*@DONE:(\w+)\*\)/g)].map((match) => match[1]))].sort();
  const declarations = tags.map((tag) => `event Done_${tag}().\nquery event(Done_${tag}()).\n`).join("");
  return { text: declarations + out.replace(/\(\*@DONE:(\w+)\*\)/g, "event Done_$1();"), expect: tags.map(() => "false") };
}

export function proverifCases(repoRoot, model) {
  const source = readFileSync(join(repoRoot, model.model), "utf8");
  const cases = [{ name: model.model, text: source, expect: model.expect }];
  if (source.includes("choice[")) {
    for (const [side, tag] of [[0, "left"], [1, "right"]]) cases.push({ name: `${model.model} reach-${tag}`, ...reachabilityProjection(source, side) });
  }
  for (const control of model.controls ?? []) cases.push({ name: `${model.model} control ${control.name}`, text: applyControl(source, control), expect: control.expect });
  return cases;
}

export function proverifBinary() {
  const opamSwitch = join(homedir(), ".opam/proverif-2.05/bin/proverif");
  return process.env.FACETS_PROVERIF ?? (existsSync(opamSwitch) ? opamSwitch : "proverif");
}


export function proverifVersion() {
  const probe = spawnSync(proverifBinary(), ["-help"], { encoding: "utf8" });
  return /^Proverif (\S+?)\.? /m.exec(`${probe.stdout ?? ""}${probe.stderr ?? ""}`)?.[1];
}

export function runProverifCase(root, model, entry, work) {
  const file = join(work, `${entry.name.replace(/[^\w.-]+/g, "_")}.pv`);
  writeFileSync(file, entry.text);
  const args = model.lib ? ["-lib", join(root, model.lib.replace(/\.pvl$/, "")), file] : [file];
  const started = Date.now();
  const run = spawnSync(proverifBinary(), args, { cwd: root, encoding: "utf8", timeout: (model.timeoutSeconds ?? 600) * 1000, maxBuffer: 1 << 28 });
  const log = `${run.stdout ?? ""}${run.stderr ?? ""}`;
  const verdict = judgeProverifRun(log, entry.expect);
  const detail = run.error?.code === "ETIMEDOUT" ? `timed out after ${model.timeoutSeconds ?? 600}s` : "";
  return { file, log, row: { case: entry.name, expect: entry.expect.join(" "), got: verdict.got.join(" ") || "no results", ok: verdict.ok, seconds: Math.round((Date.now() - started) / 1000), detail } };
}
