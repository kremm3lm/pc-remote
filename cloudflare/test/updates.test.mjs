// Unit tests for the Worker's in-app update endpoints (KV-backed).
// Runs with plain Node: `node test/updates.test.mjs`.

import assert from "node:assert/strict";
import worker from "../src/index.js";

const encoder = new TextEncoder();
const manifestText = JSON.stringify({
  version: "1.3.0",
  url: "/updates/agent/pc-remote-agent.exe",
  sha256: "a".repeat(64),
  size: 4,
});
const manifestBytes = encoder.encode(manifestText);
const exeBytes = new Uint8Array([0x4d, 0x5a, 0x90, 0x00]);

function fakeKv(entries) {
  return {
    async get(key, options) {
      if (!Object.prototype.hasOwnProperty.call(entries, key)) return null;
      const value = entries[key];
      if (options && options.type === "arrayBuffer") {
        return value instanceof Uint8Array ? value.slice().buffer : encoder.encode(value).buffer;
      }
      return value instanceof Uint8Array ? new TextDecoder().decode(value) : value;
    },
  };
}

function fakeEnv(kv) {
  return {
    UPDATES: kv,
    RELAY: { idFromName: () => "id", get: () => ({ fetch: async () => new Response("relay") }) },
  };
}

const tests = [];
function test(name, fn) {
  tests.push({ name, fn });
}

test("serves the agent manifest with no-cache headers", async () => {
  const env = fakeEnv(fakeKv({ "agent/latest.json": manifestText }));
  const res = await worker.fetch(new Request("https://relay.test/updates/agent/latest.json"), env);
  assert.equal(res.status, 200);
  assert.equal(res.headers.get("content-type"), "application/json; charset=utf-8");
  assert.equal(res.headers.get("cache-control"), "no-cache");
  assert.equal(res.headers.get("x-content-type-options"), "nosniff");
  assert.equal(await res.text(), manifestText);
});

test("serves the agent exe bytes with attachment headers", async () => {
  const env = fakeEnv(fakeKv({ "agent/pc-remote-agent.exe": exeBytes }));
  const res = await worker.fetch(new Request("https://relay.test/updates/agent/pc-remote-agent.exe"), env);
  assert.equal(res.status, 200);
  assert.equal(res.headers.get("content-type"), "application/octet-stream");
  assert.equal(res.headers.get("content-disposition"), 'attachment; filename="pc-remote-agent.exe"');
  assert.match(res.headers.get("cache-control") || "", /max-age=300/);
  assert.deepEqual(new Uint8Array(await res.arrayBuffer()), exeBytes);
});

test("serves the Windows setup exe bytes with attachment headers", async () => {
  const setupBytes = new Uint8Array([0x4d, 0x5a, 0x90, 0x00, 0x03]);
  const env = fakeEnv(fakeKv({ "agent/PC-Remote-Setup.exe": setupBytes }));
  const res = await worker.fetch(new Request("https://relay.test/updates/agent/PC-Remote-Setup.exe"), env);
  assert.equal(res.status, 200);
  assert.equal(res.headers.get("content-type"), "application/octet-stream");
  assert.equal(res.headers.get("content-disposition"), 'attachment; filename="PC-Remote-Setup.exe"');
  assert.equal(res.headers.get("content-length"), String(setupBytes.length));
  assert.deepEqual(new Uint8Array(await res.arrayBuffer()), setupBytes);
});

test("serves the android manifest and apk", async () => {
  const apk = new Uint8Array([0x50, 0x4b, 0x03, 0x04]);
  const env = fakeEnv(
    fakeKv({ "android/latest.json": '{"version_code":6}', "android/PC-Remote.apk": apk }),
  );
  const manifest = await worker.fetch(new Request("https://relay.test/updates/android/latest.json"), env);
  assert.equal(manifest.status, 200);
  assert.equal(await manifest.text(), '{"version_code":6}');
  const apkRes = await worker.fetch(new Request("https://relay.test/updates/android/PC-Remote.apk"), env);
  assert.equal(apkRes.status, 200);
  assert.equal(apkRes.headers.get("content-type"), "application/vnd.android.package-archive");
  assert.equal(apkRes.headers.get("content-disposition"), 'attachment; filename="PC-Remote.apk"');
  assert.deepEqual(new Uint8Array(await apkRes.arrayBuffer()), apk);
});

test("HEAD returns headers and length without a body", async () => {
  const env = fakeEnv(fakeKv({ "agent/pc-remote-agent.exe": exeBytes }));
  const res = await worker.fetch(
    new Request("https://relay.test/updates/agent/pc-remote-agent.exe", { method: "HEAD" }),
    env,
  );
  assert.equal(res.status, 200);
  assert.equal(res.headers.get("content-length"), String(exeBytes.length));
  assert.equal(await res.text(), "");
});

test("missing objects and unknown update paths are 404", async () => {
  const env = fakeEnv(fakeKv({}));
  const missing = await worker.fetch(new Request("https://relay.test/updates/agent/latest.json"), env);
  assert.equal(missing.status, 404);
  assert.equal((await missing.json()).error, "not_found");
  const unknown = await worker.fetch(new Request("https://relay.test/updates/agent/other.exe"), env);
  assert.equal(unknown.status, 404);
});

test("writes are rejected and a missing KV binding is a clean 503", async () => {
  const env = fakeEnv(fakeKv({ "agent/latest.json": manifestText }));
  const post = await worker.fetch(
    new Request("https://relay.test/updates/agent/latest.json", { method: "POST", body: "{}" }),
    env,
  );
  assert.equal(post.status, 405);
  assert.equal(post.headers.get("allow"), "GET, HEAD");

  const noKv = await worker.fetch(new Request("https://relay.test/updates/agent/latest.json"), {});
  assert.equal(noKv.status, 503);
  assert.equal((await noKv.json()).error, "updates_unavailable");
});

test("health still answers without any bindings", async () => {
  const res = await worker.fetch(new Request("https://relay.test/health"), {});
  assert.equal(res.status, 200);
  assert.equal((await res.json()).ok, true);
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
console.log(`${tests.length - failed}/${tests.length} update endpoint tests passed`);
if (failed > 0) process.exit(1);
