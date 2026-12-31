# Protocole du service

La référence est `crates/core/src/protocol.rs`. Les types TypeScript de `app/src/service.ts` doivent lui rester identiques.

## Canal

| Système | Adresse |
| --- | --- |
| Windows | `\\.\pipe\backupme-service` |
| macOS | `/var/run/backupme/service.sock` |
| Linux | `/run/backupme/service.sock` |

Chaque connexion porte une requête et une réponse. Chacune est un objet JSON sur une ligne, terminée par `\n`.

| Limite | Valeur |
| --- | --- |
| Taille d'une requête | 64 Kio |
| Connexions simultanées | 32. Au-delà, la connexion est fermée sans réponse |
| Attente d'une requête | 10 secondes, sauf sous Windows |

## Requête

```json
{"version":1,"command":"status"}
```

| Commande | Réponse | Travail lourd |
| --- | --- | --- |
| `status` | `status` | Non |
| `self_test` | `self_test` | Oui |
| `check_access` | `access` | Oui |

Un seul travail lourd tourne à la fois. Un deuxième reçoit l'erreur `busy`.

## Réponses

Le champ `type` indique la forme de la réponse.

```json
{"type":"status","service_version":"0.1.0","restic_version":"0.20.0","uptime_seconds":42,"os":"linux"}
```

`restic_version` vaut `null` si restic est introuvable.

```json
{"type":"self_test","ok":true,"files":4,"bytes":7340066,"steps":[{"step":"prepare","ok":true,"millis":16,"detail":null}]}
```

Les étapes sont, dans l'ordre : `prepare`, `create_repository`, `backup`, `verify`, `reject_wrong_password`, `restore`, `compare`. L'essai s'arrête à la première qui échoue, et `detail` en donne la raison.

```json
{"type":"access","folders":[{"folder":"Documents","readable":1,"denied":0}],"engine":null}
```

`readable` et `denied` comptent les dossiers, tous comptes confondus, sans nommer les comptes. `engine` donne la même vérification faite par restic, sous macOS seulement.

```json
{"type":"error","code":"busy","message":"une vérification est déjà en cours"}
```

| Code | Cause |
| --- | --- |
| `bad_request` | Requête illisible ou commande inconnue |
| `wrong_version` | Le client et le service n'ont pas la même version du protocole |
| `busy` | Un travail lourd est déjà en cours |

## Ajouter une commande

1. Lisez les règles de [Sécurité](securite.md). Aucune commande ne doit accepter un chemin ou un programme tant que l'identité de l'appelant n'est pas vérifiée.
2. Ajoutez la commande et sa réponse dans `protocol.rs`, puis dans `app/src/service.ts`.
3. Traitez-la dans `Service::execute`, avec `exclusive` si le travail est lourd.
4. Ajoutez un test dans `server.rs` et les textes français et anglais dans `i18n.ts`.
5. Mettez à jour cette page, et l'aide si l'utilisateur voit une différence.

Augmentez `VERSION` quand un ancien client ne pourrait plus comprendre le service.
