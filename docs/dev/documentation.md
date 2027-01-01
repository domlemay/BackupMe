# Documentation

Une page d'utilisateur est écrite une seule fois. GitHub et la section **Aide** de l'application lisent les mêmes fichiers.

| Dossier | Public | Langues | Dans l'application |
| --- | --- | --- | --- |
| `docs/fr`, `docs/en` | Utilisateurs | Français et anglais | Oui |
| `docs/dev`, `CONTRIBUTING.md` | Développeurs | Français | Non |

`docs/soutenir.md` est à part : le bouton **Aider autrement** de la fenêtre **Soutenir BackupMe** l'ouvre dans le navigateur. Son adresse est dans les versions déjà installées (`open_support`, dans `app/src-tauri/src/support.rs`) : ne déplacez pas ce fichier.

`app/vite-help.ts` convertit le Markdown à la compilation. `app/src/help.ts` affiche le résultat.

## Quand la mettre à jour

Dans la même demande de fusion que le changement. Une fonction visible n'est pas terminée tant que son explication n'est pas dans le mode d'emploi, dans les deux langues. Retirez-la en même temps de la page « Ce qui s'en vient ».

## Ajouter ou modifier une page d'utilisateur

1. Nommez le fichier `NN-titre.md`. Le numéro fixe l'ordre et relie les deux langues : `03-mode-emploi.md` et `03-user-guide.md`.
2. Commencez par un seul titre `#`. Il devient le nom de la page dans l'application.
3. Ajoutez la page à l'[index](../README.md).
4. Lancez `node scripts/check-docs.mjs`, puis regardez la page dans la fenêtre avec `npx tauri dev`.

## Captures d'écran

Ne prenez pas de capture à la main. Une commande les refait toutes, en français et en anglais, en moins d'une minute :

```sh
node scripts/captures.mjs            # toutes
node scripts/captures.mjs restaurer  # celles dont le nom contient ce mot
```

Il faut avoir lancé `npm ci` dans `app/`, et avoir [Playwright](https://playwright.dev) et son Chromium. Playwright n'est pas une dépendance du projet : installez-le globalement, puis indiquez son dossier avec `NODE_PATH="$(npm root -g)"`.

Le script ouvre la vraie interface et remplace les réponses du programme par des données inventées. Le dépôt est public : n'y mettez jamais un vrai nom ni un vrai fichier.

- **Un écran a changé** : relancez le script et regardez les images avant de les ajouter à votre demande de fusion.
- **Un nouvel écran** : ajoutez une entrée à `shots`, et la réponse d'exemple de ses commandes à `replies`. Une commande sans réponse arrête le script.
- **Une nouvelle image** : placez-la dans les deux langues, avec un texte qui dit ce qu'on y voit : `![L'écran Restaurer](../images/fr/restaurer.webp)`.

## Limites de l'aide

- Les liens mènent à une autre page de l'aide ou à une adresse `https://`. Une adresse externe s'affiche en texte, car l'ouvrir remplacerait l'application par le site.
- Les images viennent de `docs/images/<langue>` et sont toujours décrites. Pas de HTML et pas de lien vers une section.

## Style

- Vouvoiement, phrases courtes, un geste par étape.
- Reprenez mot pour mot les textes de `app/src/i18n.ts`, en gras.
- Expliquez tout mot technique, ou ajoutez-le au vocabulaire.
- Décrivez seulement ce qui existe. Le reste va dans « Ce qui s'en vient ».
