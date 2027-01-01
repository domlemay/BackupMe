# Questions et vocabulaire

## Questions fréquentes

### Est-ce que BackupMe sauvegarde mes fichiers tout seul ?

Oui, à la fréquence choisie, même si la fenêtre est fermée. Le service doit être installé, l'ordinateur allumé et le disque branché.

### Puis-je ouvrir ma sauvegarde sans BackupMe ?

Des copies lisibles s'ouvrent directement dans l'explorateur de fichiers ou le Finder.

Un coffre chiffré s'ouvre aussi, avec restic, un logiciel libre. Le fichier `LISEZ-MOI.txt` rangé à côté du coffre donne la commande.

### Est-ce que BackupMe est gratuit ?

Oui. C'est un logiciel libre, sous licence GPL v3. Son code est public : https://github.com/domlemay/BackupMe

### Comment soutenir BackupMe ?

Par un montant libre, si vous le voulez. Aucune fonction n'est réservée à ceux qui paient. Cliquez sur **Soutenir BackupMe**, au bas du menu de gauche, puis sur **Choisir un montant**. Le paiement s'ouvre dans une fenêtre de BackupMe et se fait une seule fois, par carte, sans créer de compte.

C'est Stripe, une entreprise de paiement, qui reçoit votre carte. BackupMe n'en lit et n'en garde rien. Si la fenêtre ne s'ouvre pas, allez à cette adresse dans votre navigateur : https://buy.stripe.com/28E7sN8eKgEt0oagC8eEo00

Pour soutenir BackupMe chaque mois ou aider sans payer : https://github.com/domlemay/BackupMe/blob/main/docs/soutenir.md

![La fenêtre Soutenir BackupMe, ouverte par le bouton du même nom](../images/fr/soutenir.webp)

### Est-ce que mes fichiers sont envoyés quelque part ?

Seulement aux endroits que vous choisissez, comme un cloud ou un serveur. BackupMe ne recueille aucune donnée sur vous. Une fois par jour, il demande à GitHub le numéro de la dernière version. Vous pouvez arrêter cette recherche dans **Réglages**.

### Est-ce que BackupMe ralentit l'ordinateur ?

Très peu. Avec la vitesse **Discrète**, une sauvegarde tourne avec une priorité basse et laisse au moins la moitié du processeur aux autres programmes. Un seul travail se fait à la fois. Vous pouvez changer la vitesse dans **Réglages**.

### Pourquoi le service a-t-il besoin des droits d'administrateur ?

Pour démarrer avec l'ordinateur et travailler pour chaque compte, même quand personne n'a ouvert de session. Chaque sauvegarde se fait ensuite avec les droits de la personne qui l'a créée. Un compte ne peut donc pas sauvegarder ni voir les fichiers d'un autre.

### Puis-je fermer la fenêtre ?

Oui. Les sauvegardes confiées au service continuent. Seules une restauration ou une sauvegarde faite sans le service s'arrêtent, et BackupMe vous le demande d'abord.

### Est-ce que BackupMe pourra sauvegarder tout le système ?

Non, ce n'est pas prévu dans la version 1. BackupMe se concentre sur vos fichiers et dossiers importants.

## Vocabulaire

| Mot | Signification |
| --- | --- |
| Sauvegarde | Une copie de vos fichiers, gardée ailleurs, pour les récupérer en cas de perte |
| Restauration | L'opération inverse : remettre sur l'ordinateur des fichiers sauvegardés |
| Destination | L'endroit où la sauvegarde est rangée : disque, clé USB, NAS, cloud ou serveur |
| Dépôt, ou coffre | Le dossier chiffré qui contient les fichiers sauvegardés et leurs versions |
| Copies lisibles | Les mêmes fichiers et dossiers que sur l'ordinateur, sans chiffrement |
| Chiffrement | Une transformation qui rend les fichiers illisibles sans le mot de passe |
| Version | L'état de vos fichiers à une date donnée |
| Service | Un programme sans fenêtre, qui travaille en arrière-plan |
| restic | Le logiciel libre qui copie, chiffre et restaure les fichiers pour BackupMe |
| NAS | Un petit serveur de fichiers branché au réseau de la maison ou du bureau |
| SFTP | Une façon sécurisée d'envoyer des fichiers à un serveur |
| Terminal, PowerShell | Une fenêtre où l'on tape des commandes |
