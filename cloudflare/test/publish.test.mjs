// Unit tests for the release publishing helper (no network / wrangler calls).
// Runs with plain Node: `node test/publish.test.mjs`.

import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import {
  buildAgentManifest,
  buildAndroidManifest,
  inspectArtifact,
  parseVersions,
} from "../scripts/publish-release.mjs";

const tests = [];
function test(name, fn) {
  tests.push({ name, fn });
}

test("parses matching versions from Cargo.toml and build.gradle.kts", () => {
  const cargo = fs.readFileSync(new URL("../../agent/Cargo.toml", import.meta.url), "utf8");
  const gradle = fs.readFileSync(new URL("../../android/app/build.gradle.kts", import.meta.url), "utf8");
  const versions = parseVersions(cargo, gradle);
  assert.equal(versions.agentVersion, versions.androidVersion);
  assert.match(versions.agentVersion, /^\d+\.\d+\.\d+$/);
  assert.ok(Number.isInteger(versions.androidVersionCode) && versions.androidVersionCode > 0);
  assert.equal(
    versions.androidVersionCode,
    Number(
      gradle.match(/versionCode\s*=\s*(\d+)/)[1],
    ),
  );
});

test("reads the package version, not a dependency version", () => {
  const cargo = '[package]\nname = "x"\nversion = "2.4.6"\n\n[dependencies]\nserde = "1"\n';
  const gradle = 'android {\n  defaultConfig {\n    versionCode = 12\n    versionName = "2.4.6"\n  }\n}\n';
  assert.deepEqual(parseVersions(cargo, gradle), {
    agentVersion: "2.4.6",
    androidVersion: "2.4.6",
    androidVersionCode: 12,
  });
  assert.throws(() => parseVersions("no version here", gradle), /agent version/);
  assert.throws(() => parseVersions(cargo, "no version code"), /versionCode/);
  assert.throws(() => parseVersions(cargo, "versionCode = 3\n"), /versionName/);
});

test("agent manifest has the fields the Windows updater expects", () => {
  const manifest = buildAgentManifest({
    version: "1.3.0",
    sha256: "a".repeat(64),
    size: 1234,
    notes: "Self update",
  });
  assert.deepEqual(manifest, {
    version: "1.3.0",
    url: "/updates/agent/pc-remote-agent.exe",
    sha256: "a".repeat(64),
    size: 1234,
    notes: "Self update",
  });
});

test("android manifest has the fields the phone updater expects", () => {
  const manifest = buildAndroidManifest({
    version: "1.3.0",
    versionCode: 6,
    sha256: "b".repeat(64),
    size: 470066,
  });
  assert.deepEqual(manifest, {
    version: "1.3.0",
    version_code: 6,
    url: "/updates/android/PC-Remote.apk",
    sha256: "b".repeat(64),
    size: 470066,
    notes: "",
  });
});

test("inspectArtifact hashes files and checks magic headers", () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "pc-remote-publish-"));
  try {
    const exe = path.join(dir, "agent.exe");
    const bytes = Buffer.from("MZ fake agent payload");
    fs.writeFileSync(exe, bytes);
    const info = inspectArtifact(exe, "agent exe");
    assert.equal(info.size, bytes.length);
    assert.equal(info.sha256, createHash("sha256").update(bytes).digest("hex"));

    const setup = path.join(dir, "PC-Remote-Setup.exe");
    const setupBytes = Buffer.from("MZ fake setup payload");
    fs.writeFileSync(setup, setupBytes);
    assert.equal(inspectArtifact(setup, "agent setup").size, setupBytes.length);

    const notExe = path.join(dir, "agent.txt");
    fs.writeFileSync(notExe, "not an exe");
    assert.throws(() => inspectArtifact(notExe, "agent exe"), /MZ header/);
    assert.throws(() => inspectArtifact(notExe, "agent setup"), /MZ header/);

    const apk = path.join(dir, "app.apk");
    const apkBytes = Buffer.concat([Buffer.from("PK\u0003\u0004"), Buffer.from("AndroidManifest.xml")]);
    fs.writeFileSync(apk, apkBytes);
    assert.equal(inspectArtifact(apk, "android apk").size, apkBytes.length);

    const notApk = path.join(dir, "app.zip");
    fs.writeFileSync(notApk, Buffer.from("PK\u0003\u0004 plain zip"));
    assert.throws(() => inspectArtifact(notApk, "android apk"), /AndroidManifest\.xml/);

    const empty = path.join(dir, "empty.apk");
    fs.writeFileSync(empty, "");
    assert.throws(() => inspectArtifact(empty, "android apk"), /empty/);
    assert.throws(() => inspectArtifact(path.join(dir, "missing.apk"), "android apk"), /Missing/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

let failed = 0;
for (const { name, fn } of tests) {
  try {
    await fn();
    console.log(`ok - ${name}`);
  } catch (err) {
    failed += 1;
    console.error(`not ok - ${name}`);
    console.error(err);
  }
}
console.log(`${tests.length - failed}/${tests.length} publish tests passed`);
if (failed > 0) process.exit(1);
