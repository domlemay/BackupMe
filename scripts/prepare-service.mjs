// Compile le service et le range là où Tauri le prend pour l'installateur.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const debug = process.argv.includes("--debug");
const run = (args) => execFileSync("cargo", args, { cwd: root, stdio: "inherit" });
run(["build", "--locked", "-p", "backupme-service", ...(debug ? [] : ["--release"])]);
const triple = /host: (\S+)/.exec(execFileSync("rustc", ["-vV"], { encoding: "utf8" }))[1];
const exe = process.platform === "win32" ? ".exe" : "";
const to = join(root, "app", "src-tauri", "binaries");
mkdirSync(to, { recursive: true });
copyFileSync(
  join(root, "target", debug ? "debug" : "release", `backupme-service${exe}`),
  join(to, `backupme-service-${triple}${exe}`),
);
