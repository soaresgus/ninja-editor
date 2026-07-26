/**
 * Prepares the Ollama binary as a Tauri sidecar:
 * src-tauri/binaries/ollama-<target-triple>[.exe]
 *
 * Priority:
 * 1. Already prepared sidecar
 * 2. Copy from a local Ollama install (PATH / LocalAppData)
 * 3. Download platform archive from GitHub releases
 */
import { execFileSync, execSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import https from "node:https";
import http from "node:http";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(__dirname, "..");
const binariesDir = path.join(root, "src-tauri", "binaries");
const isWin = process.platform === "win32";
const ext = isWin ? ".exe" : "";

const OLLAMA_VERSION = process.env.OLLAMA_VERSION || "v0.32.4";

function hostTriple() {
  return execSync("rustc --print host-tuple", { encoding: "utf8" }).trim();
}

function sidecarPath(triple) {
  return path.join(binariesDir, `ollama-${triple}${ext}`);
}

function followDownload(url, dest) {
  return new Promise((resolve, reject) => {
    const file = fs.createWriteStream(dest);
    const get = url.startsWith("https") ? https.get : http.get;

    const request = get(url, (res) => {
      if (
        res.statusCode >= 300 &&
        res.statusCode < 400 &&
        res.headers.location
      ) {
        file.close();
        fs.unlinkSync(dest);
        followDownload(res.headers.location, dest).then(resolve).catch(reject);
        return;
      }

      if (res.statusCode !== 200) {
        file.close();
        fs.unlinkSync(dest);
        reject(new Error(`Download failed: HTTP ${res.statusCode} for ${url}`));
        return;
      }

      const total = Number(res.headers["content-length"] || 0);
      let downloaded = 0;
      let lastPct = -1;

      res.on("data", (chunk) => {
        downloaded += chunk.length;
        if (total > 0) {
          const pct = Math.floor((downloaded / total) * 100);
          if (pct !== lastPct && pct % 5 === 0) {
            lastPct = pct;
            const mb = (downloaded / 1024 / 1024).toFixed(1);
            const totalMb = (total / 1024 / 1024).toFixed(1);
            process.stdout.write(`\r  Downloading… ${pct}% (${mb}/${totalMb} MB)`);
          }
        }
      });

      res.pipe(file);
      file.on("finish", () => {
        file.close();
        if (total > 0) process.stdout.write("\n");
        resolve();
      });
    });

    request.on("error", (err) => {
      file.close();
      fs.rmSync(dest, { force: true });
      reject(err);
    });
  });
}

function findLocalOllama() {
  const candidates = [];

  if (isWin) {
    const local = process.env.LOCALAPPDATA;
    if (local) {
      candidates.push(path.join(local, "Programs", "Ollama", "ollama.exe"));
    }
    candidates.push("C:\\Program Files\\Ollama\\ollama.exe");
  } else if (process.platform === "darwin") {
    candidates.push("/usr/local/bin/ollama", "/opt/homebrew/bin/ollama");
  } else {
    candidates.push("/usr/local/bin/ollama", "/usr/bin/ollama");
  }

  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) return candidate;
  }

  try {
    const cmd = isWin ? "where" : "which";
    const found = execFileSync(cmd, ["ollama"], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
    })
      .split(/\r?\n/)
      .map((l) => l.trim())
      .find(Boolean);
    if (found && fs.existsSync(found)) return found;
  } catch {
    // not on PATH
  }

  return null;
}

function archiveForPlatform(triple) {
  if (triple.includes("windows")) {
    if (triple.startsWith("aarch64")) {
      return `ollama-windows-arm64.zip`;
    }
    return `ollama-windows-amd64.zip`;
  }
  if (triple.includes("apple-darwin")) {
    return `ollama-darwin.tgz`;
  }
  if (triple.includes("linux")) {
    if (triple.startsWith("aarch64")) {
      return `ollama-linux-arm64.tgz`;
    }
    return `ollama-linux-amd64.tgz`;
  }
  throw new Error(`Unsupported target triple for Ollama sidecar: ${triple}`);
}

function extractArchive(archivePath, outDir) {
  fs.rmSync(outDir, { recursive: true, force: true });
  fs.mkdirSync(outDir, { recursive: true });

  if (process.platform === "win32") {
    // Prefer Windows tar.exe — Git Bash tar treats `c:` as a remote host.
    const winTar = path.join(
      process.env.SystemRoot || "C:\\Windows",
      "System32",
      "tar.exe",
    );
    if (fs.existsSync(winTar)) {
      execFileSync(winTar, ["-xf", archivePath, "-C", outDir], {
        stdio: "inherit",
      });
      return;
    }
    const ps = `Expand-Archive -LiteralPath '${archivePath.replace(/'/g, "''")}' -DestinationPath '${outDir.replace(/'/g, "''")}' -Force`;
    execSync(`powershell.exe -NoProfile -Command "${ps}"`, {
      stdio: "inherit",
    });
    return;
  }

  if (archivePath.endsWith(".zip")) {
    execFileSync("tar", ["-xf", archivePath, "-C", outDir], {
      stdio: "inherit",
    });
  } else {
    execFileSync("tar", ["-xzf", archivePath, "-C", outDir], {
      stdio: "inherit",
    });
  }
}

function findExtractedOllama(dir) {
  const direct = path.join(dir, `ollama${ext}`);
  if (fs.existsSync(direct)) return direct;

  const entries = fs.readdirSync(dir, { withFileTypes: true });
  for (const entry of entries) {
    const full = path.join(dir, entry.name);
    if (entry.isFile() && entry.name === `ollama${ext}`) return full;
    if (entry.isDirectory()) {
      const nested = findExtractedOllama(full);
      if (nested) return nested;
    }
  }
  return null;
}

async function downloadAndPrepare(triple, dest) {
  const archiveName = archiveForPlatform(triple);
  const url = `https://github.com/ollama/ollama/releases/download/${OLLAMA_VERSION}/${archiveName}`;
  const tmpDir = path.join(binariesDir, ".tmp");
  const archivePath = path.join(tmpDir, archiveName);
  const extractDir = path.join(tmpDir, "extract");

  fs.mkdirSync(tmpDir, { recursive: true });
  fs.mkdirSync(extractDir, { recursive: true });

  const alreadyDownloaded =
    fs.existsSync(archivePath) && fs.statSync(archivePath).size > 100_000_000;

  if (alreadyDownloaded) {
    console.log(`Reusing downloaded archive: ${archivePath}`);
  } else {
    console.log(`Downloading Ollama ${OLLAMA_VERSION} (${archiveName})…`);
    console.log(`  ${url}`);
    console.log("  Note: the Windows/Linux archives can be ~1GB+ (includes GPU libs).");
    await followDownload(url, archivePath);
  }

  console.log("Extracting…");
  extractArchive(archivePath, extractDir);

  const extracted = findExtractedOllama(extractDir);
  if (!extracted) {
    throw new Error(`Could not find ollama${ext} inside ${archiveName}`);
  }

  // Keep lib/ next to the sidecar so Ollama can resolve native deps in dev.
  const libSrc = path.join(path.dirname(extracted), "lib");
  const libDest = path.join(binariesDir, "lib");
  if (fs.existsSync(libSrc)) {
    fs.rmSync(libDest, { recursive: true, force: true });
    fs.cpSync(libSrc, libDest, { recursive: true });
    console.log(`Copied native libs → ${libDest}`);
  }

  fs.copyFileSync(extracted, dest);
  if (!isWin) {
    fs.chmodSync(dest, 0o755);
  }

  fs.rmSync(tmpDir, { recursive: true, force: true });
}

async function main() {
  fs.mkdirSync(binariesDir, { recursive: true });
  const triple = hostTriple();
  const dest = sidecarPath(triple);

  if (fs.existsSync(dest)) {
    console.log(`Ollama sidecar already present: ${dest}`);
    return;
  }

  const local = findLocalOllama();
  if (local) {
    console.log(`Copying local Ollama → sidecar:\n  ${local}\n  → ${dest}`);
    fs.copyFileSync(local, dest);
    if (!isWin) fs.chmodSync(dest, 0o755);

    // Best-effort: copy libs from the install dir when present.
    const localLib = path.join(path.dirname(local), "lib");
    if (fs.existsSync(localLib)) {
      const libDest = path.join(binariesDir, "lib");
      fs.rmSync(libDest, { recursive: true, force: true });
      fs.cpSync(localLib, libDest, { recursive: true });
      console.log(`Copied native libs → ${libDest}`);
    }
    return;
  }

  await downloadAndPrepare(triple, dest);
  console.log(`Ollama sidecar ready: ${dest}`);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
