"use strict";

const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const test = require("node:test");

const exe = process.platform === "win32" ? "phone.exe" : "phone";

// Exercise the actual entry point from an unrelated cwd. Use the current
// Node runtime as a stand-in so no Rust build, network or phone is needed.
function launch(t, builds, override = false) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "phone launcher "));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const pkg = path.join(root, "project", "checkout");
  const wrapper = path.join(pkg, "bin", "phone.js");
  fs.mkdirSync(path.dirname(wrapper), { recursive: true });
  fs.copyFileSync(path.join(__dirname, "..", "bin", "phone.js"), wrapper);
  for (const dir of builds) {
    const dest = path.resolve(pkg, dir, exe);
    fs.mkdirSync(path.dirname(dest), { recursive: true });
    fs.copyFileSync(process.execPath, dest);
  }
  const env = {
    ...process.env,
    PHONE_CLI_CACHE_DIR: path.join(root, "empty-cache"),
    PHONE_CLI_BASE_URL: "http://127.0.0.1:1",
    PHONE_CLI_BIN: override ? process.execPath : "",
  };
  const result = spawnSync(process.execPath, [wrapper, "-p", "process.execPath"], {
    cwd: root, env, encoding: "utf8", timeout: 15000,
  });
  assert.equal(result.status, 0, result.stderr);
  return path.relative(fs.realpathSync(pkg), result.stdout.trim());
}

const release = "crates/target/release";
const debug = "crates/target/debug";
test("finds a debug-only checkout build", (t) => {
  assert.equal(launch(t, [debug]), path.join(debug, exe));
});
test("prefers the release build when both profiles exist", (t) => {
  assert.equal(launch(t, [release, debug]), path.join(release, exe));
});
test("a bundled binary still wins over a local build", (t) => {
  assert.equal(launch(t, ["bin", release]), path.join("bin", exe));
});
test("an explicit override still wins over the bundle", (t) => {
  assert.equal(path.basename(launch(t, ["bin"], true)), path.basename(process.execPath));
});

test("an installed package uses its cache, not an unrelated ancestor build", (t) => {
  const cache = "../../empty-cache";
  const ancestor = "../../crates/target/release";
  assert.equal(launch(t, [cache, ancestor]), path.join(cache, exe));
});
