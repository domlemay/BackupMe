// Écrit latest.json, que l'application lit pour trouver sa mise à jour, à partir
// des fichiers .sig d'un dossier, après avoir vérifié chaque signature comme le
// fera l'application.
// Utilisation : node scripts/latest.mjs <dossier> <version>
import { createHash, createPublicKey, verify } from "node:crypto";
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
// Format minisign, en base64 : un commentaire, puis type (2), numéro (8), contenu.
const open = (text) => {
  const b = Buffer.from(Buffer.from(text, "base64").toString().split("\n")[1], "base64");
  return { id: b.subarray(2, 10), body: b.subarray(10) };
};
const config = new URL("../app/src-tauri/tauri.conf.json", import.meta.url);
const key = open(JSON.parse(readFileSync(config, "utf8")).plugins.updater.pubkey);
const publicKey = createPublicKey({
  key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), key.body]),
  format: "der",
  type: "spki",
});
const names = readdirSync(folder);
const platforms = {};
for (const [system, end] of Object.entries(files)) {
  const found = names.filter((n) => n.endsWith(end));
  if (found.length !== 1) throw new Error(`${system} : ${found.length} fichier(s) en ${end}`);
  const signature = readFileSync(join(folder, `${found[0]}.sig`), "utf8").trim();
  const { id, body } = open(signature);
  const hash = createHash("blake2b512").update(readFileSync(join(folder, found[0]))).digest();
  if (!id.equals(key.id) || !verify(null, hash, publicKey, body)) throw new Error(`${found[0]} : signature refusée`);
  platforms[system] = { url: `${from}/${found[0]}`, signature };
}
const all = { version, pub_date: new Date().toISOString(), platforms };
writeFileSync(join(folder, "latest.json"), JSON.stringify(all, null, 2));
console.log(`${Object.keys(platforms).length} signatures vérifiées`);
