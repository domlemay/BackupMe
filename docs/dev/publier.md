# Publier une version

Rien n'est public sans le geste d'une personne : le travail automatique s'arrête à un brouillon.

## Une seule fois : la clé des mises à jour

L'application n'installe une mise à jour que si elle est signée par cette clé. **Une clé perdue oblige chaque personne à réinstaller BackupMe à la main. Une clé volée permet de lui envoyer un faux BackupMe.**

1. Dans `app`, lancez `npx tauri signer generate -w ../../backupme-maj.key` et choisissez un long mot de passe.
2. Sur GitHub, dans **Settings**, **Secrets and variables**, **Actions**, créez deux secrets : `TAURI_SIGNING_PRIVATE_KEY`, avec le contenu de `backupme-maj.key`, et `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, avec le mot de passe.
3. Mettez le contenu de `backupme-maj.key.pub` dans `plugins.updater.pubkey` de `app/src-tauri/tauri.conf.json`. Cette partie est publique.
4. Dans l'onglet **Actions**, ouvrez **Publier** et cliquez sur **Run workflow** : il vérifie que les deux secrets répondent à la clé publique, sans rien publier.
5. Gardez la clé et son mot de passe à deux endroits sûrs, hors de l'ordinateur. Ne les mettez jamais dans le dépôt.

Tant que la clé publique est vide, l'application ne cherche aucune mise à jour et `publier.yml` refuse de continuer.

## À chaque version

1. Changez le numéro dans `Cargo.toml` et `app/package.json`, puis lancez `cargo check` et `npm install` pour les fichiers de verrouillage.
2. Cherchez les failles connues des dépendances : `cargo audit` et `npm audit --omit=dev`.
3. Fusionnez dans `main` quand tous les tests passent.
4. Ajoutez l'étiquette : `git tag v0.8.0 && git push origin v0.8.0`. Une étiquette `v*` ne peut être ni déplacée ni supprimée : lancez d'abord la vérification de la clé, comme à l'étape 4 plus haut, sinon ce numéro peut être perdu.
5. `publier.yml` fabrique les installateurs, les essaie, signe les mises à jour et prépare un brouillon dans **Releases**.
6. Téléchargez et essayez les installateurs du brouillon. Écrivez ce qui change, pour les personnes qui utilisent BackupMe.
7. Cliquez sur **Publish release**, avec **Set as the latest release**. Ne cochez pas **Set as a pre-release** : l'application lit `latest.json` dans la dernière version, et GitHub en exclut les préversions.

Dès la publication, chaque BackupMe ouvert propose la mise à jour dans la journée. Pour arrêter une mauvaise version, remettez la précédente comme dernière version, puis publiez un correctif avec un numéro plus élevé.
