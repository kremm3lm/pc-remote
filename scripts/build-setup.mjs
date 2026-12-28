// Builds the single-file Windows installer (dist/PC-Remote-Setup.exe) with
// Inno Setup 6 from agent/target/release/pc-remote-agent.exe.
//
// Usage (from the repository root):
//   node scripts/build-setup.mjs
//   node scripts/build-setup.mjs --agent <exe> --output <dir> --iscc <ISCC.exe>
//
// Requires Inno Setup 6 (https://jrsoftware.org/isdl.php). ISCC is found via
// --iscc, the INNO_SETUP_ISCC environment variable, PATH, or the default
// per-user / per-machine install folders. The version comes from
// agent/Cargo.toml so it can never drift from the app version.

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
export const REPO_DIR = path.resolve(__dirname, "..");

export function parseAgentVersion(cargoToml) {
  let inPackage = false;
  for (const rawLine of cargoToml.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (line.startsWith("[")) {
      inPackage = line === "[package]";
      continue;
    }
    if (!inPackage) continue;
    const match = line.match(/^version\s*=\s*"([^"]+)"/);
    if (match) {
      if (!/^\d+\.\d+\.\d+$/.test(match[1])) {
        throw new Error(`Agent version is not a numeric x.y.z version: ${match[1]}`);
      }
      return match[1];
    }
  }
  throw new Error("Could not read the package version from agent/Cargo.toml");
}

export function isccCandidates(env = process.env, platform = process.platform) {
  const candidates = [];
  if (env.INNO_SETUP_ISCC) candidates.push(env.INNO_SETUP_ISCC);
  if (platform === "win32") {
    const roots = [env.LOCALAPPDATA, env.ProgramFiles, env["ProgramFiles(x86)"]].filter(Boolean);
    for (const root of roots) {
      candidates.push(path.join(root, "Programs", "Inno Setup 6", "ISCC.exe"));
      candidates.push(path.join(root, "Inno Setup 6", "ISCC.exe"));
    }
  }
  candidates.push("ISCC.exe", "iscc");
  return candidates;
}

export function findIscc(opts = {}) {
  if (opts.iscc) {
    if (!fs.existsSync(opts.iscc)) throw new Error(`ISCC.exe not found at ${opts.iscc}`);
    return opts.iscc;
  }
  const candidates = isccCandidates(opts.env, opts.platform);
  for (const candidate of candidates) {
    if (path.isAbsolute(candidate)) {
      if (fs.existsSync(candidate)) return candidate;
    } else {
      // Let CreateProcess search PATH for bare command names.
      return candidate;
    }
  }
  throw new Error(
    "Inno Setup 6 (ISCC.exe) was not found. Install it from https://jrsoftware.org/isdl.php " +
      "or pass --iscc <path>.",
  );
}

function parseArgs(argv) {
  const opts = {
    agent: path.join(REPO_DIR, "agent", "target", "release", "pc-remote-agent.exe"),
    outputDir: path.join(REPO_DIR, "dist"),
    iss: path.join(REPO_DIR, "agent", "installer", "PC-Remote.iss"),
    iscc: null,
    quiet: false,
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
      case "--output":
        opts.outputDir = path.resolve(value());
        break;
      case "--iscc":
        opts.iscc = path.resolve(value());
        break;
      case "--quiet":
        opts.quiet = true;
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

const USAGE = `Build the PC Remote Agent Windows installer (dist/PC-Remote-Setup.exe).

Options:
  --agent <path>    Built agent exe (default: agent/target/release/pc-remote-agent.exe)
  --output <dir>    Output folder (default: dist)
  --iscc <path>     Path to Inno Setup 6 ISCC.exe (or set INNO_SETUP_ISCC)
  --quiet           Pass /Q to ISCC
  --help            Show this help
`;

export function buildSetup(opts = {}) {
  const agent = opts.agent || path.join(REPO_DIR, "agent", "target", "release", "pc-remote-agent.exe");
  const outputDir = opts.outputDir || path.join(REPO_DIR, "dist");
  const iss = opts.iss || path.join(REPO_DIR, "agent", "installer", "PC-Remote.iss");
  const version = parseAgentVersion(
    fs.readFileSync(path.join(REPO_DIR, "agent", "Cargo.toml"), "utf8"),
  );
  if (!fs.existsSync(agent)) {
    throw new Error(
      `Agent exe not found: ${agent}\nBuild it first with: cargo build --release (inside agent/)`,
    );
  }
  const header = fs.readFileSync(agent).subarray(0, 2);
  if (!(header[0] === 0x4d && header[1] === 0x5a)) {
    throw new Error(`${agent} does not look like a Windows executable (missing MZ header)`);
  }
  const iscc = findIscc({ iscc: opts.iscc, env: opts.env, platform: opts.platform });
  fs.mkdirSync(outputDir, { recursive: true });

  const args = [
    ...(opts.quiet ? ["/Q"] : []),
    `/DAppVersion=${version}`,
    `/DSourceExe=${agent}`,
    `/DOutputDir=${outputDir}`,
    iss,
  ];
  const result = spawnSync(iscc, args, {
    cwd: REPO_DIR,
    stdio: "inherit",
    env: { ...process.env, ...(opts.env || {}) },
  });
  if (result.error) {
    if (result.error.code === "ENOENT") {
      throw new Error(
        "Could not run ISCC.exe. Install Inno Setup 6 or pass --iscc <path>.",
      );
    }
    throw result.error;
  }
  if (result.status !== 0) {
    throw new Error(`ISCC failed with exit code ${result.status}`);
  }
  const setup = path.join(outputDir, "PC-Remote-Setup.exe");
  if (!fs.existsSync(setup)) throw new Error(`ISCC finished but ${setup} was not created`);
  const info = fs.statSync(setup);
  console.log(`Built ${setup} (${info.size} bytes, v${version})`);
  return { setup, version, size: info.size };
}

const isDirectRun = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isDirectRun) {
  try {
    const opts = parseArgs(process.argv.slice(2));
    if (opts.help) {
      process.stdout.write(USAGE);
    } else {
      buildSetup(opts);
    }
  } catch (err) {
    console.error(`build-setup: ${err.message}`);
    process.exit(1);
  }
}
