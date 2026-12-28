// Publish PC Remote release artifacts and update manifests to the relay
// Worker's free KV namespace (`UPDATES`). The agent and the Android app then
// update themselves from `<relay>/updates/...` instead of GitHub.
//
// Usage (from the cloudflare folder):
//   node scripts/publish-release.mjs --notes "What changed" [--dry-run]
//   node scripts/publish-release.mjs --only agent
//   node scripts/publish-release.mjs --only android
//   node scripts/publish-release.mjs --local       (wrangler dev KV)
//
// Defaults:
//   agent exe   -> ../agent/target/release/pc-remote-agent.exe
//   agent setup -> ../dist/PC-Remote-Setup.exe (skipped with --no-setup)
//   android     -> ../dist/PC-Remote.apk
//
// Versions are read from agent/Cargo.toml and android/app/build.gradle.kts.

import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const CLOUDFLARE_DIR = path.resolve(__dirname, "..");
const REPO_DIR = path.resolve(CLOUDFLARE_DIR, "..");
const KV_BINDING = "UPDATES";
const KV_VALUE_LIMIT = 25 * 1024 * 1024;
const DEFAULT_BASE = "https://pc-remote-relay.pc-remote-relay.workers.dev/updates";

export function parseVersions(cargoToml, gradleKts) {
  const versionMatch = cargoToml.match(/^\s*version\s*=\s*"([^"]+)"/m);
  if (!versionMatch) throw new Error("Could not read the agent version from agent/Cargo.toml");
  const codeMatch = gradleKts.match(/^\s*versionCode\s*=\s*(\d+)\s*$/m);
  if (!codeMatch) throw new Error("Could not read versionCode from android/app/build.gradle.kts");
  const nameMatch = gradleKts.match(/^\s*versionName\s*=\s*"([^"]+)"/m);
  if (!nameMatch) throw new Error("Could not read versionName from android/app/build.gradle.kts");
  return {
    agentVersion: versionMatch[1],
    androidVersion: nameMatch[1],
    androidVersionCode: Number(codeMatch[1]),
  };
}

export function buildAgentManifest({ version, sha256, size, notes = "" }) {
  return {
    version,
    url: "/updates/agent/pc-remote-agent.exe",
    sha256,
    size,
    notes,
  };
}

export function buildAndroidManifest({ version, versionCode, sha256, size, notes = "" }) {
  return {
    version,
    version_code: versionCode,
    url: "/updates/android/PC-Remote.apk",
    sha256,
    size,
    notes,
  };
}

/** Validates a release file and returns its SHA-256 and size. */
export function inspectArtifact(filePath, kind) {
  if (!fs.existsSync(filePath)) throw new Error(`Missing ${kind} file: ${filePath}`);
  const bytes = fs.readFileSync(filePath);
  if (bytes.length === 0) throw new Error(`${kind} file is empty: ${filePath}`);
  if (bytes.length > KV_VALUE_LIMIT) {
    throw new Error(
      `${kind} is ${bytes.length} bytes; Cloudflare KV values are limited to ${KV_VALUE_LIMIT} bytes`,
    );
  }
  if ((kind === "agent exe" || kind === "agent setup") && !(bytes[0] === 0x4d && bytes[1] === 0x5a)) {
    throw new Error(`${filePath} does not look like a Windows executable (missing MZ header)`);
  }
  if (kind === "android apk" && !(bytes[0] === 0x50 && bytes[1] === 0x4b)) {
    throw new Error(`${filePath} does not look like a ZIP archive`);
  }
  if (kind === "android apk" && !bytes.includes(Buffer.from("AndroidManifest.xml"))) {
    throw new Error(`${filePath} does not contain AndroidManifest.xml — not an APK?`);
  }
  return {
    sha256: createHash("sha256").update(bytes).digest("hex"),
    size: bytes.length,
  };
}

function parseArgs(argv) {
  const opts = {
    agent: path.join(REPO_DIR, "agent", "target", "release", "pc-remote-agent.exe"),
    apk: path.join(REPO_DIR, "dist", "PC-Remote.apk"),
    setup: path.join(REPO_DIR, "dist", "PC-Remote-Setup.exe"),
    notes: "",
    only: null,
    local: false,
    dryRun: false,
    noSetup: false,
    verify: false,
    baseUrl: DEFAULT_BASE,
    help: false,
  };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    const value = () => {
      if (i + 1 >= argv.length) throw new Error(`${arg} needs a value`);
      return argv[++i];
    };
    switch (arg) {
      case "--agent":
        opts.agent = path.resolve(value());
        break;
      case "--apk":
        opts.apk = path.resolve(value());
        break;
      case "--setup":
        opts.setup = path.resolve(value());
        break;
      case "--notes":
        opts.notes = value();
        break;
      case "--only":
        opts.only = value();
        if (opts.only !== "agent" && opts.only !== "android") {
          throw new Error("--only accepts agent or android");
        }
        break;
      case "--local":
        opts.local = true;
        break;
      case "--dry-run":
        opts.dryRun = true;
        break;
      case "--no-setup":
        opts.noSetup = true;
        break;
      case "--verify":
        opts.verify = true;
        break;
      case "--base-url":
        opts.baseUrl = value().replace(/\/+$/, "");
        break;
      case "--help":
      case "-h":
        opts.help = true;
        break;
      default:
        throw new Error(`Unknown option: ${arg}`);
    }
  }
  return opts;
}

function usage() {
  return `Publish agent + Android updates to the relay Worker's free KV namespace.

Options:
  --notes <text>       Release notes stored in both manifests
  --only agent|android Publish just one platform
  --agent <path>       Agent exe (default: agent/target/release/pc-remote-agent.exe)
  --apk <path>         Android APK (default: dist/PC-Remote.apk)
  --setup <path>       Windows setup exe (default: dist/PC-Remote-Setup.exe)
  --no-setup           Do not upload the Windows setup exe
  --local              Write to the local wrangler KV instead of production
  --dry-run            Print the manifests without uploading
  --verify             Fetch the public manifests after uploading
  --base-url <url>     Update base used by --verify (default: ${DEFAULT_BASE})
`;
}

function kvPut(key, filePath, local) {
  const wranglerBin = path.join(CLOUDFLARE_DIR, "node_modules", "wrangler", "bin", "wrangler.js");
  if (!fs.existsSync(wranglerBin)) {
    throw new Error("Wrangler is not installed; run `npm install` inside cloudflare/ first");
  }
  // Run Wrangler's JS entry point with the current Node binary: no shell and
  // no npx shim, so paths with spaces and Windows `.cmd` quirks do not matter.
  const result = spawnSync(
    process.execPath,
    [
      wranglerBin,
      "kv",
      "key",
      "put",
      key,
      "--binding",
      KV_BINDING,
      local ? "--local" : "--remote",
      "--path",
      filePath,
    ],
    {
      cwd: CLOUDFLARE_DIR,
      env: { ...process.env, WRANGLER_HIDE_BANNER: "true" },
      encoding: "utf8",
    },
  );
  if (result.error) throw result.error;
  if (result.status !== 0) {
    const detail = (result.stderr || result.stdout || "").trim();
    throw new Error(`wrangler kv key put ${key} failed (exit ${result.status}): ${detail}`);
  }
  console.log(`  uploaded ${key} (${fs.statSync(filePath).size} bytes)`);
}

async function verifyPublished(opts, expected) {
  for (const [key, manifest] of Object.entries(expected)) {
    const res = await fetch(`${opts.baseUrl}/${key}`, {
      headers: { "cache-control": "no-cache" },
    });
    if (!res.ok) throw new Error(`verify ${key}: HTTP ${res.status}`);
    const published = await res.json();
    if (published.version !== manifest.version || published.sha256 !== manifest.sha256) {
      throw new Error(`verify ${key}: published manifest does not match what was uploaded`);
    }
    console.log(`  verified ${key} -> v${published.version}`);
  }
}

async function main(argv) {
  const opts = parseArgs(argv);
  if (opts.help) {
    process.stdout.write(usage());
    return;
  }
  const versions = parseVersions(
    fs.readFileSync(path.join(REPO_DIR, "agent", "Cargo.toml"), "utf8"),
    fs.readFileSync(path.join(REPO_DIR, "android", "app", "build.gradle.kts"), "utf8"),
  );
  if (versions.agentVersion !== versions.androidVersion) {
    throw new Error(
      `Version mismatch: agent/Cargo.toml is ${versions.agentVersion}, ` +
        `Android versionName is ${versions.androidVersion}. Bump both to the same version first.`,
    );
  }
  const version = versions.agentVersion;
  console.log(`Publishing PC Remote v${version} (Android versionCode ${versions.androidVersionCode})`);

  const uploads = []; // { key, file }
  const manifests = {};
  const tempDir = path.join(CLOUDFLARE_DIR, ".release-tmp");
  const writeManifest = (name, manifest) => {
    fs.mkdirSync(tempDir, { recursive: true });
    const file = path.join(tempDir, name);
    fs.writeFileSync(file, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
    return file;
  };

  if (opts.only !== "android") {
    const exe = inspectArtifact(opts.agent, "agent exe");
    const manifest = buildAgentManifest({ version, ...exe, notes: opts.notes });
    manifests["agent/latest.json"] = manifest;
    uploads.push({ key: "agent/pc-remote-agent.exe", file: opts.agent });
    if (!opts.noSetup) {
      const setup = inspectArtifact(opts.setup, "agent setup");
      uploads.push({ key: "agent/PC-Remote-Setup.exe", file: opts.setup });
      console.log(`  agent setup: ${setup.size} bytes, sha256 ${setup.sha256}`);
    }
    uploads.push({ key: "agent/latest.json", file: writeManifest("agent-latest.json", manifest) });
    console.log(`  agent exe: ${exe.size} bytes, sha256 ${exe.sha256}`);
  }
  if (opts.only !== "agent") {
    const apk = inspectArtifact(opts.apk, "android apk");
    const manifest = buildAndroidManifest({
      version,
      versionCode: versions.androidVersionCode,
      ...apk,
      notes: opts.notes,
    });
    manifests["android/latest.json"] = manifest;
    uploads.push({ key: "android/PC-Remote.apk", file: opts.apk });
    uploads.push({ key: "android/latest.json", file: writeManifest("android-latest.json", manifest) });
    console.log(`  android apk: ${apk.size} bytes, sha256 ${apk.sha256}`);
  }

  for (const [key, manifest] of Object.entries(manifests)) {
    console.log(`Manifest ${key}:\n${JSON.stringify(manifest, null, 2)}`);
  }
  if (opts.dryRun) {
    fs.rmSync(tempDir, { recursive: true, force: true });
    console.log("Dry run: nothing was uploaded.");
    return;
  }

  // Assets first, manifests last: a client can never read a manifest that
  // points at bytes that are not in KV yet.
  try {
    console.log(`Uploading to KV namespace binding ${KV_BINDING}${opts.local ? " (local)" : ""}...`);
    for (const { key, file } of uploads) {
      kvPut(key, file, opts.local);
    }
  } finally {
    fs.rmSync(tempDir, { recursive: true, force: true });
  }

  if (opts.verify) {
    if (opts.local) {
      console.log("Skipping --verify for --local uploads (the public Worker does not serve local KV).");
    } else {
      await verifyPublished(opts, manifests);
    }
  }
  console.log("Done.");
}

const isDirectRun = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isDirectRun) {
  main(process.argv.slice(2)).catch((err) => {
    console.error(`publish-release: ${err.message}`);
    process.exit(1);
  });
}
