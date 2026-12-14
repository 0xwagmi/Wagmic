// Fail before packaging if the installer, frontend and Rust report different versions.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const json = path => JSON.parse(readFileSync(path, "utf8"));
const expected = json("src-tauri/tauri.conf.json").version;
const lock = json("package-lock.json");
const { packages } = JSON.parse(execFileSync("cargo",
  ["metadata", "--locked", "--format-version", "1", "--no-deps"], { encoding: "utf8" }));

if (!expected) throw new Error("Missing Tauri version");
for (const [source, version] of [
  ["package.json", json("package.json").version],
  ["package-lock.json", lock.version],
  ["package-lock.json root", lock.packages[""].version],
  ...["wagmify", "audio-core"].map(name => [name, packages.find(p => p.name === name)?.version]),
]) {
  if (version !== expected) {
    console.error(source + ": expected " + expected + " (Tauri), got " + version);
    process.exitCode = 1;
  }
}
