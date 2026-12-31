import pages from "virtual:help";
import "./help.css";
import { locale, t } from "./i18n";

/** Section Aide. Le contenu vient de docs/fr et docs/en, converti à la compilation. */
export function helpView(): HTMLElement {
  const view = document.createElement("div");
  view.className = "help";
  const menu = document.createElement("nav");
  menu.setAttribute("aria-label", t.helpPages);
  const article = document.createElement("article");
  article.tabIndex = -1;
  view.append(menu, article);

  const links = pages[locale].map((page) => {
    const link = document.createElement("button");
    link.type = "button";
    link.textContent = page.title;
    link.addEventListener("click", () => open(page.id));
    menu.append(link);
    return { page, link };
  });

  function open(id: string, focus = true): void {
    for (const { page, link } of links) {
      if (page.id !== id) {
        link.removeAttribute("aria-current");
        continue;
      }
      link.setAttribute("aria-current", "page");
      // Contenu du dépôt, figé à la compilation : aucune donnée d'utilisateur ici.
      article.innerHTML = page.html;
    }
    if (!focus) return;
    article.focus({ preventScroll: true });
    view.closest("main")?.scrollTo(0, 0);
  }

  article.addEventListener("click", (event) => {
    const link = (event.target as Element).closest<HTMLElement>("a[data-page]");
    if (!link) return;
    event.preventDefault();
    open(link.dataset.page!);
  });

  open("01", false);
  return view;
}
