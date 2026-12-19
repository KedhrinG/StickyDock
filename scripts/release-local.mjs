import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const REPO = "KedhrinG/StickyDock";
const DEFAULT_BROKER_URL = "https://stickydock.kedhrin.com";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, "..");

function printHelp() {
  console.log(`StickyDock Fast Local Release Publisher

Usage:
  npm run release:local -- <patch|minor|major|X.Y.Z|current> [options]

Options:
  --notes "<text>"      Custom GitHub release notes text
  --notes-file "<path>" Read GitHub release notes from a UTF-8 file
  --broker "<url>"      Override Google OAuth broker URL (default: ${DEFAULT_BROKER_URL})
  --skip-git            Skip git commit, tag, and push (only build & upload release)
  -h, --help            Show this help message

Examples:
  npm run release:local -- patch
  npm run release:local -- 0.1.9 --notes "Bug fixes and polish"
  npm run release:local -- current --skip-git`);
}

function parseArgs(argv) {
  let versionArg = null;
  let notes = null;
  let notesFile = null;
  let broker = process.env.STICKYDOCK_AUTH_BROKER_URL || DEFAULT_BROKER_URL;
  let skipGit = false;

  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "-h" || a === "--help") {
      printHelp();
      process.exit(0);
    } else if (a === "--skip-git") {
      skipGit = true;
    } else if (a === "--notes") {
      i += 1;
      if (i >= argv.length) {
        throw new Error("--notes requires a value");
      }
      notes = argv[i];
    } else if (a.startsWith("--notes=")) {
      notes = a.slice("--notes=".length);
    } else if (a === "--notes-file") {
      i += 1;
      if (i >= argv.length) {
        throw new Error("--notes-file requires a value");
      }
      notesFile = argv[i];
    } else if (a.startsWith("--notes-file=")) {
      notesFile = a.slice("--notes-file=".length);
    } else if (a === "--broker") {
      i += 1;
      if (i >= argv.length) {
        throw new Error("--broker requires a value");
      }
      broker = argv[i];
    } else if (a.startsWith("--broker=")) {
      broker = a.slice("--broker=".length);
    } else if (a.startsWith("-")) {
      throw new Error(`Unknown option: ${a}`);
    } else if (!versionArg) {
      versionArg = a;
    } else {
      throw new Error(`Unexpected extra argument: ${a}`);
    }
  }

  if (!versionArg) {
    printHelp();
    process.exit(1);
  }

  return {
    versionArg,
    notes,
    notesFile,
    broker: broker.trim().replace(/\/+$/, ""),
    skipGit,
  };
}

function run(cmd, args, opts = {}) {
  const res = spawnSync(cmd, args, {
    cwd: rootDir,
    stdio: "inherit",
    shell: process.platform === "win32" && /\.(cmd|bat)$/i.test(cmd) ? true : false,
    ...opts,
  });
  if (res.error) {
    throw res.error;
  }
  if (res.status !== 0) {
    throw new Error(`Command failed (${res.status}): ${cmd} ${args.join(" ")}`);
  }
}

function runWinShell(cmd, args, opts = {}) {
  const useShell = process.platform === "win32" && (cmd === "npx" || cmd === "npm");
  const res = spawnSync(cmd, args, {
    cwd: rootDir,
    stdio: "inherit",
    shell: useShell,
    ...opts,
  });
  if (res.error) {
    throw res.error;
  }
  if (res.status !== 0) {
    throw new Error(`Command failed (${res.status}): ${cmd} ${args.join(" ")}`);
  }
}

function capture(cmd, args) {
  return execFileSync(cmd, args, { cwd: rootDir, encoding: "utf8" }).trim();
}

function main() {
  const startedAt = Date.now();
  const opts = parseArgs(process.argv.slice(2));

  console.log("[1/6] Checking GitHub CLI auth and Tauri signing key...");
  try {
    execFileSync("gh", ["auth", "status"], { cwd: rootDir, stdio: "ignore" });
  } catch {
    throw new Error("GitHub CLI is not authenticated. Run `gh auth login` first.");
  }

  const keyPath = path.join(os.homedir(), ".tauri", "stickydock.key");
  let signingKey = process.env.TAURI_SIGNING_PRIVATE_KEY || "";
  if (!signingKey.trim()) {
    if (!fs.existsSync(keyPath)) {
      throw new Error(`Tauri signing key not found at ${keyPath}`);
    }
    signingKey = fs.readFileSync(keyPath, "utf8");
  }

  if (opts.versionArg !== "current") {
    console.log(`[2/6] Bumping StickyDock version (${opts.versionArg})...`);
    run(process.execPath, [path.join("scripts", "bump-version.mjs"), opts.versionArg]);
  } else {
    console.log("[2/6] Keeping current package.json version...");
  }

  const pkg = JSON.parse(fs.readFileSync(path.join(rootDir, "package.json"), "utf8"));
  const version = pkg.version;
  const tagName = `v${version}`;
  let releaseNotes = `Windows installers and auto-updater manifest (\`latest.json\`) for StickyDock ${tagName}.`;
  if (opts.notesFile) {
    const resolvedNotesFile = path.resolve(rootDir, opts.notesFile);
    if (!fs.existsSync(resolvedNotesFile)) {
      throw new Error(`Notes file not found: ${resolvedNotesFile}`);
    }
    const fileText = fs.readFileSync(resolvedNotesFile, "utf8").trim();
    if (fileText) {
      releaseNotes = fileText;
    }
  } else if (opts.notes) {
    const normalized = opts.notes.replace(/\\n/g, "\n").trim();
    if (normalized) {
      releaseNotes = normalized;
    }
  }

  try {
    execFileSync("gh", ["release", "view", tagName, "--repo", REPO], {
      cwd: rootDir,
      stdio: "ignore",
    });
    throw new Error(
      `Release ${tagName} already exists on GitHub. Bump to a new version (e.g. patch) or delete ${tagName} first.`,
    );
  } catch (err) {
    if (err.message && err.message.startsWith("Release ")) {
      throw err;
    }
  }

  console.log(`[3/6] Building and signing StickyDock ${tagName} locally...`);
  const env = { ...process.env };
  env.OPENSSL_NO_ASM = "1";
  const strawberryBin = "C:\\Strawberry\\perl\\bin";
  if (fs.existsSync(strawberryBin) && !(env.PATH || "").includes(strawberryBin)) {
    env.PATH = `${strawberryBin};${env.PATH || ""}`;
  }
  env.STICKYDOCK_AUTH_BROKER_URL = opts.broker;
  env.TAURI_SIGNING_PRIVATE_KEY = signingKey;
  env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD = env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? "";

  runWinShell("npx", ["tauri", "build"], { env });

  console.log("[4/6] Verifying signed installers and generating latest.json...");
  const bundleDir = path.join(rootDir, "src-tauri", "target", "release", "bundle");
  const nsisName = `StickyDock_${version}_x64-setup.exe`;
  const msiName = `StickyDock_${version}_x64_en-US.msi`;
  const nsisPath = path.join(bundleDir, "nsis", nsisName);
  const nsisSigPath = `${nsisPath}.sig`;
  const msiPath = path.join(bundleDir, "msi", msiName);
  const msiSigPath = `${msiPath}.sig`;

  for (const p of [nsisPath, nsisSigPath, msiPath, msiSigPath]) {
    if (!fs.existsSync(p)) {
      throw new Error(`Expected release artifact missing: ${p}`);
    }
  }

  const nsisSig = fs.readFileSync(nsisSigPath, "utf8").trim();
  const msiSig = fs.readFileSync(msiSigPath, "utf8").trim();
  const dlBase = `https://github.com/${REPO}/releases/download/${tagName}`;

  const latestJson = {
    version,
    notes: releaseNotes,
    pub_date: new Date().toISOString(),
    platforms: {
      "windows-x86_64": {
        signature: msiSig,
        url: `${dlBase}/${msiName}`,
      },
      "windows-x86_64-msi": {
        signature: msiSig,
        url: `${dlBase}/${msiName}`,
      },
      "windows-x86_64-nsis": {
        signature: nsisSig,
        url: `${dlBase}/${nsisName}`,
      },
    },
  };

  const latestJsonPath = path.join(bundleDir, "latest.json");
  fs.writeFileSync(latestJsonPath, JSON.stringify(latestJson, null, 2) + "\n", "utf8");

  if (!opts.skipGit) {
    console.log(`[5/6] Committing version files, tagging ${tagName}, and pushing...`);
    run("git", [
      "add",
      "package.json",
      "src-tauri/tauri.conf.json",
      "src-tauri/Cargo.toml",
      "src-tauri/Cargo.lock",
    ]);
    const stagedDiff = capture("git", ["diff", "--cached", "--name-only"]);
    if (stagedDiff.length > 0) {
      run("git", ["commit", "-m", `chore(release): ${tagName}`]);
    }
    const existingTag = capture("git", ["tag", "-l", tagName]);
    if (!existingTag) {
      run("git", ["tag", tagName]);
    }
    run("git", ["push", "origin", "main", "--tags"]);
  } else {
    console.log("[5/6] Skipping git commit/tag/push (--skip-git).");
  }

  console.log(`[6/6] Uploading installers + latest.json to GitHub Release ${tagName}...`);
  run("gh", [
    "release",
    "create",
    tagName,
    "--repo",
    REPO,
    "--title",
    `StickyDock ${tagName}`,
    "--notes",
    releaseNotes,
    nsisPath,
    nsisSigPath,
    msiPath,
    msiSigPath,
    latestJsonPath,
  ]);

  const secs = Math.round((Date.now() - startedAt) / 1000);
  console.log("");
  console.log(`Published StickyDock ${tagName} in ${secs}s!`);
  console.log(`https://github.com/${REPO}/releases/tag/${tagName}`);
}

try {
  main();
} catch (err) {
  console.error(`Release failed: ${err.message || err}`);
  process.exit(1);
}
