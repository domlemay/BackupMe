// Écrit latest.json, que l'application lit pour trouver sa mise à jour, à partir
// des fichiers .sig d'un dossier.
// Utilisation : node scripts/latest.mjs <dossier> <version>
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [, , folder, version] = process.argv;
const from = `https://github.com/domlemay/BackupMe/releases/download/v${version}`;
const files = {
  "windows-x86_64": "_x64-setup.exe",
  "darwin-aarch64": "_macos-arm64.app.tar.gz",
  "darwin-x86_64": "_macos-x64.app.tar.gz",
  "linux-x86_64": "_amd64.deb",
  "linux-aarch64": "_arm64.deb",
};
const names = readdirSync(folder);
const platforms = {};
for (const [system, end] of Object.entries(files)) {
  const found = names.filter((n) => n.endsWith(end));
  if (found.length !== 1) throw new Error(`${system} : ${found.length} fichier(s) en ${end}`);
  const signature = readFileSync(join(folder, `${found[0]}.sig`), "utf8").trim();
  platforms[system] = { url: `${from}/${found[0]}`, signature };
}
const all = { version, pub_date: new Date().toISOString(), platforms };
writeFileSync(join(folder, "latest.json"), JSON.stringify(all, null, 2));
