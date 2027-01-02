"use strict";

const assert = require("node:assert/strict");
const { execFile, spawn, spawnSync } = require("node:child_process");
const { createHash } = require("node:crypto");
const { once } = require("node:events");
const fs = require("node:fs");
const http = require("node:http");
const os = require("node:os");
const path = require("node:path");
const test = require("node:test");
const zlib = require("node:zlib");

const {
  extractArchive,
  extractZipArchive,
  findSafeExtractedFile,
} = require("../bin/phone.js");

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

test("launches a bare PHONE_CLI_BIN filename relative to cwd", (t) => {
  const root = makeTempDir(t, "phone-relative-override-");
  const name = `local-override-${path.basename(root)}${process.platform === "win32" ? ".exe" : ""}`;
  const binary = path.join(root, name);
  fs.copyFileSync(process.execPath, binary);
  const wrapper = path.resolve(__dirname, "..", "bin", "phone.js");
  const result = spawnSync(process.execPath, [wrapper, "-p", "process.execPath"], {
    cwd: root,
    env: { ...process.env, PHONE_CLI_BIN: name },
    encoding: "utf8",
    timeout: 15000,
  });
  assert.equal(result.status, 0, result.stderr);
  assert.equal(fs.realpathSync(result.stdout.trim()), fs.realpathSync(binary));
});

test("an installed package uses its cache, not an unrelated ancestor build", (t) => {
  const cache = "../../empty-cache";
  const ancestor = "../../crates/target/release";
  assert.equal(launch(t, [cache, ancestor]), path.join(cache, exe));
});

function crc32(buf) {
  if (typeof zlib.crc32 === "function") {
    return zlib.crc32(buf) >>> 0;
  }
  let crc = 0xffffffff;
  for (let i = 0; i < buf.length; i += 1) {
    crc ^= buf[i];
    for (let k = 0; k < 8; k += 1) {
      crc = (crc & 1) !== 0 ? 0xedb88320 ^ (crc >>> 1) : crc >>> 1;
    }
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function buildZip(entries, { comment = "" } = {}) {
  const localParts = [];
  const cdParts = [];
  let offset = 0;

  for (const entry of entries) {
    const nameBuf = Buffer.isBuffer(entry.name) ? entry.name : Buffer.from(entry.name, "utf8");
    const rawData =
      entry.data === undefined
        ? Buffer.alloc(0)
        : Buffer.isBuffer(entry.data)
          ? entry.data
          : Buffer.from(entry.data);
    const method = entry.method === undefined ? 8 : entry.method;
    const compressed =
      entry.rawCompressed !== undefined
        ? entry.rawCompressed
        : method === 0
          ? rawData
          : zlib.deflateRawSync(rawData);
    const entryCrc = entry.crc32 === undefined ? crc32(rawData) : entry.crc32 >>> 0;
    const versionMadeBy = entry.versionMadeBy === undefined ? (3 << 8) | 20 : entry.versionMadeBy;
    const isDirName =
      !Buffer.isBuffer(entry.name) &&
      (entry.name.endsWith("/") || entry.name.endsWith("\\"));
    const defaultAttr = isDirName ? (0o040755 << 16) >>> 0 : (0o100644 << 16) >>> 0;
    const externalAttr = entry.externalAttr === undefined ? defaultAttr : entry.externalAttr >>> 0;
    const flags = (entry.flags || 0) | (entry.dataDescriptor ? 0x0008 : 0);

    const lfh = Buffer.alloc(30);
    lfh.writeUInt32LE(0x04034b50, 0);
    lfh.writeUInt16LE(20, 4);
    lfh.writeUInt16LE(flags, 6);
    lfh.writeUInt16LE(method, 8);
    lfh.writeUInt32LE(entry.dataDescriptor ? 0 : entryCrc, 14);
    lfh.writeUInt32LE(entry.dataDescriptor ? 0 : compressed.length, 18);
    lfh.writeUInt32LE(entry.dataDescriptor ? 0 : rawData.length, 22);
    lfh.writeUInt16LE(nameBuf.length, 26);
    lfh.writeUInt16LE(0, 28);

    const dd = entry.dataDescriptor ? Buffer.alloc(16) : Buffer.alloc(0);
    if (entry.dataDescriptor) {
      dd.writeUInt32LE(0x08074b50, 0);
      dd.writeUInt32LE(entryCrc, 4);
      dd.writeUInt32LE(compressed.length, 8);
      dd.writeUInt32LE(rawData.length, 12);
    }

    localParts.push(lfh, nameBuf, compressed, dd);

    const cd = Buffer.alloc(46);
    cd.writeUInt32LE(0x02014b50, 0);
    cd.writeUInt16LE(versionMadeBy, 4);
    cd.writeUInt16LE(20, 6);
    cd.writeUInt16LE(flags, 8);
    cd.writeUInt16LE(method, 10);
    cd.writeUInt32LE(entryCrc, 16);
    cd.writeUInt32LE(compressed.length, 20);
    cd.writeUInt32LE(rawData.length, 24);
    cd.writeUInt16LE(nameBuf.length, 28);
    cd.writeUInt16LE(0, 30);
    cd.writeUInt16LE(0, 32);
    cd.writeUInt16LE(0, 34);
    cd.writeUInt16LE(0, 36);
    cd.writeUInt32LE(externalAttr, 38);
    cd.writeUInt32LE(offset, 42);

    cdParts.push(cd, nameBuf);
    offset += lfh.length + nameBuf.length + compressed.length + dd.length;
  }

  const cdBuf = Buffer.concat(cdParts);
  const commentBuf = Buffer.from(comment, "utf8");
  const eocd = Buffer.alloc(22);
  eocd.writeUInt32LE(0x06054b50, 0);
  eocd.writeUInt16LE(0, 4);
  eocd.writeUInt16LE(0, 6);
  eocd.writeUInt16LE(entries.length, 8);
  eocd.writeUInt16LE(entries.length, 10);
  eocd.writeUInt32LE(cdBuf.length, 12);
  eocd.writeUInt32LE(offset, 16);
  eocd.writeUInt16LE(commentBuf.length, 20);

  return Buffer.concat([...localParts, cdBuf, eocd, commentBuf]);
}

function makeTempDir(t, prefix) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), prefix));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  return dir;
}

test("extracts DEFLATE zip with phone.exe and android-engine/classes.dex", (t) => {
  const root = makeTempDir(t, "phone-zip-deflate-");
  const destDir = path.join(root, "out");
  fs.mkdirSync(destDir);

  const binPayload = Buffer.from("MZ-fake-phone-exe-payload".repeat(32));
  const dexPayload = Buffer.from("dex\n035\0fake-android-engine".repeat(16));
  const zipBuf = buildZip(
    [
      {
        name: "android-engine/",
        method: 0,
        versionMadeBy: (3 << 8) | 20,
        externalAttr: (0o040755 << 16) >>> 0,
      },
      {
        name: "phone.exe",
        data: binPayload,
        method: 8,
        versionMadeBy: (3 << 8) | 20,
        externalAttr: (0o100755 << 16) >>> 0,
      },
      {
        name: "android-engine/classes.dex",
        data: dexPayload,
        method: 8,
        versionMadeBy: (3 << 8) | 20,
        externalAttr: (0o100644 << 16) >>> 0,
      },
    ],
    { comment: "release archive comment" },
  );
  const zipPath = path.join(root, "release.zip");
  fs.writeFileSync(zipPath, zipBuf);

  extractArchive(zipPath, destDir, "zip");

  const extractedBin = findSafeExtractedFile(destDir, ["phone.exe"]);
  const extractedDex = findSafeExtractedFile(destDir, ["android-engine", "classes.dex"]);
  assert.ok(extractedBin);
  assert.ok(extractedDex);
  assert.deepEqual(fs.readFileSync(extractedBin), binPayload);
  assert.deepEqual(fs.readFileSync(extractedDex), dexPayload);
});

test("extracts STORE zip including backslashes and data-descriptor entries", (t) => {
  const root = makeTempDir(t, "phone-zip-store-");
  const destDir = path.join(root, "out");
  fs.mkdirSync(destDir);

  const binPayload = Buffer.from("stored-phone-exe");
  const dexPayload = Buffer.from("stored-classes-dex");
  const zipBuf = buildZip([
    {
      name: "phone.exe",
      data: binPayload,
      method: 0,
      versionMadeBy: 20,
      externalAttr: 0,
      dataDescriptor: true,
    },
    {
      name: "android-engine\\classes.dex",
      data: dexPayload,
      method: 0,
      versionMadeBy: 20,
      externalAttr: 0,
    },
  ]);

  extractZipArchive(zipBuf, destDir);

  assert.deepEqual(
    fs.readFileSync(findSafeExtractedFile(destDir, ["phone.exe"])),
    binPayload,
  );
  assert.deepEqual(
    fs.readFileSync(findSafeExtractedFile(destDir, ["android-engine", "classes.dex"])),
    dexPayload,
  );
});

test("rejects corrupt and truncated zip archives with zip extraction failed", (t) => {
  const root = makeTempDir(t, "phone-zip-corrupt-");
  const destDir = path.join(root, "out");
  fs.mkdirSync(destDir);

  assert.throws(
    () => extractZipArchive(Buffer.from("not a zip"), destDir),
    /zip extraction failed: archive is truncated/,
  );

  assert.throws(
    () => extractZipArchive(Buffer.alloc(64, 0x41), destDir),
    /zip extraction failed: End of Central Directory record not found/,
  );

  const badDeflate = buildZip([
    {
      name: "phone.exe",
      data: "hello world",
      method: 8,
      rawCompressed: Buffer.from([0xff, 0xff, 0xff, 0xff]),
    },
  ]);
  assert.throws(
    () => extractZipArchive(badDeflate, destDir),
    /zip extraction failed: deflate error/,
  );

  const badCrc = buildZip([
    {
      name: "phone.exe",
      data: "hello world",
      method: 0,
      crc32: 0xdeadbeef,
    },
  ]);
  assert.throws(
    () => extractZipArchive(badCrc, destDir),
    /zip extraction failed: CRC-32 mismatch/,
  );
});

test("rejects zip-slip, absolute/drive paths, NUL names, and symlink entries without writing", (t) => {
  const unsafeCases = [
    { label: "parent traversal", entry: { name: "../evil.exe", data: "x", method: 0 } },
    { label: "nested traversal", entry: { name: "a/../../evil.exe", data: "x", method: 0 } },
    { label: "dot segment", entry: { name: "./phone.exe", data: "x", method: 0 } },
    { label: "leading slash", entry: { name: "/evil.exe", data: "x", method: 0 } },
    { label: "leading backslash", entry: { name: "\\evil.exe", data: "x", method: 0 } },
    { label: "Windows drive backslash", entry: { name: "C:\\evil.exe", data: "x", method: 0 } },
    { label: "Windows drive slash", entry: { name: "C:/evil.exe", data: "x", method: 0 } },
    {
      label: "NUL byte in name",
      entry: { name: Buffer.from("phone\0.exe", "utf8"), data: "x", method: 0 },
    },
    {
      label: "Unix symlink entry",
      entry: {
        name: "phone.exe",
        data: "/etc/passwd",
        method: 0,
        versionMadeBy: (3 << 8) | 20,
        externalAttr: (0o120777 << 16) >>> 0,
      },
    },
  ];

  for (const { label, entry } of unsafeCases) {
    const root = makeTempDir(t, "phone-zip-unsafe-");
    const destDir = path.join(root, "out");
    fs.mkdirSync(destDir);

    const zipBuf = buildZip([
      { name: "benign.txt", data: "should-not-be-written", method: 0 },
      entry,
    ]);

    assert.throws(
      () => extractZipArchive(zipBuf, destDir),
      /zip extraction failed:/,
      `expected rejection for ${label}`,
    );
    assert.deepEqual(
      fs.readdirSync(destDir),
      [],
      `expected nothing written inside destDir for ${label}`,
    );
    assert.equal(
      fs.existsSync(path.join(root, "evil.exe")),
      false,
      `expected nothing written outside destDir for ${label}`,
    );
  }
});

test("rejects pre-existing symlink directory inside destination", (t) => {
  const root = makeTempDir(t, "phone-zip-symlink-dir-");
  const outside = path.join(root, "outside");
  const destDir = path.join(root, "out");
  fs.mkdirSync(outside);
  fs.mkdirSync(destDir);
  fs.symlinkSync(outside, path.join(destDir, "android-engine"));

  const zipBuf = buildZip([
    { name: "android-engine/classes.dex", data: "escape", method: 0 },
  ]);

  assert.throws(
    () => extractZipArchive(zipBuf, destDir),
    /zip extraction failed: refusing non-directory or symlink path/,
  );
  assert.equal(fs.existsSync(path.join(outside, "classes.dex")), false);
});

async function runDownloadCheck(t, archiveBuf, beforeArchive = async () => {}) {
  const root = makeTempDir(t, "phone-zip-e2e-");
  const cacheDir = path.join(root, "cache");
  const archiveName = "phone-cli-v0.7.7-x86_64-pc-windows-msvc.zip";
  const sha = createHash("sha256").update(archiveBuf).digest("hex");
  const checksums = `${sha}  ${archiveName}\n`;

  const server = http.createServer(async (req, res) => {
    if (req.url === `/v0.7.7/${archiveName}`) {
      await beforeArchive(cacheDir);
      res.writeHead(200, { "content-type": "application/zip" });
      res.end(archiveBuf);
      return;
    }
    if (req.url === "/v0.7.7/SHA256SUMS.txt") {
      res.writeHead(200, { "content-type": "text/plain" });
      res.end(checksums);
      return;
    }
    res.writeHead(404);
    res.end("not found");
  });

  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  t.after(() => new Promise((resolve) => server.close(resolve)));

  const { port } = server.address();
  const wrapper = path.join(__dirname, "..", "bin", "phone.js");
  const script = `
    const { ensureDownloadedBinary } = require(${JSON.stringify(wrapper)});
    ensureDownloadedBinary({
      key: "win32-x64",
      triple: "x86_64-pc-windows-msvc",
      ext: "zip",
      bin: "phone.exe",
      prebuilt: true,
    }).then((p) => {
      process.stdout.write(p);
    }).catch((err) => {
      process.stderr.write(err && err.message ? err.message : String(err));
      process.exit(1);
    });
  `;

  return new Promise((resolve) => {
    execFile(
      process.execPath,
      ["-e", script],
      {
        env: {
          ...process.env,
          PHONE_CLI_VERSION: "0.7.7",
          PHONE_CLI_BASE_URL: `http://127.0.0.1:${port}`,
          PHONE_CLI_CACHE_DIR: cacheDir,
        },
        encoding: "utf8",
        timeout: 15000,
      },
      (err, stdout, stderr) => {
        resolve({
          code: err ? err.code : 0,
          stdout: stdout || "",
          stderr: stderr || "",
          cacheDir,
        });
      },
    );
  });
}

test("end-to-end Windows archive download extracts phone.exe and classes.dex cleanly", async (t) => {
  const binPayload = Buffer.from("MZ-windows-binary-content");
  const dexPayload = Buffer.from("dex-payload-content");
  const zipBuf = buildZip([
    {
      name: "phone.exe",
      data: binPayload,
      method: 8,
      versionMadeBy: (3 << 8) | 20,
      externalAttr: (0o100755 << 16) >>> 0,
    },
    {
      name: "android-engine/classes.dex",
      data: dexPayload,
      method: 8,
      versionMadeBy: (3 << 8) | 20,
      externalAttr: (0o100644 << 16) >>> 0,
    },
  ]);

  const res = await runDownloadCheck(t, zipBuf);
  assert.equal(res.code, 0, res.stderr);
  assert.equal(res.stdout, path.join(res.cacheDir, "phone.exe"));
  assert.deepEqual(fs.readFileSync(path.join(res.cacheDir, "phone.exe")), binPayload);
  assert.deepEqual(
    fs.readFileSync(path.join(res.cacheDir, "android-engine", "classes.dex")),
    dexPayload,
  );
});

test("end-to-end download distinguishes corrupt zip from missing phone.exe", async (t) => {
  const corruptRes = await runDownloadCheck(t, Buffer.from("corrupt-zip-bytes-not-a-valid-archive"));
  assert.notEqual(corruptRes.code, 0);
  assert.match(corruptRes.stderr, /zip extraction failed:/);
  assert.doesNotMatch(corruptRes.stderr, /did not contain phone\.exe/);

  const missingBinZip = buildZip([{ name: "README.txt", data: "no binary here", method: 8 }]);
  const missingRes = await runDownloadCheck(t, missingBinZip);
  assert.notEqual(missingRes.code, 0);
  assert.match(
    missingRes.stderr,
    /Archive phone-cli-v0\.7\.7-x86_64-pc-windows-msvc\.zip did not contain phone\.exe/,
  );
});

test("uses the binary another launcher installed and started during the download", async (t) => {
  const zipBuf = buildZip([{ name: "phone.exe", data: "MZ-windows-binary-content", method: 8 }]);
  let running;
  let stopped;
  try {
    const res = await runDownloadCheck(t, zipBuf, async (cacheDir) => {
      const installed = path.join(cacheDir, "phone.exe");
      fs.mkdirSync(cacheDir, { recursive: true });
      fs.copyFileSync(process.execPath, installed);
      running = spawn(installed, ["-e", "setInterval(() => {}, 1000)"], { stdio: "ignore" });
      stopped = new Promise((resolve) => {
        running.once("exit", resolve);
        running.once("error", resolve);
      });
      await once(running, "spawn");
    });
    assert.equal(res.code, 0, res.stderr);
    assert.equal(res.stdout, path.join(res.cacheDir, "phone.exe"));
    assert.deepEqual(fs.readdirSync(res.cacheDir), ["phone.exe"]);
  } finally {
    if (running) {
      running.kill();
      await stopped;
    }
  }
});

test("uses an installed binary when the Android helper cannot be replaced", async (t) => {
  const zipBuf = buildZip([
    { name: "phone.exe", data: "MZ-windows-binary-content", method: 8 },
    { name: "android-engine/classes.dex", data: "dex-payload-content", method: 8 },
  ]);
  const res = await runDownloadCheck(t, zipBuf, async (cacheDir) => {
    // A directory at the destination makes the rename fail on every platform.
    fs.mkdirSync(path.join(cacheDir, "android-engine", "classes.dex"), { recursive: true });
    fs.writeFileSync(path.join(cacheDir, "phone.exe"), "installed by another launcher");
  });
  assert.equal(res.code, 0, res.stderr);
  assert.equal(res.stdout, path.join(res.cacheDir, "phone.exe"));
});

test("still reports a failed install when no usable binary exists", async (t) => {
  const zipBuf = buildZip([{ name: "phone.exe", data: "MZ-windows-binary-content", method: 8 }]);
  const res = await runDownloadCheck(t, zipBuf, async (cacheDir) => {
    fs.mkdirSync(path.join(cacheDir, "phone.exe"), { recursive: true });
  });
  assert.notEqual(res.code, 0);
  assert.match(res.stderr, /rename/);
});
