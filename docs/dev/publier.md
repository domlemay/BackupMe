# Publier une version

Rien n'est public sans le geste d'une personne : elle clique sur un seul bouton, et GitHub fait le reste. Personne d'autre, ni aucun programme, ne doit lancer ce travail sur `main`.

## Une seule fois : la clé des mises à jour

L'application n'installe une mise à jour que si elle est signée par cette clé. **Une clé perdue oblige chaque personne à réinstaller BackupMe à la main. Une clé volée permet de lui envoyer un faux BackupMe.**

1. Dans `app`, lancez `npx tauri signer generate -w ../../backupme-maj.key` et choisissez un long mot de passe.
2. Sur GitHub, dans **Settings**, **Secrets and variables**, **Actions**, créez deux secrets : `TAURI_SIGNING_PRIVATE_KEY`, avec le contenu de `backupme-maj.key`, et `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, avec le mot de passe.
3. Mettez le contenu de `backupme-maj.key.pub` dans `plugins.updater.pubkey` de `app/src-tauri/tauri.conf.json`. Cette partie est publique.
4. `publier.yml` vérifie d'abord que les deux secrets répondent à la clé publique, et s'arrête sinon. Pour l'essayer sans rien publier, lancez-le sur une autre branche que `main`.
5. Gardez la clé et son mot de passe à deux endroits sûrs, hors de l'ordinateur. Ne les mettez jamais dans le dépôt.

Tant que la clé publique est vide, l'application ne cherche aucune mise à jour et `publier.yml` refuse de continuer.

## À chaque version

1. Changez le numéro dans `Cargo.toml` et `app/package.json`, puis lancez `cargo check` et `npm install` pour les fichiers de verrouillage.
2. Écrivez ce qui change dans `docs/versions/<numéro>.md`, pour les personnes qui utilisent BackupMe. Ce texte est mis en ligne tel quel.
3. Cherchez les failles connues des dépendances : `cargo audit` et `npm audit --omit=dev`.
4. Essayez les installateurs, que GitHub garde 14 jours avec chaque demande de fusion, puis fusionnez dans `main` quand tous les tests passent.
5. Dans l'onglet **Actions**, ouvrez [Publier la version](https://github.com/domlemay/BackupMe/actions/workflows/publier.yml), cliquez sur **Run workflow**, puis sur le bouton vert **Run workflow** en laissant `main`.

Le travail fabrique les installateurs, les essaie, signe les mises à jour, vérifie les signatures, puis met la version en ligne avec ses notes et crée son étiquette. Il prend une vingtaine de minutes. S'il échoue avant la fin, rien n'est public et le numéro reste libre : corrigez et recommencez.

Lancé sur une autre branche, il fait la même chose sans rien publier. Une étiquette `v<numéro>` poussée à la main prépare plutôt un brouillon, à publier dans **Releases** avec **Set as the latest release**, sans cocher **Set as a pre-release** : l'application lit `latest.json` dans la dernière version, et GitHub en exclut les préversions. Une étiquette ne peut être ni déplacée ni supprimée.

Dès la publication, chaque BackupMe ouvert propose la mise à jour dans la journée. Pour arrêter une mauvaise version, remettez la précédente comme dernière version, puis publiez un correctif avec un numéro plus élevé.
