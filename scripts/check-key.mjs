// Vérifie, avant de publier, que la clé privée des secrets GitHub et son mot de
// passe répondent à la clé publique de l'application. Sinon, aucune copie
// installée n'accepterait la mise à jour.
//
//   TAURI_SIGNING_PRIVATE_KEY=… TAURI_SIGNING_PRIVATE_KEY_PASSWORD=… node scripts/check-key.mjs
import { execFileSync } from "node:child_process";
import { createHash, createPublicKey, verify } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const app = join(dirname(fileURLToPath(import.meta.url)), "..", "app");
// Format minisign, en base64 : un commentaire, puis type (2), numéro (8), contenu.
const open = (text) => {
  const b = Buffer.from(Buffer.from(text, "base64").toString().split("\n")[1], "base64");
  return { id: b.subarray(2, 10), body: b.subarray(10) };
};

for (const name of ["TAURI_SIGNING_PRIVATE_KEY", "TAURI_SIGNING_PRIVATE_KEY_PASSWORD"])
  if (!process.env[name]) throw new Error(`Le secret ${name} manque`);

const config = JSON.parse(readFileSync(join(app, "src-tauri", "tauri.conf.json"), "utf8"));
const key = open(config.plugins.updater.pubkey);
const dir = mkdtempSync(join(tmpdir(), "backupme-cle-"));
try {
  const file = join(dir, "essai");
  writeFileSync(file, "BackupMe");
  execFileSync(process.execPath, [join(app, "node_modules/@tauri-apps/cli/tauri.js"), "signer", "sign", file], {
    stdio: ["ignore", "ignore", "inherit"],
  });
  const signature = open(readFileSync(`${file}.sig`, "utf8"));
  if (!signature.id.equals(key.id)) throw new Error("La clé privée n'est pas celle de l'application");
  const spki = Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), key.body]);
  const hash = createHash("blake2b512").update("BackupMe").digest();
  const publicKey = createPublicKey({ key: spki, format: "der", type: "spki" });
  if (!verify(null, hash, publicKey, signature.body)) throw new Error("Signature refusée");
} finally {
  rmSync(dir, { recursive: true });
}
console.log("La clé privée répond à la clé publique de l'application.");
