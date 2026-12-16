import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, "..");

const arg = process.argv[2];
if (!arg) {
  console.error("Usage: node scripts/bump-version.mjs <patch|minor|major|X.Y.Z>");
  process.exit(1);
}

const pkgPath = path.join(rootDir, "package.json");
const tauriConfPath = path.join(rootDir, "src-tauri", "tauri.conf.json");
const cargoTomlPath = path.join(rootDir, "src-tauri", "Cargo.toml");

const pkg = JSON.parse(fs.readFileSync(pkgPath, "utf8"));
const current = pkg.version;
const match = /^(\d+)\.(\d+)\.(\d+)$/.exec(current);
if (!match) {
  console.error(`Current package.json version "${current}" is not valid X.Y.Z semver.`);
  process.exit(1);
}

let [, majS, minS, patS] = match;
let major = Number(majS);
let minor = Number(minS);
let patch = Number(patS);

let next;
if (arg === "major") {
  next = `${major + 1}.0.0`;
} else if (arg === "minor") {
  next = `${major}.${minor + 1}.0`;
} else if (arg === "patch") {
  next = `${major}.${minor}.${patch + 1}`;
} else if (/^\d+\.\d+\.\d+$/.test(arg)) {
  next = arg;
} else {
  console.error(`Invalid version argument "${arg}". Expected patch, minor, major, or X.Y.Z.`);
  process.exit(1);
}

pkg.version = next;
fs.writeFileSync(pkgPath, JSON.stringify(pkg, null, 2) + "\n", "utf8");

const tauriConf = JSON.parse(fs.readFileSync(tauriConfPath, "utf8"));
tauriConf.version = next;
fs.writeFileSync(tauriConfPath, JSON.stringify(tauriConf, null, 2) + "\n", "utf8");

const cargoToml = fs.readFileSync(cargoTomlPath, "utf8");
const updatedCargo = cargoToml.replace(
  /(\[package\][\s\S]*?\r?\nversion\s*=\s*")[^"]+(")/,
  `$1${next}$2`,
);
if (updatedCargo === cargoToml && current !== next) {
  console.error("Failed to update version in src-tauri/Cargo.toml");
  process.exit(1);
}
fs.writeFileSync(cargoTomlPath, updatedCargo, "utf8");

console.log(`Updated StickyDock version: ${current} -> ${next}`);
console.log("");
console.log("Next steps to publish this release to GitHub:");
console.log(`  git add package.json src-tauri/tauri.conf.json src-tauri/Cargo.toml src-tauri/Cargo.lock`);
console.log(`  git commit -m "chore(release): v${next}"`);
console.log(`  git tag v${next}`);
console.log(`  git push origin main --tags`);
