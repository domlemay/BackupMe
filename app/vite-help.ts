import { readFileSync, readdirSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";
import { Marked } from "marked";
import type { Plugin } from "vite";

const DOCS = fileURLToPath(new URL("../docs", import.meta.url));
const ID = "virtual:help";

// L'aide de la fenêtre et la documentation sur GitHub viennent des mêmes
// fichiers. Le Markdown est converti à la compilation, jamais dans la fenêtre.
function pages(lang: string) {
  const markdown = new Marked({
    renderer: {
      link({ href, tokens }) {
        const text = this.parser.parseInline(tokens);
        const page = /^(\d\d)-[^/]+\.md$/.exec(href);
        if (page) return `<a href="#" data-page="${page[1]}">${text}</a>`;
        if (!/^https:\/\//.test(href)) throw new Error(`Lien refusé dans l'aide : ${href}`);
        // Un lien externe remplacerait l'application par le site : on montre l'adresse.
        return text === href ? `<span class="url">${text}</span>` : `${text} (<span class="url">${href}</span>)`;
      },
      image({ href, text }) {
        const file = new RegExp(`^\\.\\./images/${lang}/[\\w-]+\\.webp$`).exec(href)?.[0];
        if (!file || !text) throw new Error(`Image refusée dans l'aide : ${href}`);
        // Vite remplace ce repère par l'adresse de l'image compilée.
        return `<img src="%${file.slice(3)}%" alt="${text.replace(/"/g, "&quot;")}">`;
      },
      table(token) {
        const cells = (row: typeof token.header, tag: string) =>
          `<tr>${row.map((c) => `<${tag}>${this.parser.parseInline(c.tokens)}</${tag}>`).join("")}</tr>`;
        return `<div class="table" tabindex="0"><table><thead>${cells(token.header, "th")}</thead><tbody>${token.rows.map((r) => cells(r, "td")).join("")}</tbody></table></div>`;
      },
    },
  });
  return readdirSync(join(DOCS, lang))
    .filter((f) => /^\d\d-.+\.md$/.test(f))
    .sort()
    .map((file) => {
      let text = readFileSync(join(DOCS, lang, file), "utf8");
      // Espaces insécables du français, pour qu'un « ? » ne commence jamais une ligne.
      if (lang === "fr") text = text.replace(/« /g, "«\u00a0").replace(/ (?=[»?!;:](?:[\s.,)*]|$))/gm, "\u00a0");
      const title = /^# (.+)$/m.exec(text)?.[1];
      if (!title) throw new Error(`Titre absent : ${lang}/${file}`);
      return { id: basename(file).slice(0, 2), title, html: markdown.parse(text) as string };
    });
}

export function help(): Plugin {
  return {
    name: "backupme-help",
    resolveId: (id) => (id === ID ? `\0${ID}` : undefined),
    load(id) {
      if (id !== `\0${ID}`) return;
      for (const lang of ["fr", "en"])
        for (const file of readdirSync(join(DOCS, lang))) this.addWatchFile(join(DOCS, lang, file));
      const imports = new Map<string, string>();
      const code = JSON.stringify({ fr: pages("fr"), en: pages("en") }).replace(
        /%(images\/[\w/-]+\.webp)%/g,
        (_, file: string) => {
          if (!imports.has(file)) imports.set(file, `image${imports.size}`);
          return `" + ${imports.get(file)} + "`;
        },
      );
      const lines = [...imports].map(([file, name]) => `import ${name} from ${JSON.stringify(join(DOCS, file).replaceAll("\\", "/"))};`);
      return `${lines.join("\n")}\nexport default ${code};`;
    },
  };
}
