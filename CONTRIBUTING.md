# Contribuer à BackupMe

Merci de votre aide. Les billets et les demandes de fusion sont acceptés en français et en anglais.

## Signaler un problème

Ouvrez un [billet](https://github.com/domlemay/BackupMe/issues/new/choose) avec votre système, la version du service, le message exact et les gestes qui mènent au problème. N'y mettez ni mot de passe ni donnée personnelle. Pour une faille, suivez plutôt la page [Sécurité](docs/dev/securite.md).

## Proposer un changement

1. Pour un changement important, ouvrez d'abord un billet afin d'en discuter.
2. Préparez votre poste avec [Environnement de développement](docs/dev/environnement.md).
3. Créez une branche à partir de `main`.
4. Ajoutez un test pour tout comportement nouveau ou corrigé.
5. Mettez à jour la [documentation](docs/dev/documentation.md) dans la même demande.
6. Lancez les vérifications, puis ouvrez la demande de fusion. Les tests tournent sur Windows, macOS et Linux.

## Conventions

- Commentaires, messages de commit et documentation de développement en français. Noms dans le code en anglais.
- Tout texte visible dans la fenêtre existe en français et en anglais, dans `app/src/i18n.ts`.
- `cargo fmt` et `cargo clippy` sans avertissement. Pas de code `unsafe`.
- Une nouvelle dépendance doit être justifiée et compatible avec la GPL v3.

## Licence

Votre contribution est publiée sous [GPL v3](LICENSE), comme le reste du projet.
