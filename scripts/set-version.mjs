// Usage: node scripts/set-version.mjs 0.1.0-beta.1
// Writes the version into package.json, src-tauri/Cargo.toml and src-tauri/tauri.conf.json.
import { readFileSync, writeFileSync } from "node:fs";

const version = (process.argv[2] ?? "").replace(/^v/, "");
if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(version)) {
  console.error(`Not a valid version: "${version}"`);
  process.exit(1);
}

for (const file of ["package.json", "src-tauri/tauri.conf.json"]) {
  const json = JSON.parse(readFileSync(file, "utf8"));
  json.version = version;
  writeFileSync(file, JSON.stringify(json, null, 2) + "\n");
}

const cargo = readFileSync("src-tauri/Cargo.toml", "utf8");
const updated = cargo.replace(/^version = ".*"$/m, `version = "${version}"`);
if (updated === cargo && !cargo.includes(`version = "${version}"`)) {
  console.error("Couldn't find the version line in Cargo.toml");
  process.exit(1);
}
writeFileSync("src-tauri/Cargo.toml", updated);
console.log(`Version set to ${version}`);
