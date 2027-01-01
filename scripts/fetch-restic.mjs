// Télécharge la version fixée de restic et vérifie son empreinte avant de l'installer dans vendor/restic.
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { chmodSync, copyFileSync, mkdirSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const VERSION = "0.20.0";
const SHA256 = {
  darwin_amd64: "21f0070ef2bc6f3da2e33c070628e3e026e5237ba5fcddb1f9e0e8cabdd809d5",
  darwin_arm64: "0962c515acd9fb6937a658e9d8505200f72a6a0c6a2d334c0290b8002377dfb7",
  linux_amd64: "0ccd9fa7885074a24603b051e01bf9bd8b5e45d6a1791e9d9887e9e9372107f7",
  linux_arm64: "1188daded239bccb5952a01d2ad33e77a0d3dc34f9d9fc1e7fdda618d44938ef",
  windows_amd64: "bba9061c3dce081701ab353ec8cb73a78be73b71a538aad560f2d1067602b7fe",
};

const os = { darwin: "darwin", linux: "linux", win32: "windows" }[process.platform];
const arch = { x64: "amd64", arm64: "arm64" }[process.arch];
const target = `${os}_${arch}`;
const expected = SHA256[target];
if (!expected) throw new Error(`Système non pris en charge : ${process.platform} ${process.arch}`);

const windows = os === "windows";
const archive = `restic_${VERSION}_${target}.${windows ? "zip" : "bz2"}`;
const dir = join(dirname(fileURLToPath(import.meta.url)), "..", "vendor", "restic");
mkdirSync(dir, { recursive: true });

const url = `https://github.com/restic/restic/releases/download/v${VERSION}/${archive}`;
async function download() {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${url} : ${response.status}`);
  return Buffer.from(await response.arrayBuffer());
}
// Une connexion peut manquer un instant : trois reprises, de plus en plus espacées.
let data;
for (const wait of [5, 15, 30, 0]) {
  try {
    data = await download();
    break;
  } catch (e) {
    if (!wait) throw e;
    console.error(`${e.message} (${e.cause?.code ?? "sans code"}), nouvel essai dans ${wait} s`);
    await new Promise((r) => setTimeout(r, wait * 1000));
  }
}
const actual = createHash("sha256").update(data).digest("hex");
if (actual !== expected) throw new Error(`Empreinte refusée pour ${archive} : ${actual}`);

const packed = join(dir, archive);
writeFileSync(packed, data);
const output = join(dir, windows ? "restic.exe" : "restic");
if (windows) {
  // Celui de Windows, et non le tar de Git, qui prend « D: » pour un ordinateur distant.
  const tar = join(process.env.SystemRoot, "System32", "tar.exe");
  execFileSync(tar, ["-xf", packed, "-C", dir]);
  renameSync(join(dir, `restic_${VERSION}_${target}.exe`), output);
} else {
  writeFileSync(output, execFileSync("bzip2", ["-dc", packed], { maxBuffer: 256 * 1024 * 1024 }));
  chmodSync(output, 0o755);
}
rmSync(packed);

// Tauri range restic à côté de la fenêtre, s'il porte le nom de la plateforme.
const triple = /host: (\S+)/.exec(execFileSync("rustc", ["-vV"], { encoding: "utf8" }))[1];
const sidecar = join(dir, "..", "..", "app", "src-tauri", "binaries");
mkdirSync(sidecar, { recursive: true });
copyFileSync(output, join(sidecar, `backupme-restic-${triple}${windows ? ".exe" : ""}`));
console.log(output);
