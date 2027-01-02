#!/usr/bin/env node
"use strict";

const { spawnSync } = require("node:child_process");
const { createHash, randomBytes } = require("node:crypto");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const zlib = require("node:zlib");

const RAW_VERSION_OVERRIDE =
  process.env.PHONE_CLI_VERSION && process.env.PHONE_CLI_VERSION.trim();
const RAW_BASE_URL_OVERRIDE =
  process.env.PHONE_CLI_BASE_URL && process.env.PHONE_CLI_BASE_URL.trim();
const DEFAULT_BINARY_VERSION = "0.7.11";
const VERSION = RAW_VERSION_OVERRIDE || DEFAULT_BINARY_VERSION;
const REPO_BASE =
  RAW_BASE_URL_OVERRIDE ||
  "https://github.com/lusor-ai/phone-cli/releases/download";
const HAS_CUSTOM_RELEASE_OVERRIDE = Boolean(
  RAW_VERSION_OVERRIDE || RAW_BASE_URL_OVERRIDE,
);
const SOURCE_BUILD_CMD =
  "git clone https://github.com/lusor-ai/phone-cli && cd phone-cli/crates && cargo build --release -p phone-cli";

const TARGET_MAP = {
  "darwin-arm64": {
    triple: "aarch64-apple-darwin",
    ext: "tar.gz",
    bin: "phone",
    prebuilt: true,
  },
  "darwin-x64": {
    triple: "x86_64-apple-darwin",
    ext: "tar.gz",
    bin: "phone",
    prebuilt: true,
  },
  "linux-x64": {
    triple: "x86_64-unknown-linux-gnu",
    ext: "tar.gz",
    bin: "phone",
    prebuilt: true,
  },
  "linux-arm64": {
    triple: "aarch64-unknown-linux-gnu",
    ext: "tar.gz",
    bin: "phone",
    prebuilt: false,
  },
  "win32-x64": {
    triple: "x86_64-pc-windows-msvc",
    ext: "zip",
    bin: "phone.exe",
    prebuilt: true,
  },
};

function fileExists(p) {
  try {
    return fs.statSync(p).isFile();
  } catch {
    return false;
  }
}

function dirExists(p) {
  try {
    return fs.statSync(p).isDirectory();
  } catch {
    return false;
  }
}

function findSafeExtractedFile(rootDir, segments) {
  let realRoot;
  try {
    realRoot = fs.realpathSync(rootDir);
  } catch {
    return null;
  }

  let cur = rootDir;
  for (let i = 0; i < segments.length; i += 1) {
    const seg = segments[i];
    if (!seg || seg === "." || seg === ".." || seg.includes("/") || seg.includes("\\")) {
      return null;
    }
    cur = path.join(cur, seg);
    let st;
    try {
      st = fs.lstatSync(cur);
    } catch {
      return null;
    }
    if (st.isSymbolicLink()) {
      return null;
    }
    const isLast = i === segments.length - 1;
    if (isLast ? !st.isFile() : !st.isDirectory()) {
      return null;
    }
  }

  let realFile;
  try {
    realFile = fs.realpathSync(cur);
  } catch {
    return null;
  }
  const expectedRel = path.join(...segments);
  const actualRel = path.relative(realRoot, realFile);
  if (actualRel !== expectedRel || actualRel.startsWith("..") || path.isAbsolute(actualRel)) {
    return null;
  }
  return cur;
}

function installOptionalAndroidDex(tmpDir, cacheRoot) {
  const extractedDex = findSafeExtractedFile(tmpDir, ["android-engine", "classes.dex"]);
  if (!extractedDex) {
    return;
  }

  const dexDir = path.join(cacheRoot, "android-engine");
  let dexDirExists = false;
  try {
    const st = fs.lstatSync(dexDir);
    if (st.isSymbolicLink() || !st.isDirectory()) {
      throw new Error(`Refusing to install android-engine into non-directory or symlink: ${dexDir}`);
    }
    dexDirExists = true;
  } catch (err) {
    if (!err || err.code !== "ENOENT") {
      throw err;
    }
  }
  if (!dexDirExists) {
    fs.mkdirSync(dexDir, { recursive: true, mode: 0o755 });
  }
  const data = fs.readFileSync(extractedDex);
  const tmpPath = path.join(dexDir, `.classes.dex.${randomBytes(6).toString("hex")}.tmp`);
  const destPath = path.join(dexDir, "classes.dex");
  const flags =
    fs.constants.O_WRONLY |
    fs.constants.O_CREAT |
    fs.constants.O_EXCL |
    (fs.constants.O_NOFOLLOW || 0);
  let fd;
  let createdTmp = false;
  try {
    fd = fs.openSync(tmpPath, flags, 0o644);
    createdTmp = true;
    fs.writeFileSync(fd, data);
    if (process.platform !== "win32") {
      fs.fchmodSync(fd, 0o644);
    }
    fs.closeSync(fd);
    fd = undefined;
    const destDirStat = fs.lstatSync(dexDir);
    if (destDirStat.isSymbolicLink() || !destDirStat.isDirectory()) {
      throw new Error(`Refusing to install android-engine into non-directory or symlink: ${dexDir}`);
    }
    fs.renameSync(tmpPath, destPath);
  } catch (err) {
    if (fd !== undefined) {
      try {
        fs.closeSync(fd);
      } catch {}
    }
    if (createdTmp) {
      fs.rmSync(tmpPath, { force: true });
    }
    throw err;
  }
}

function resolvePlatformTarget() {
  const key = `${process.platform}-${process.arch}`;
  const target = TARGET_MAP[key];
  if (!target) {
    throw new Error(
      `Unsupported platform ${key}. Supported targets: ${Object.keys(TARGET_MAP).join(", ")}.`,
    );
  }
  return { key, ...target };
}

function findLocalBinary(binName) {
  const override = process.env.PHONE_CLI_BIN && process.env.PHONE_CLI_BIN.trim();
  if (override) {
    if (!fileExists(override)) {
      throw new Error(`PHONE_CLI_BIN does not point to an existing file: ${override}`);
    }
    return path.basename(override) === override ? path.resolve(override) : override;
  }

  const pkgDir = path.resolve(__dirname, "..");
  const candidates = [
    path.join(pkgDir, "bin", binName),
    path.resolve(pkgDir, "crates", "target", "release", binName),
    path.resolve(pkgDir, "crates", "target", "debug", binName),
  ];

  for (const candidate of candidates) {
    if (fileExists(candidate)) {
      return candidate;
    }
  }
  return null;
}

async function fetchBuffer(url) {
  const res = await fetch(url, { redirect: "follow" });
  if (!res.ok) {
    throw new Error(`Download failed (${res.status} ${res.statusText}): ${url}`);
  }
  const ab = await res.arrayBuffer();
  return Buffer.from(ab);
}

function parseExpectedSha256(checksumsText, archiveName) {
  for (const rawLine of checksumsText.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line || line.startsWith("#")) continue;
    const match = /^([0-9a-fA-F]{64})\s+\*?(.+)$/.exec(line);
    if (!match) continue;
    const [, hash, file] = match;
    if (file === archiveName || path.basename(file) === archiveName) {
      return hash.toLowerCase();
    }
  }
  throw new Error(`Missing SHA-256 entry for ${archiveName} in SHA256SUMS.txt`);
}

const ZIP_EOCD_SIG = 0x06054b50;
const ZIP_CD_SIG = 0x02014b50;
const ZIP_LFH_SIG = 0x04034b50;
const ZIP_ZIP64_LOCATOR_SIG = 0x07064b50;
const ZIP_MAX_COMMENT_BYTES = 65535;
const ZIP_MAX_ENTRY_BYTES = 256 * 1024 * 1024;
const ZIP_MAX_TOTAL_BYTES = 512 * 1024 * 1024;
const ZIP_MAX_ENTRIES = 10000;

let crc32Table = null;

class UnsupportedZipFeatureError extends Error {
  constructor(message) {
    super(message);
    this.name = "UnsupportedZipFeatureError";
  }
}

function computeCrc32(buf) {
  if (typeof zlib.crc32 === "function") {
    return zlib.crc32(buf) >>> 0;
  }
  if (!crc32Table) {
    crc32Table = new Uint32Array(256);
    for (let i = 0; i < 256; i += 1) {
      let c = i;
      for (let k = 0; k < 8; k += 1) {
        c = (c & 1) !== 0 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
      }
      crc32Table[i] = c >>> 0;
    }
  }
  let crc = 0xffffffff;
  for (let i = 0; i < buf.length; i += 1) {
    crc = crc32Table[(crc ^ buf[i]) & 0xff] ^ (crc >>> 8);
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function findZipEocd(buf) {
  if (buf.length < 22) {
    throw new Error("zip extraction failed: archive is truncated");
  }
  const minOffset = Math.max(0, buf.length - 22 - ZIP_MAX_COMMENT_BYTES);
  for (let offset = buf.length - 22; offset >= minOffset; offset -= 1) {
    if (buf.readUInt32LE(offset) !== ZIP_EOCD_SIG) {
      continue;
    }
    const commentLen = buf.readUInt16LE(offset + 20);
    if (offset + 22 + commentLen === buf.length) {
      return offset;
    }
  }
  throw new Error("zip extraction failed: End of Central Directory record not found");
}

function parseSafeZipEntrySegments(rawNameBuf, isDir) {
  if (rawNameBuf.length === 0 || rawNameBuf.includes(0)) {
    throw new Error("zip extraction failed: unsafe empty or NUL entry name");
  }
  const rawName = rawNameBuf.toString("utf8");
  if (rawName.startsWith("/") || rawName.startsWith("\\") || /^[a-zA-Z]:/.test(rawName)) {
    throw new Error(`zip extraction failed: refusing unsafe absolute or drive path: ${rawName}`);
  }
  const normalized = rawName.replace(/\\/g, "/");
  const trimmed = isDir && normalized.endsWith("/") ? normalized.slice(0, -1) : normalized;
  if (!trimmed) {
    throw new Error(`zip extraction failed: refusing empty entry path: ${rawName}`);
  }
  const segments = trimmed.split("/");
  for (const seg of segments) {
    if (!seg || seg === "." || seg === ".." || seg.includes(":")) {
      throw new Error(`zip extraction failed: refusing unsafe entry path: ${rawName}`);
    }
  }
  return { rawName, segments };
}

function ensureSafeDestDir(destDir, realDest, segments) {
  let cur = destDir;
  for (const seg of segments) {
    cur = path.join(cur, seg);
    let exists = false;
    try {
      const st = fs.lstatSync(cur);
      if (st.isSymbolicLink() || !st.isDirectory()) {
        throw new Error(`zip extraction failed: refusing non-directory or symlink path: ${cur}`);
      }
      exists = true;
    } catch (err) {
      if (!err || err.code !== "ENOENT") {
        throw err;
      }
    }
    if (!exists) {
      fs.mkdirSync(cur, { mode: 0o755 });
    }
    const realCur = fs.realpathSync(cur);
    const rel = path.relative(realDest, realCur);
    if (!rel || rel.startsWith("..") || path.isAbsolute(rel)) {
      throw new Error(`zip extraction failed: extracted path escapes destination: ${cur}`);
    }
  }
  return cur;
}

function parseZipEntries(buf) {
  const eocdOffset = findZipEocd(buf);
  const diskNumber = buf.readUInt16LE(eocdOffset + 4);
  const cdStartDisk = buf.readUInt16LE(eocdOffset + 6);
  const entriesOnDisk = buf.readUInt16LE(eocdOffset + 8);
  const totalEntries = buf.readUInt16LE(eocdOffset + 10);
  const cdSize = buf.readUInt32LE(eocdOffset + 12);
  const cdOffset = buf.readUInt32LE(eocdOffset + 16);

  const hasZip64Locator =
    eocdOffset >= 20 && buf.readUInt32LE(eocdOffset - 20) === ZIP_ZIP64_LOCATOR_SIG;
  if (
    hasZip64Locator ||
    diskNumber === 0xffff ||
    cdStartDisk === 0xffff ||
    entriesOnDisk === 0xffff ||
    totalEntries === 0xffff ||
    cdSize === 0xffffffff ||
    cdOffset === 0xffffffff
  ) {
    throw new UnsupportedZipFeatureError("ZIP64 archives are not supported natively");
  }
  if (diskNumber !== 0 || cdStartDisk !== 0 || entriesOnDisk !== totalEntries) {
    throw new Error("zip extraction failed: multi-disk archives are not supported");
  }
  if (totalEntries > ZIP_MAX_ENTRIES) {
    throw new Error(`zip extraction failed: archive exceeds ${ZIP_MAX_ENTRIES} entries`);
  }
  if (cdOffset > eocdOffset || cdSize > eocdOffset - cdOffset) {
    throw new Error("zip extraction failed: Central Directory exceeds archive bounds");
  }

  const cdEnd = cdOffset + cdSize;
  const entries = [];
  let pos = cdOffset;
  let totalUncompressed = 0;

  for (let i = 0; i < totalEntries; i += 1) {
    if (pos + 46 > cdEnd || buf.readUInt32LE(pos) !== ZIP_CD_SIG) {
      throw new Error("zip extraction failed: corrupt Central Directory header");
    }
    const versionMadeBy = buf.readUInt16LE(pos + 4);
    const flags = buf.readUInt16LE(pos + 8);
    const compressionMethod = buf.readUInt16LE(pos + 10);
    const crc32 = buf.readUInt32LE(pos + 16);
    const compressedSize = buf.readUInt32LE(pos + 20);
    const uncompressedSize = buf.readUInt32LE(pos + 24);
    const nameLen = buf.readUInt16LE(pos + 28);
    const extraLen = buf.readUInt16LE(pos + 30);
    const commentLen = buf.readUInt16LE(pos + 32);
    const externalAttr = buf.readUInt32LE(pos + 38);
    const localHeaderOffset = buf.readUInt32LE(pos + 42);

    const recordEnd = pos + 46 + nameLen + extraLen + commentLen;
    if (recordEnd > cdEnd) {
      throw new Error("zip extraction failed: Central Directory entry is truncated");
    }
    if ((flags & 0x0001) !== 0) {
      throw new UnsupportedZipFeatureError("encrypted ZIP entries are not supported natively");
    }
    if (
      compressedSize === 0xffffffff ||
      uncompressedSize === 0xffffffff ||
      localHeaderOffset === 0xffffffff
    ) {
      throw new UnsupportedZipFeatureError("ZIP64 entry fields are not supported natively");
    }
    if (compressionMethod !== 0 && compressionMethod !== 8) {
      throw new UnsupportedZipFeatureError(
        `unsupported ZIP compression method ${compressionMethod}`,
      );
    }

    const rawNameBuf = buf.subarray(pos + 46, pos + 46 + nameLen);
    const hostOs = versionMadeBy >> 8;
    const isUnixHost = hostOs === 3 || hostOs === 19;
    const unixMode = isUnixHost ? externalAttr >>> 16 : 0;
    const unixType = unixMode & 0o170000;
    if (unixType === 0o120000) {
      throw new Error(
        `zip extraction failed: refusing symlink entry: ${rawNameBuf.toString("utf8")}`,
      );
    }
    if (unixType !== 0 && unixType !== 0o100000 && unixType !== 0o040000) {
      throw new Error(
        `zip extraction failed: refusing special file entry: ${rawNameBuf.toString("utf8")}`,
      );
    }

    const isDosDir = (hostOs === 0 || hostOs === 10) && (externalAttr & 0x10) !== 0;
    const rawPreview = rawNameBuf.toString("utf8");
    const isDir =
      rawPreview.endsWith("/") ||
      rawPreview.endsWith("\\") ||
      unixType === 0o040000 ||
      isDosDir;
    const { rawName, segments } = parseSafeZipEntrySegments(rawNameBuf, isDir);

    if (isDir && uncompressedSize !== 0) {
      throw new Error(`zip extraction failed: directory entry has non-zero payload: ${rawName}`);
    }
    if (uncompressedSize > ZIP_MAX_ENTRY_BYTES) {
      throw new Error(`zip extraction failed: entry exceeds size limit: ${rawName}`);
    }
    totalUncompressed += uncompressedSize;
    if (totalUncompressed > ZIP_MAX_TOTAL_BYTES) {
      throw new Error("zip extraction failed: archive exceeds total extracted size limit");
    }

    entries.push({
      rawName,
      rawNameBuf,
      segments,
      isDir,
      compressionMethod,
      crc32,
      compressedSize,
      uncompressedSize,
      localHeaderOffset,
      fileMode: isUnixHost && (unixMode & 0o111) !== 0 ? 0o755 : 0o644,
    });
    pos = recordEnd;
  }

  if (pos !== cdEnd) {
    throw new Error("zip extraction failed: Central Directory length mismatch");
  }
  return entries;
}

function extractZipArchive(archivePathOrBuf, destDir) {
  let buf;
  if (Buffer.isBuffer(archivePathOrBuf)) {
    buf = archivePathOrBuf;
  } else {
    try {
      buf = fs.readFileSync(archivePathOrBuf);
    } catch (err) {
      throw new Error(`zip extraction failed: could not read archive: ${err.message}`);
    }
  }

  // INVARIANT: Validate every Central Directory entry before touching the filesystem.
  const entries = parseZipEntries(buf);

  let realDest;
  try {
    const destStat = fs.lstatSync(destDir);
    if (destStat.isSymbolicLink() || !destStat.isDirectory()) {
      throw new Error(`zip extraction failed: destination is not a real directory: ${destDir}`);
    }
    realDest = fs.realpathSync(destDir);
  } catch (err) {
    if (err && err.message && err.message.startsWith("zip extraction failed:")) {
      throw err;
    }
    throw new Error(`zip extraction failed: invalid destination directory: ${err.message}`);
  }

  const writeFlags =
    fs.constants.O_WRONLY |
    fs.constants.O_CREAT |
    fs.constants.O_TRUNC |
    (fs.constants.O_NOFOLLOW || 0);

  for (const entry of entries) {
    const lh = entry.localHeaderOffset;
    if (lh + 30 > buf.length || buf.readUInt32LE(lh) !== ZIP_LFH_SIG) {
      throw new Error(`zip extraction failed: corrupt Local File Header for ${entry.rawName}`);
    }
    const lfhMethod = buf.readUInt16LE(lh + 8);
    if (lfhMethod !== entry.compressionMethod) {
      throw new Error(`zip extraction failed: header compression mismatch for ${entry.rawName}`);
    }
    const lfhNameLen = buf.readUInt16LE(lh + 26);
    const lfhExtraLen = buf.readUInt16LE(lh + 28);
    const nameEnd = lh + 30 + lfhNameLen;
    const dataStart = nameEnd + lfhExtraLen;
    if (dataStart > buf.length || entry.compressedSize > buf.length - dataStart) {
      throw new Error(`zip extraction failed: truncated entry data for ${entry.rawName}`);
    }
    if (!buf.subarray(lh + 30, nameEnd).equals(entry.rawNameBuf)) {
      throw new Error(`zip extraction failed: header filename mismatch for ${entry.rawName}`);
    }

    if (entry.isDir) {
      ensureSafeDestDir(destDir, realDest, entry.segments);
      continue;
    }

    const compressedData = buf.subarray(dataStart, dataStart + entry.compressedSize);
    let content;
    if (entry.compressionMethod === 0) {
      if (entry.compressedSize !== entry.uncompressedSize) {
        throw new Error(`zip extraction failed: stored size mismatch for ${entry.rawName}`);
      }
      content = compressedData;
    } else {
      try {
        content = zlib.inflateRawSync(compressedData, {
          maxOutputLength: Math.min(entry.uncompressedSize + 1, ZIP_MAX_ENTRY_BYTES),
        });
      } catch (err) {
        throw new Error(`zip extraction failed: deflate error for ${entry.rawName}: ${err.message}`);
      }
      if (content.length !== entry.uncompressedSize) {
        throw new Error(`zip extraction failed: uncompressed size mismatch for ${entry.rawName}`);
      }
    }

    if (computeCrc32(content) !== entry.crc32) {
      throw new Error(`zip extraction failed: CRC-32 mismatch for ${entry.rawName}`);
    }

    ensureSafeDestDir(destDir, realDest, entry.segments.slice(0, -1));
    const targetPath = path.join(destDir, ...entry.segments);
    try {
      const existing = fs.lstatSync(targetPath);
      if (existing.isSymbolicLink() || !existing.isFile()) {
        throw new Error(
          `zip extraction failed: refusing to overwrite non-file entry: ${targetPath}`,
        );
      }
    } catch (err) {
      if (!err || err.code !== "ENOENT") {
        throw err;
      }
    }

    let fd;
    try {
      fd = fs.openSync(targetPath, writeFlags, entry.fileMode);
      fs.writeFileSync(fd, content);
    } finally {
      if (fd !== undefined) {
        fs.closeSync(fd);
      }
    }

    const realTarget = fs.realpathSync(targetPath);
    const expectedRel = path.join(...entry.segments);
    const actualRel = path.relative(realDest, realTarget);
    if (actualRel !== expectedRel || actualRel.startsWith("..") || path.isAbsolute(actualRel)) {
      throw new Error(`zip extraction failed: extracted file escapes destination: ${targetPath}`);
    }
  }
}

function extractArchive(archivePath, destDir, ext) {
  if (ext === "tar.gz") {
    const res = spawnSync("tar", ["--no-same-owner", "-xzf", archivePath, "-C", destDir], {
      stdio: "pipe",
      encoding: "utf8",
    });
    if (res.error) {
      throw new Error(`tar extraction failed: ${res.error.message}`);
    }
    if (res.status !== 0) {
      throw new Error(
        `tar extraction failed: ${(res.stderr || res.stdout || "").trim() || `exit code ${res.status}`}`,
      );
    }
    return;
  }

  try {
    extractZipArchive(archivePath, destDir);
    return;
  } catch (err) {
    if (!(err instanceof UnsupportedZipFeatureError)) {
      throw err;
    }
    if (process.platform !== "win32") {
      throw new Error(`zip extraction failed: ${err.message}`);
    }

    const psCmd = `$ProgressPreference = 'SilentlyContinue'; $ErrorActionPreference = 'Stop'; Expand-Archive -LiteralPath '${archivePath.replace(/'/g, "''")}' -DestinationPath '${destDir.replace(/'/g, "''")}' -Force`;
    const res = spawnSync("powershell", ["-NoProfile", "-Command", psCmd], {
      stdio: "pipe",
      encoding: "utf8",
    });
    if (res.error) {
      throw new Error(`zip extraction failed: ${res.error.message}`);
    }
    const stderr = (res.stderr || "").trim();
    if (res.status !== 0 || stderr) {
      throw new Error(
        `zip extraction failed: ${stderr || (res.stdout || "").trim() || `exit code ${res.status}`}`,
      );
    }
    const archiveResolved = path.resolve(archivePath);
    const extractedEntries = fs
      .readdirSync(destDir)
      .filter((name) => path.resolve(destDir, name) !== archiveResolved);
    if (extractedEntries.length === 0) {
      throw new Error(
        `zip extraction failed: PowerShell Expand-Archive extracted no files (${err.message})`,
      );
    }
  }
}

async function ensureDownloadedBinary(target) {
  const cacheRoot =
    process.env.PHONE_CLI_CACHE_DIR ||
    path.join(os.homedir(), ".phone-cli", "bin", VERSION, target.key);
  const cachedBin = path.join(cacheRoot, target.bin);
  if (fileExists(cachedBin)) {
    return cachedBin;
  }

  const tag = VERSION.startsWith("v") ? VERSION : `v${VERSION}`;
  if (!target.prebuilt && !HAS_CUSTOM_RELEASE_OVERRIDE) {
    throw new Error(
      `No prebuilt ${tag} binary archive is published for ${target.key} (${target.triple}). Build from source with Rust:\n  ${SOURCE_BUILD_CMD}\nThen run the binary directly or set PHONE_CLI_BIN to its path, or run \`npx -y lusor-ai\` as a Node.js alternative.`,
    );
  }
  const archiveName = `phone-cli-${tag}-${target.triple}.${target.ext}`;
  const baseUrl = REPO_BASE.replace(/\/+$/, "");
  const archiveUrl = `${baseUrl}/${tag}/${archiveName}`;
  const checksumsUrl = `${baseUrl}/${tag}/SHA256SUMS.txt`;

  const [archiveBuf, checksumsBuf] = await Promise.all([
    fetchBuffer(archiveUrl),
    fetchBuffer(checksumsUrl),
  ]);

  const expected = parseExpectedSha256(checksumsBuf.toString("utf8"), archiveName);
  const actual = createHash("sha256").update(archiveBuf).digest("hex");
  if (actual !== expected) {
    throw new Error(
      `SHA-256 mismatch for ${archiveName}: expected ${expected}, got ${actual}`,
    );
  }

  fs.mkdirSync(cacheRoot, { recursive: true, mode: 0o700 });
  const tmpDir = fs.mkdtempSync(path.join(cacheRoot, ".extract-"));
  const archivePath = path.join(tmpDir, archiveName);

  try {
    fs.writeFileSync(archivePath, archiveBuf);
    extractArchive(archivePath, tmpDir, target.ext);

    const extractedBin = findSafeExtractedFile(tmpDir, [target.bin]);
    if (!extractedBin) {
      throw new Error(`Archive ${archiveName} did not contain ${target.bin}`);
    }
    try {
      installOptionalAndroidDex(tmpDir, cacheRoot);
      if (process.platform !== "win32") {
        fs.chmodSync(extractedBin, 0o755);
      }
      fs.renameSync(extractedBin, cachedBin);
    } catch (err) {
      // Windows cannot replace a running executable or a locked file. If another
      // launcher finished installing while this one was downloading, use that copy.
      if (!fileExists(cachedBin)) {
        throw err;
      }
    }
    return cachedBin;
  } finally {
    try {
      fs.rmSync(tmpDir, { recursive: true, force: true });
    } catch {
      // Windows antivirus can briefly lock a newly extracted file. A leftover
      // temporary directory must not fail the launch or hide the original error.
    }
  }
}

async function main() {
  const target = resolvePlatformTarget();
  const binPath = findLocalBinary(target.bin) || (await ensureDownloadedBinary(target));

  const bundledSkillsDir = path.join(__dirname, "..", "skills", "phone");
  const hasExplicitSkillsDir = Boolean(
    process.env.PHONE_CLI_SKILLS_DIR && process.env.PHONE_CLI_SKILLS_DIR.trim(),
  );
  const env =
    hasExplicitSkillsDir || !dirExists(bundledSkillsDir)
      ? process.env
      : { ...process.env, PHONE_CLI_SKILLS_DIR: bundledSkillsDir };

  const res = spawnSync(binPath, process.argv.slice(2), {
    stdio: "inherit",
    env,
  });

  if (res.error) {
    console.error(`phone-cli: failed to launch ${binPath}: ${res.error.message}`);
    process.exit(1);
  }
  if (res.signal) {
    process.kill(process.pid, res.signal);
  }
  process.exit(res.status === null ? 1 : res.status);
}

if (require.main === module) {
  main().catch((err) => {
    console.error(`phone-cli: ${err && err.message ? err.message : String(err)}`);
    process.exit(1);
  });
}

module.exports = {
  extractArchive,
  extractZipArchive,
  findSafeExtractedFile,
  ensureDownloadedBinary,
};
