# Questions et vocabulaire

## Questions fréquentes

### Est-ce que BackupMe sauvegarde mes fichiers tout seul ?

Pas encore. Il sauvegarde quand vous cliquez sur **Sauvegarder maintenant**. L'horaire automatique arrive à la prochaine étape.

### Puis-je ouvrir le coffre sans BackupMe ?

Oui, avec restic, un logiciel libre. Le fichier `LISEZ-MOI.txt` rangé à côté du coffre donne la commande.

### Est-ce que BackupMe est gratuit ?

Oui. C'est un logiciel libre, sous licence GPL v3. Son code est public : https://github.com/domlemay/BackupMe

### Est-ce que mes fichiers sont envoyés quelque part ?

Non. Cette version n'envoie rien sur Internet et ne recueille aucune donnée sur vous.

### Est-ce que BackupMe ralentit l'ordinateur ?

Très peu. Une sauvegarde tourne avec une priorité basse et laisse au moins la moitié du processeur aux autres programmes. Un seul travail se fait à la fois.

### Pourquoi le service a-t-il besoin des droits d'administrateur ?

Pour démarrer avec l'ordinateur et pouvoir lire les dossiers de tous les comptes, même quand personne n'a ouvert de session.

### Puis-je fermer la fenêtre ?

Oui, sauf pendant une sauvegarde ou une restauration : fermer la fenêtre l'arrête. BackupMe vous le demande d'abord.

### Est-ce que BackupMe pourra sauvegarder tout le système ?

Non, ce n'est pas prévu dans la version 1. BackupMe se concentre sur vos fichiers et dossiers importants.

## Vocabulaire

| Mot | Signification |
| --- | --- |
| Sauvegarde | Une copie de vos fichiers, gardée ailleurs, pour les récupérer en cas de perte |
| Restauration | L'opération inverse : remettre sur l'ordinateur des fichiers sauvegardés |
| Destination | L'endroit où la sauvegarde est rangée : disque, clé USB, NAS, cloud ou serveur |
| Dépôt, ou coffre | Le dossier chiffré qui contient les fichiers sauvegardés et leurs versions |
| Chiffrement | Une transformation qui rend les fichiers illisibles sans le mot de passe |
| Version | L'état de vos fichiers à une date donnée |
| Service | Un programme sans fenêtre, qui travaille en arrière-plan |
| restic | Le logiciel libre qui copie, chiffre et restaure les fichiers pour BackupMe |
| NAS | Un petit serveur de fichiers branché au réseau de la maison ou du bureau |
| SFTP | Une façon sécurisée d'envoyer des fichiers à un serveur |
| Terminal, PowerShell | Une fenêtre où l'on tape des commandes |
