// Vérifie la documentation : liens, index et pages présentes dans les deux langues.
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const errors = [];
const list = (dir) =>
  readdirSync(join(root, dir))
    .filter((f) => f.endsWith(".md"))
    .map((f) => join(dir, f));

const help = { fr: list("docs/fr"), en: list("docs/en") };
const dev = list("docs/dev");
const all = ["README.md", "CONTRIBUTING.md", "docs/README.md", "docs/soutenir.md", ...help.fr, ...help.en, ...dev];
const linked = new Set();
const shown = new Set();

for (const file of all) {
  const text = readFileSync(join(root, file), "utf8").replace(/^```[\s\S]*?^```/gm, "");
  if ((text.match(/^# /gm) ?? []).length !== 1) errors.push(`${file} : il faut un seul titre #`);
  const isHelp = help.fr.includes(file) || help.en.includes(file);
  const lang = file.split(/[\\/]/)[1];
  for (const [, alt, href] of text.matchAll(/!\[([^\]]*)\]\(([^)\s]+)\)/g)) {
    const target = join(dirname(file), href);
    shown.add(target);
    if (!alt.trim()) errors.push(`${file} : ${href} n'a pas de description`);
    if (!existsSync(join(root, target))) errors.push(`${file} : image absente ${href}`);
    if (isHelp && !new RegExp(`^\\.\\./images/${lang}/[\\w-]+\\.webp$`).test(href))
      errors.push(`${file} : l'aide ne peut pas montrer ${href}`);
  }
  for (const [, href] of text.replace(/!\[[^\]]*\]\([^)\s]+\)/g, "").matchAll(/\]\(([^)\s]+)\)/g)) {
    if (href.startsWith("https://") || (file === "docs/soutenir.md" && href.startsWith("#"))) continue;
    const target = join(dirname(file), href);
    if (!existsSync(join(root, target))) errors.push(`${file} : lien brisé vers ${href}`);
    if (isHelp && !/^\d\d-[^/]+\.md$/.test(href))
      errors.push(`${file} : l'aide ne peut pas suivre ${href}`);
    if (file === "docs/README.md") linked.add(relative(root, join(root, target)));
  }
}

for (const file of [...help.fr, ...help.en, ...dev])
  if (!linked.has(relative(root, join(root, file)))) errors.push(`docs/README.md : ${file} manque`);

const images = (lang) => readdirSync(join(root, "docs/images", lang)).sort();
for (const lang of ["fr", "en"])
  for (const name of images(lang))
    if (!shown.has(join("docs/images", lang, name))) errors.push(`docs/images/${lang}/${name} ne sert nulle part`);
if (images("fr").join() !== images("en").join()) errors.push("Images différentes en français et en anglais");

const numbers = (files) => files.map((f) => /(\d\d)-[^/\\]+$/.exec(f)?.[1] ?? f).sort().join(" ");
if (numbers(help.fr) !== numbers(help.en))
  errors.push(`Pages différentes : fr ${numbers(help.fr)}, en ${numbers(help.en)}`);

// « Publier la version » met ce texte en ligne, tel quel.
const version = /^version = "(.+)"/m.exec(readFileSync(join(root, "Cargo.toml"), "utf8"))[1];
const notes = join("docs/versions", `${version}.md`);
if (!existsSync(join(root, notes))) errors.push(`${notes} : notes de la version absentes`);
else if (!readFileSync(join(root, notes), "utf8").includes(`BackupMe_${version}_`))
  errors.push(`${notes} : noms de fichiers d'une autre version`);

if (errors.length) {
  console.error(errors.join("\n"));
  process.exit(1);
}
console.log(`${all.length} pages et ${shown.size} images vérifiées`);
