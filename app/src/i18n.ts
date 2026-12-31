import type { Failure, Schedule } from "./api";

const fr = {
  ui: {
    backups: "Mes sauvegardes",
    restore: "Restaurer",
    settings: "Réglages",
    save: "Enregistrer",
    menu: "Menu principal",
    cancel: "Annuler",
    back: "Retour",
    next: "Continuer",
    close: "Fermer",
    remove: "Retirer",
    edit: "Modifier",
    browse: "Parcourir…",
    loading: "Chargement…",
    unknown: "Inconnu",
  },
  home: {
    newBackup: "Nouvelle sauvegarde",
    empty: "Aucune sauvegarde pour l’instant",
    emptyHelp:
      "Choisissez les dossiers à protéger et un disque où les ranger. Quelques minutes suffisent pour tout préparer.",
    never: "Jamais lancée",
    running: (percent: string) => `En cours, ${percent}`,
    preparing: "Préparation…",
    queued: "En attente d’un autre travail…",
    next: (date: string) => `Prochaine : ${date}`,
    retry: (date: string) => `Nouvel essai : ${date}`,
    details: "Détails",
    pausedAll: (date: string) => `Sauvegardes automatiques en pause jusqu’à ${date}`,
    resume: "Reprendre maintenant",
    byHand: "À la main seulement",
    done: (size: string, total: string) => `${size} sur ${total}`,
    run: "Sauvegarder maintenant",
    stop: "Arrêter",
    outcomes: {
      success: "Réussie",
      incomplete: "Réussie, avec des fichiers manquants",
      failed: "Échouée",
      cancelled: "Arrêtée",
    },
    lastRuns: "Résultat des dernières sauvegardes",
    added: (size: string) => `${size} ajoutés`,
    missingFiles: (n: number) =>
      n === 1 ? "1 élément n’a pas pu être lu" : `${n} éléments n’ont pas pu être lus`,
    seeList: "Voir la liste",
    forgetTitle: (name: string) => `Retirer « ${name} » de la liste ?`,
    forgetHelp: (folder: string) =>
      `Le coffre et ses versions restent dans ${folder}. Vous pourrez encore l’ouvrir depuis Restaurer.`,
    closeTitle: "Un travail est en cours",
    closeHelp:
      "Fermer BackupMe l’arrête. Vos versions précédentes restent intactes, et la prochaine sauvegarde reprendra ce qui est déjà copié.",
    closeConfirm: "Arrêter et fermer",
    closeStay: "Continuer le travail",
  },
  schedule: {
    title: "Quand sauvegarder, et combien de temps garder ?",
    intro: "L’ordinateur était éteint à l’heure prévue ? La sauvegarde se fait dès son retour.",
    frequency: "Fréquence",
    every: { hour: "Chaque heure", day: "Chaque jour", week: "Chaque semaine", month: "Chaque mois", manual: "À la main" },
    time: "À quelle heure ?",
    minute: "À quelle minute ?",
    weekday: "Quel jour ?",
    monthday: "Quel jour du mois ?",
    lastDay: "Un mois plus court la fait à son dernier jour.",
    keepTitle: "À chaque sauvegarde",
    keep: {
      history: "Garder les anciennes versions",
      last: "Remplacer l’ancienne version",
      all: "Garder toutes les versions",
    },
    keepHelp: {
      history: "Seuls les changements sont copiés. On garde celles du dernier jour, puis 7 jours, 4 semaines et 12 mois.",
      last: "Une seule version, la plus récente. L’ancienne est effacée une fois la nouvelle complète.",
      all: "Rien n’est effacé. L’espace utilisé grandit sans limite.",
    },
    keepShort: {
      history: "7 jours, 4 semaines et 12 mois",
      last: "La dernière version seulement",
      all: "Toutes les versions",
    },
    fullTitle: "Si l’espace manque",
    full: { stop: "M’avertir et arrêter", make_room: "Effacer les plus vieilles versions" },
    fullHelp: {
      stop: "Rien n’est effacé sans vous.",
      make_room: "En gardant toujours au moins les 5 plus récentes.",
    },
    reserve: "Réserver de l’espace sur ce disque",
    reserveHelp: "BackupMe garde cette place de côté pour que rien d’autre ne la remplisse.",
    reserveSize: "Espace réservé, en Go",
    catchUp: "Rattrapage si l’ordinateur était éteint",
    hourly: (minute: string) => `Chaque heure, à la minute ${minute}`,
    daily: (time: string) => `Chaque jour à ${time}`,
    weekly: (day: string, time: string) => `Chaque ${day} à ${time}`,
    monthly: (day: string, time: string) => `Le ${day} de chaque mois à ${time}`,
    manual: "À la main",
  },
  detail: {
    back: "Mes sauvegardes",
    recent: "Dernières sauvegardes",
    date: "Date",
    result: "Résultat",
    changes: "Changements",
    length: "Durée",
    caught: "lancée à la main",
    protection: "Vos fichiers",
    versions: "Versions disponibles",
    lastCheck: "Dernier contrôle du coffre",
    notChecked: "Pas encore fait",
    checkHelp: "Une fois par semaine, BackupMe relit une partie du coffre. Tout est relu en 12 semaines.",
    destination: "Destination",
    disconnected: "Disque introuvable",
    schedule: "Horaire",
    keep: "Conservation",
    editFiles: "Modifier les fichiers",
    editSchedule: "Modifier l’horaire",
    pause: "Suspendre",
    resume: "Reprendre",
    paused: "Suspendue",
    remove: "Retirer",
    seeVersions: "Gérer les versions",
    deleteVersion: "Supprimer",
    deleteTitle: (date: string) => `Supprimer la version du ${date} ?`,
    deleteHelp: "Elle disparaît pour de bon. Les autres versions restent intactes.",
    deleteConfirm: "Supprimer la version",
    whatToDo: "Quoi faire",
    retry: "Réessayer maintenant",
    freed: "J’ai libéré de l’espace, reprendre",
  },
  alerts: {
    failed: "La dernière sauvegarde a échoué",
    late: (days: number) => (days === 1 ? "Aucune réussite depuis 1 jour" : `Aucune réussite depuis ${days} jours`),
    damaged: "Des données du coffre sont abîmées",
    low_space: (free: string) => `Il reste seulement ${free} sur le disque`,
    see: "Voir le problème",
    protected: (n: number, of: number) =>
      of === 1
        ? n === 1
          ? "Votre sauvegarde est sans problème"
          : "Votre sauvegarde a un problème"
        : n > 1
          ? `${n} sauvegardes sur ${of} sont sans problème`
          : n === 1
            ? `1 sauvegarde sur ${of} est sans problème`
            : "Vos sauvegardes ont besoin de vous",
    steps: {
      vault_missing: [
        "Rebranchez le disque de sauvegarde et vérifiez qu’il apparaît dans l’ordinateur.",
        "Sous Windows, sa lettre a peut-être changé. Redonnez-lui la même.",
      ],
      space: [
        "Libérez de l’espace sur le disque de sauvegarde.",
        "Ou supprimez de vieilles versions, plus bas sur cette page.",
        "Ou permettez à BackupMe d’effacer les plus vieilles, dans Modifier l’horaire.",
      ],
      sources_missing: ["Rebranchez le disque qui contient vos fichiers.", "Si vous les avez déplacés, choisissez-les de nouveau."],
      key: ["Lancez la sauvegarde et entrez le mot de passe du coffre. Une seule fois suffit."],
      damaged: [
        "Ne supprimez rien. Les fichiers intacts restent récupérables.",
        "Créez une nouvelle sauvegarde, sur un autre disque de préférence. Celui-ci est peut-être en fin de vie.",
      ],
      late: ["Vérifiez que l’ordinateur et le disque de sauvegarde sont allumés à l’heure prévue.", "Lancez la sauvegarde maintenant pour vérifier qu’elle réussit."],
      other: ["Réessayez. Si l’erreur revient, notez le message affiché."],
    },
    safe: "Vos versions précédentes sont intactes, mais les changements faits depuis ne sont pas protégés.",
  },
  settings: {
    title: "Réglages",
    intro: "Ils s’appliquent à toutes vos sauvegardes.",
    start: "Démarrage",
    startWith: "Afficher l’icône de BackupMe à l’ouverture de session",
    startWithHelp: "Les sauvegardes prévues se font même sans elle, et même si personne n’a ouvert de session.",
    stay: "Rester actif quand la fenêtre est fermée",
    stayHelp: "L’icône près de l’horloge montre que tout va bien, et les alertes continuent.",
    speed: "Vitesse",
    speeds: { quiet: "Discrète", normal: "Normale", max: "Maximale" },
    speedHelp: {
      quiet: "Laisse passer vos autres programmes en premier. Vous ne devriez rien sentir.",
      normal: "Plus rapide, avec un léger effet possible sur les gros fichiers.",
      max: "Termine le plus vite possible. À choisir quand vous n’utilisez pas l’ordinateur.",
    },
    limit: "Limite d’écriture, en Mo par seconde",
    limitHelp: "0 pour aucune limite.",
    battery: "Attendre quand l’ordinateur est sur batterie",
    alerts: "Alertes",
    late: "M’avertir si rien n’a réussi depuis",
    days: (n: number) => (n === 1 ? "1 jour" : `${n} jours`),
    low: "M’avertir quand il reste moins de",
    free: (p: string) => `${p} d’espace libre`,
    success: "Confirmer aussi les sauvegardes réussies",
    open: "Fichiers ouverts",
    openFiles: "Sauvegarder les fichiers ouverts, comme ceux d’Outlook",
    openHelp:
      "Vos sauvegardes tournent alors avec tous les droits de votre compte d’administrateur. Windows demandera votre accord. Un compte ordinaire ne peut pas s’en servir.",
  },
  service: {
    missing: "Les sauvegardes automatiques sont arrêtées",
    missingHelp:
      "Il faut installer le service de BackupMe une fois. Votre ordinateur demandera l’accord d’un administrateur.",
    outdated: "Le service doit être mis à jour",
    outdatedHelp: "Il est d’une autre version que BackupMe. Votre ordinateur demandera l’accord d’un administrateur.",
    install: "Installer le service",
    update: "Mettre à jour le service",
    uninstall: "Retirer le service",
    uninstallTitle: "Retirer le service ?",
    uninstallHelp: "Les sauvegardes automatiques s’arrêteront. Vos sauvegardes et leurs versions restent en place.",
    working: "En attente de votre accord…",
    diskAccess: "macOS protège certains dossiers",
    diskAccessHelp:
      "Dans la fenêtre des Réglages, ajoutez « backupme-service », montré dans le Finder, puis activez son interrupteur.",
    diskAccessOpen: "Donner l’accès",
  },
  wizard: {
    title: "Nouvelle sauvegarde",
    rail: "Étapes de création",
    steps: ["Fichiers", "Destination", "Protection", "Horaire", "Résumé"],
    step: (n: number, of: number) => `Étape ${n} sur ${of}`,
    filesTitle: "Que voulez-vous sauvegarder ?",
    filesIntro: "Donnez un nom à la sauvegarde, puis cochez les dossiers et les fichiers à protéger.",
    editTitle: (name: string) => `Fichiers de « ${name} »`,
    editIntro: "Les versions déjà enregistrées ne changent pas.",
    save: "Enregistrer",
    name: "Nom de la sauvegarde",
    namePlaceholder: "Par exemple : Documents de travail",
    choose: "Choix des fichiers",
    homeFolder: "Dossier personnel",
    size: "Taille",
    showHidden: "Afficher les éléments cachés",
    more: (n: number) => `Afficher ${n} éléments de plus`,
    unreadable: "Ce dossier ne peut pas être ouvert",
    emptyFolder: "Dossier vide",
    open: (name: string) => `Ouvrir ${name}`,
    fold: (name: string) => `Fermer ${name}`,
    needed: "Espace requis pour la première copie",
    neededMax: "Au plus, avant compression",
    computing: "Calcul en cours…",
    files: (n: string, one: boolean) => (one ? "1 fichier" : `${n} fichiers`),
    unreadableCount: (n: number) =>
      n === 1 ? "1 élément illisible" : `${n} éléments illisibles`,
    nothing: "Aucun élément coché",
    newFiles: "Ce qui s’ajoute plus tard dans un dossier coché est sauvegardé aussi.",
    skipTemporary: "Ignorer les fichiers temporaires",
    skipTemporaryHelp: "Corbeille, caches, fichiers *.tmp et ~$*",
    skipNames: "Exclure d’autres fichiers",
    skipNamesHelp: "Un nom par ligne. L’étoile remplace n’importe quoi, comme *.iso.",
    destinationTitle: "Où ranger la sauvegarde ?",
    destinationIntro:
      "Choisissez de préférence un disque externe. Les NAS, les clouds et les serveurs arrivent dans une prochaine étape.",
    disk: "Disque",
    systemDisk: "Disque de l’ordinateur",
    folder: "Dossier",
    freeOf: (free: string, total: string) => `${free} libres sur ${total}`,
    required: (size: string) => `${size} requis au plus`,
    used: "Espace utilisé",
    sameDisk:
      "Ce disque contient aussi vos fichiers. S’il brise, vous perdez les originaux et la sauvegarde.",
    tooSmall: "Il n’y a pas assez d’espace sur ce disque.",
    enough: "Il y a assez d’espace",
    inUse: "Ce dossier contient déjà quelque chose. Changez le nom de la sauvegarde ou le dossier.",
    createdIn: (folder: string) => `La sauvegarde sera rangée dans ${folder}`,
    protectionTitle: "Protéger votre sauvegarde",
    protectionIntro:
      "Vos fichiers sont chiffrés dans un coffre. Personne ne peut les lire sans votre mot de passe ou votre clé.",
    password: "Mot de passe du coffre",
    passwordHelp: "Au moins 10 caractères. Une phrase facile à retenir convient bien.",
    confirm: "Confirmer le mot de passe",
    mismatch: "Les deux mots de passe sont différents.",
    key: "Clé de récupération",
    passwordField: "Mot de passe",
    keyHelp: "Elle ouvre le coffre si vous oubliez le mot de passe.",
    print: "Imprimer",
    saveKey: "Enregistrer",
    copyKey: "Copier",
    copied: "Copiée",
    saved: "Enregistrée",
    keyStored: "J’ai rangé la clé ailleurs que sur cet ordinateur",
    keyWarning:
      "Sans le mot de passe ni la clé, personne ne peut récupérer vos fichiers, même pas nous.",
    keyFile: "BackupMe - clé de récupération.txt",
    keySheet: (name: string, key: string) =>
      `Clé de récupération BackupMe\n\nSauvegarde : ${name}\nClé : ${key}\n\nGardez cette clé ailleurs que sur l’ordinateur et le disque de sauvegarde. Toute personne qui a la clé et le disque peut lire vos fichiers.\n`,
    summaryTitle: "Tout est prêt",
    summaryIntro: "Vérifiez, puis lancez la première sauvegarde.",
    summary: {
      files: "Fichiers",
      destination: "Destination",
      protection: "Protection",
      schedule: "Horaire",
      keep: "Conservation",
    },
    chosen: (n: number) => (n === 1 ? "1 élément coché" : `${n} éléments cochés`),
    protectionValue: "Coffre chiffré",
    protectionDetail: "Mot de passe choisi, clé de récupération rangée",
    create: "Créer et sauvegarder maintenant",
    creating: "Création du coffre…",
  },
  recover: {
    title: "Récupérer des fichiers",
    intro: "Choisissez une date, puis cochez ce que vous voulez retrouver.",
    backup: "Sauvegarde",
    openOther: "Ouvrir une autre sauvegarde…",
    otherTitle: "Ouvrir une autre sauvegarde",
    otherHelp: "Choisissez le dossier de la sauvegarde, par exemple sur le disque d’un ordinateur perdu.",
    none: "Aucune sauvegarde dans la liste. Vous pouvez ouvrir celle d’un autre ordinateur.",
    versions: "Versions",
    noVersion: "Aucune version pour l’instant. Lancez d’abord cette sauvegarde.",
    files: "Fichiers",
    root: "Tout",
    versionOf: (date: string) => `Version du ${date}`,
    fromComputer: (name: string) => `Ordinateur : ${name}`,
    states: { same: "Identique", changed: "Modifié depuis", missing: "Supprimé depuis", unknown: "" },
    where: "Où les remettre ?",
    beside: "À côté de l’original",
    besideHelp: "Rien n’est remplacé",
    folder: "Dans un autre dossier",
    folderHelp: "Vous choisissez où",
    replace: "Remplacer l’original",
    replaceHelp: "Une confirmation est demandée",
    replaceTitle: "Remplacer les fichiers actuels ?",
    replaceWarning:
      "Les fichiers actuels du même nom seront remplacés par ceux de la version choisie. Les changements faits depuis seront perdus.",
    replaceConfirm: "Remplacer",
    all: "Tout restaurer",
    some: (n: number) =>
      n === 0 ? "Cochez un élément" : n === 1 ? "Restaurer 1 élément" : `Restaurer ${n} éléments`,
    passwordAsked: "Le mot de passe du coffre sera demandé.",
    running: "Restauration en cours…",
    done: "Restauration terminée et vérifiée",
    doneProblems: (n: number) =>
      n === 1
        ? "Restauration terminée, mais 1 élément a un problème"
        : `Restauration terminée, mais ${n} éléments ont un problème`,
    label: (date: string) => `restauré ${date}`,
  },
  ask: {
    password: "Mot de passe ou clé de récupération",
    restore: "Mot de passe du coffre",
    keyMissing:
      "Cet ordinateur n’a pas la clé de ce coffre. Entrez le mot de passe pour continuer.",
    ok: "Continuer",
    show: "Afficher",
  },
  errors: {
    invalid_name: "Ce nom ne peut pas servir. Utilisez des lettres ou des chiffres.",
    invalid_pattern: "Ce nom à exclure n’est pas valide :",
    name_taken: "Une autre sauvegarde porte déjà ce nom.",
    password_too_short: "Le mot de passe doit avoir au moins 10 caractères.",
    nothing_selected: "Cochez au moins un dossier ou un fichier.",
    sources_missing:
      "Aucun des fichiers choisis n’est accessible. Leur disque est peut-être débranché.",
    destination_in_use: "Ce dossier contient déjà quelque chose. Choisissez un autre nom ou un autre dossier.",
    destination_unwritable: "Impossible d’écrire dans ce dossier.",
    not_enough_space: (required: string, free: string) =>
      `Il manque de la place : ${required} requis, ${free} libres. Rien n’a été effacé.`,
    key_missing: "La clé de ce coffre manque sur cet ordinateur.",
    wrong_password: "Ce mot de passe ou cette clé n’ouvre pas le coffre.",
    vault_missing: "Coffre introuvable. Le disque est peut-être débranché.",
    disk_full: "Le disque est plein. Vos versions précédentes sont intactes.",
    cancelled: "Arrêté.",
    invalid_schedule: "Cet horaire n’est pas valide.",
    busy: "Un autre travail est déjà en cours. Attendez qu’il finisse.",
    deferred: "Remise à plus tard : pause ou batterie.",
    not_found: "Cette sauvegarde n’est plus dans la liste.",
    other: "Une erreur est survenue.",
  },
  history: {
    title: "Historique",
    intro: "Tout ce qui a été fait dans BackupMe ou par BackupMe, du plus récent au plus ancien.",
    show: "Afficher",
    filters: {
      all: "Tout",
      backups: "Sauvegardes",
      restores: "Restaurations",
      changes: "Changements",
      problems: "Problèmes",
    },
    which: "Sauvegarde",
    every: "Toutes les sauvegardes",
    empty: "Rien ici pour l’instant.",
    more: "Afficher plus",
    date: "Date",
    action: "Action",
    result: "Résultat",
    length: "Durée",
    actions: {
      create: "Création de la sauvegarde",
      backup: "Sauvegarde",
      clean: "Ménage des anciennes versions",
      check: "Contrôle du coffre",
      restore: "Restauration",
      delete_version: "Suppression d’une version",
      edit_files: "Fichiers modifiés",
      edit_options: "Horaire modifié",
      pause: "Sauvegarde suspendue",
      resume: "Sauvegarde reprise",
      remove: "Sauvegarde retirée",
      preferences: "Réglages modifiés",
      pause_all: "Pause d’une heure",
      resume_all: "Fin de la pause",
      install_service: "Installation du service",
      remove_service: "Retrait du service",
      allow_open_files: "Fichiers ouverts permis",
      deny_open_files: "Fichiers ouverts non permis",
    },
    states: {
      running: "En cours",
      success: "Réussie",
      incomplete: "Réussie, avec des fichiers manquants",
      failed: "Échouée",
      cancelled: "Arrêtée",
      interrupted: "Interrompue",
    },
    done: "Fait",
    interrupted: "BackupMe ou l’ordinateur s’est arrêté pendant cette action.",
    automatic: "automatique",
    byHand: "lancée à la main",
    files: (n: string, one: boolean) => `${n} ${one ? "fichier" : "fichiers"}`,
    removed: (n: number) => (n === 1 ? "1 version effacée" : `${n} versions effacées`),
    version: (date: string) => `Version du ${date}`,
    place: (path: string) => `Vers ${path}`,
    times: (n: number) => `${n} essais ce jour-là`,
  },
  help: "Aide",
  helpPages: "Pages d’aide",
  title: "État du service",
  intro: "Le service fait les sauvegardes, même quand cette fenêtre est fermée.",
  checking: "Vérification…",
  running: "Le service fonctionne",
  unreachable: "Le service ne répond pas",
  unreachableHelp: "Il est arrêté ou pas encore installé sur cet ordinateur.",
  retry: "Vérifier de nouveau",
  version: "Version du service",
  restic: "Moteur restic",
  resticMissing: "Introuvable",
  uptime: "Actif depuis",
  test: "Essai de sauvegarde",
  testIntro:
    "Crée un dossier témoin, le sauvegarde, le restaure et compare chaque fichier. Vos fichiers ne sont pas touchés.",
  runTest: "Lancer l’essai",
  testing: "Essai en cours…",
  testOk: "Essai réussi : les fichiers restaurés sont identiques.",
  testFailed: "Essai échoué",
  access: "Accès à vos dossiers",
  accessIntro: "Dossiers que le service peut lire sur cet ordinateur.",
  allowed: "Accès permis",
  denied: "Accès refusé",
  partial: "Accès partiel",
  absent: "Aucun dossier",
  steps: {
    prepare: "Préparer le dossier témoin",
    create_repository: "Créer le dépôt chiffré",
    backup: "Sauvegarder",
    verify: "Relire le dépôt",
    reject_wrong_password: "Refuser un mauvais mot de passe",
    restore: "Restaurer",
    compare: "Comparer les fichiers",
  },
  folders: {
    Desktop: "Bureau",
    Documents: "Documents",
    Downloads: "Téléchargements",
    "Library/Mail": "Courriel (Mail)",
    "Library/Mobile Documents": "iCloud Drive",
    "/Volumes": "Disques externes",
  } as Record<string, string>,
};

const en: typeof fr = {
  ui: {
    backups: "My backups",
    restore: "Restore",
    settings: "Settings",
    save: "Save",
    menu: "Main menu",
    cancel: "Cancel",
    back: "Back",
    next: "Continue",
    close: "Close",
    remove: "Remove",
    edit: "Edit",
    browse: "Browse…",
    loading: "Loading…",
    unknown: "Unknown",
  },
  home: {
    newBackup: "New backup",
    empty: "No backups yet",
    emptyHelp:
      "Choose the folders to protect and a disk to keep them on. It takes a few minutes to set up.",
    never: "Never run",
    running: (percent) => `Running, ${percent}`,
    preparing: "Preparing…",
    queued: "Waiting for another job…",
    next: (date) => `Next: ${date}`,
    retry: (date) => `Next try: ${date}`,
    details: "Details",
    pausedAll: (date) => `Automatic backups paused until ${date}`,
    resume: "Resume now",
    byHand: "By hand only",
    done: (size, total) => `${size} of ${total}`,
    run: "Back up now",
    stop: "Stop",
    outcomes: {
      success: "Successful",
      incomplete: "Done, with missing files",
      failed: "Failed",
      cancelled: "Stopped",
    },
    lastRuns: "Results of the latest backups",
    added: (size) => `${size} added`,
    missingFiles: (n) => (n === 1 ? "1 item could not be read" : `${n} items could not be read`),
    seeList: "See the list",
    forgetTitle: (name) => `Remove “${name}” from the list?`,
    forgetHelp: (folder) =>
      `The vault and its versions stay in ${folder}. You can still open it from Restore.`,
    closeTitle: "Work is in progress",
    closeHelp:
      "Closing BackupMe stops it. Your earlier versions stay intact, and the next backup reuses what is already copied.",
    closeConfirm: "Stop and close",
    closeStay: "Keep working",
  },
  schedule: {
    title: "When to back up, and how long to keep it?",
    intro: "Was the computer off at the planned time? The backup runs as soon as it is back.",
    frequency: "Frequency",
    every: { hour: "Every hour", day: "Every day", week: "Every week", month: "Every month", manual: "By hand" },
    time: "At what time?",
    minute: "At what minute?",
    weekday: "Which day?",
    monthday: "Which day of the month?",
    lastDay: "A shorter month runs it on its last day.",
    keepTitle: "At each backup",
    keep: {
      history: "Keep earlier versions",
      last: "Replace the earlier version",
      all: "Keep every version",
    },
    keepHelp: {
      history: "Only changes are copied. Versions from the last day are kept, then 7 days, 4 weeks and 12 months.",
      last: "A single version, the latest. The earlier one is deleted once the new one is complete.",
      all: "Nothing is deleted. The space used grows without limit.",
    },
    keepShort: {
      history: "7 days, 4 weeks and 12 months",
      last: "The latest version only",
      all: "Every version",
    },
    fullTitle: "If space runs out",
    full: { stop: "Warn me and stop", make_room: "Delete the oldest versions" },
    fullHelp: {
      stop: "Nothing is deleted without you.",
      make_room: "Always keeping at least the 5 latest.",
    },
    reserve: "Reserve space on this disk",
    reserveHelp: "BackupMe sets this space aside so nothing else can fill it.",
    reserveSize: "Reserved space, in GB",
    catchUp: "Catches up if the computer was off",
    hourly: (minute) => `Every hour, at minute ${minute}`,
    daily: (time) => `Every day at ${time}`,
    weekly: (day, time) => `Every ${day} at ${time}`,
    monthly: (day, time) => `On day ${day} of every month at ${time}`,
    manual: "By hand",
  },
  detail: {
    back: "My backups",
    recent: "Latest backups",
    date: "Date",
    result: "Result",
    changes: "Changes",
    length: "Duration",
    caught: "started by hand",
    protection: "Your files",
    versions: "Available versions",
    lastCheck: "Last vault check",
    notChecked: "Not done yet",
    checkHelp: "Once a week, BackupMe reads back part of the vault. All of it is read within 12 weeks.",
    destination: "Destination",
    disconnected: "Disk not found",
    schedule: "Schedule",
    keep: "Versions kept",
    editFiles: "Change files",
    editSchedule: "Change schedule",
    pause: "Suspend",
    resume: "Resume",
    paused: "Suspended",
    remove: "Remove",
    seeVersions: "Manage versions",
    deleteVersion: "Delete",
    deleteTitle: (date) => `Delete the version of ${date}?`,
    deleteHelp: "It is gone for good. The other versions stay intact.",
    deleteConfirm: "Delete the version",
    whatToDo: "What to do",
    retry: "Try again now",
    freed: "I freed up space, resume",
  },
  alerts: {
    failed: "The last backup failed",
    late: (days) => (days === 1 ? "No success for 1 day" : `No success for ${days} days`),
    damaged: "Some data in the vault is damaged",
    low_space: (free) => `Only ${free} left on the disk`,
    see: "See the problem",
    protected: (n, of) =>
      of === 1
        ? n === 1
          ? "Your backup has no problem"
          : "Your backup has a problem"
        : n > 0
          ? `${n} of ${of} backups ${n === 1 ? "has" : "have"} no problem`
          : "Your backups need your attention",
    steps: {
      vault_missing: [
        "Plug the backup disk back in and check that the computer sees it.",
        "On Windows, its letter may have changed. Give it the same one again.",
      ],
      space: [
        "Free up space on the backup disk.",
        "Or delete old versions, lower on this page.",
        "Or let BackupMe delete the oldest ones, in Change schedule.",
      ],
      sources_missing: ["Plug in the disk that holds your files.", "If you moved them, choose them again."],
      key: ["Start the backup and enter the vault password. Once is enough."],
      damaged: [
        "Do not delete anything. Intact files can still be restored.",
        "Create a new backup, preferably on another disk. This one may be failing.",
      ],
      late: ["Check that the computer and the backup disk are on at the planned time.", "Start the backup now to check that it succeeds."],
      other: ["Try again. If the error comes back, write down the message shown."],
    },
    safe: "Your earlier versions are intact, but changes made since then are not protected.",
  },
  settings: {
    title: "Settings",
    intro: "They apply to all your backups.",
    start: "Startup",
    startWith: "Show the BackupMe icon when you sign in",
    startWithHelp: "Planned backups run even without it, and even when nobody is signed in.",
    stay: "Stay active when the window is closed",
    stayHelp: "The icon near the clock shows that all is well, and alerts keep coming.",
    speed: "Speed",
    speeds: { quiet: "Quiet", normal: "Normal", max: "Maximum" },
    speedHelp: {
      quiet: "Lets your other programs go first. You should not notice anything.",
      normal: "Faster, with a slight effect possible on large files.",
      max: "Finishes as fast as possible. Best when you are not using the computer.",
    },
    limit: "Write limit, in MB per second",
    limitHelp: "0 for no limit.",
    battery: "Wait when the computer is on battery",
    alerts: "Alerts",
    late: "Warn me if nothing has succeeded for",
    days: (n) => (n === 1 ? "1 day" : `${n} days`),
    low: "Warn me when less than this is left",
    free: (p) => `${p} free space`,
    success: "Also confirm successful backups",
    open: "Open files",
    openFiles: "Back up files that are open, such as Outlook’s",
    openHelp:
      "Your backups then run with all the rights of your administrator account. Windows will ask for your approval. A standard account cannot use this.",
  },
  service: {
    missing: "Automatic backups are stopped",
    missingHelp: "The BackupMe service must be installed once. Your computer will ask for an administrator’s approval.",
    outdated: "The service needs an update",
    outdatedHelp: "Its version differs from BackupMe’s. Your computer will ask for an administrator’s approval.",
    install: "Install the service",
    update: "Update the service",
    uninstall: "Remove the service",
    uninstallTitle: "Remove the service?",
    uninstallHelp: "Automatic backups will stop. Your backups and their versions stay in place.",
    working: "Waiting for your approval…",
    diskAccess: "macOS protects some folders",
    diskAccessHelp:
      "In the Settings window, add “backupme-service”, shown in the Finder, then turn on its switch.",
    diskAccessOpen: "Give access",
  },
  wizard: {
    title: "New backup",
    rail: "Setup steps",
    steps: ["Files", "Destination", "Protection", "Schedule", "Summary"],
    step: (n, of) => `Step ${n} of ${of}`,
    filesTitle: "What do you want to back up?",
    filesIntro: "Name the backup, then check the folders and files to protect.",
    editTitle: (name) => `Files in “${name}”`,
    editIntro: "Versions already saved do not change.",
    save: "Save",
    name: "Backup name",
    namePlaceholder: "For example: Work documents",
    choose: "File selection",
    homeFolder: "Home folder",
    size: "Size",
    showHidden: "Show hidden items",
    more: (n) => `Show ${n} more items`,
    unreadable: "This folder cannot be opened",
    emptyFolder: "Empty folder",
    open: (name) => `Open ${name}`,
    fold: (name) => `Close ${name}`,
    needed: "Space needed for the first copy",
    neededMax: "At most, before compression",
    computing: "Calculating…",
    files: (n, one) => (one ? "1 file" : `${n} files`),
    unreadableCount: (n) => (n === 1 ? "1 unreadable item" : `${n} unreadable items`),
    nothing: "Nothing checked",
    newFiles: "Anything added later to a checked folder is backed up too.",
    skipTemporary: "Skip temporary files",
    skipTemporaryHelp: "Trash, caches, *.tmp and ~$* files",
    skipNames: "Exclude other files",
    skipNamesHelp: "One name per line. A star stands for anything, as in *.iso.",
    destinationTitle: "Where should the backup go?",
    destinationIntro:
      "An external disk is best. NAS, cloud and server destinations come in a later step.",
    disk: "Disk",
    systemDisk: "Computer disk",
    folder: "Folder",
    freeOf: (free, total) => `${free} free of ${total}`,
    required: (size) => `${size} needed at most`,
    used: "Used space",
    sameDisk:
      "This disk also holds your files. If it fails, you lose both the originals and the backup.",
    tooSmall: "There is not enough space on this disk.",
    enough: "There is enough space",
    inUse: "This folder already contains something. Change the backup name or the folder.",
    createdIn: (folder) => `The backup will be kept in ${folder}`,
    protectionTitle: "Protect your backup",
    protectionIntro:
      "Your files are encrypted in a vault. Nobody can read them without your password or your key.",
    password: "Vault password",
    passwordHelp: "At least 10 characters. A phrase you remember easily works well.",
    confirm: "Confirm the password",
    mismatch: "The two passwords are different.",
    key: "Recovery key",
    passwordField: "Password",
    keyHelp: "It opens the vault if you forget the password.",
    print: "Print",
    saveKey: "Save",
    copyKey: "Copy",
    copied: "Copied",
    saved: "Saved",
    keyStored: "I stored the key somewhere other than this computer",
    keyWarning: "Without the password or the key, nobody can recover your files, not even us.",
    keyFile: "BackupMe - recovery key.txt",
    keySheet: (name, key) =>
      `BackupMe recovery key\n\nBackup: ${name}\nKey: ${key}\n\nKeep this key away from the computer and the backup disk. Anyone who has the key and the disk can read your files.\n`,
    summaryTitle: "Everything is ready",
    summaryIntro: "Check, then start the first backup.",
    summary: {
      files: "Files",
      destination: "Destination",
      protection: "Protection",
      schedule: "Schedule",
      keep: "Versions kept",
    },
    chosen: (n) => (n === 1 ? "1 item checked" : `${n} items checked`),
    protectionValue: "Encrypted vault",
    protectionDetail: "Password chosen, recovery key stored",
    create: "Create and back up now",
    creating: "Creating the vault…",
  },
  recover: {
    title: "Get files back",
    intro: "Choose a date, then check what you want back.",
    backup: "Backup",
    openOther: "Open another backup…",
    otherTitle: "Open another backup",
    otherHelp: "Choose the backup folder, for example on the disk of a lost computer.",
    none: "No backup in the list. You can open one from another computer.",
    versions: "Versions",
    noVersion: "No version yet. Run this backup first.",
    files: "Files",
    root: "All",
    versionOf: (date) => `Version of ${date}`,
    fromComputer: (name) => `Computer: ${name}`,
    states: { same: "Identical", changed: "Changed since", missing: "Deleted since", unknown: "" },
    where: "Where should they go?",
    beside: "Next to the original",
    besideHelp: "Nothing is replaced",
    folder: "In another folder",
    folderHelp: "You choose where",
    replace: "Replace the original",
    replaceHelp: "You will be asked to confirm",
    replaceTitle: "Replace the current files?",
    replaceWarning:
      "Current files with the same name will be replaced by the chosen version. Changes made since then will be lost.",
    replaceConfirm: "Replace",
    all: "Restore everything",
    some: (n) => (n === 0 ? "Check an item" : n === 1 ? "Restore 1 item" : `Restore ${n} items`),
    passwordAsked: "You will be asked for the vault password.",
    running: "Restoring…",
    done: "Restore finished and verified",
    doneProblems: (n) =>
      n === 1
        ? "Restore finished, but 1 item has a problem"
        : `Restore finished, but ${n} items have a problem`,
    label: (date) => `restored ${date}`,
  },
  ask: {
    password: "Password or recovery key",
    restore: "Vault password",
    keyMissing: "This computer does not have the key to this vault. Enter the password to continue.",
    ok: "Continue",
    show: "Show",
  },
  errors: {
    invalid_name: "This name cannot be used. Use letters or numbers.",
    invalid_pattern: "This name to exclude is not valid:",
    name_taken: "Another backup already has this name.",
    password_too_short: "The password must have at least 10 characters.",
    nothing_selected: "Check at least one folder or file.",
    sources_missing: "None of the chosen files can be reached. Their disk may be unplugged.",
    destination_in_use: "This folder already contains something. Choose another name or folder.",
    destination_unwritable: "Cannot write to this folder.",
    not_enough_space: (required, free) =>
      `Not enough space: ${required} needed, ${free} free. Nothing was deleted.`,
    key_missing: "This computer does not have the key to this vault.",
    wrong_password: "This password or key does not open the vault.",
    vault_missing: "Vault not found. The disk may be unplugged.",
    disk_full: "The disk is full. Your earlier versions are intact.",
    cancelled: "Stopped.",
    invalid_schedule: "This schedule is not valid.",
    busy: "Another job is already running. Wait for it to finish.",
    deferred: "Put off: paused or on battery.",
    not_found: "This backup is no longer in the list.",
    other: "Something went wrong.",
  },
  history: {
    title: "History",
    intro: "Everything done in BackupMe or by BackupMe, newest first.",
    show: "Show",
    filters: {
      all: "All",
      backups: "Backups",
      restores: "Restores",
      changes: "Changes",
      problems: "Problems",
    },
    which: "Backup",
    every: "All backups",
    empty: "Nothing here yet.",
    more: "Show more",
    date: "Date",
    action: "Action",
    result: "Result",
    length: "Duration",
    actions: {
      create: "Backup created",
      backup: "Backup",
      clean: "Old versions cleaned up",
      check: "Vault check",
      restore: "Restore",
      delete_version: "Version deleted",
      edit_files: "Files changed",
      edit_options: "Schedule changed",
      pause: "Backup suspended",
      resume: "Backup resumed",
      remove: "Backup removed",
      preferences: "Settings changed",
      pause_all: "One-hour pause",
      resume_all: "End of the pause",
      install_service: "Service installed",
      remove_service: "Service removed",
      allow_open_files: "Open files allowed",
      deny_open_files: "Open files not allowed",
    },
    states: {
      running: "In progress",
      success: "Successful",
      incomplete: "Done, with missing files",
      failed: "Failed",
      cancelled: "Stopped",
      interrupted: "Interrupted",
    },
    done: "Done",
    interrupted: "BackupMe or the computer stopped during this action.",
    automatic: "automatic",
    byHand: "started by hand",
    files: (n, one) => `${n} ${one ? "file" : "files"}`,
    removed: (n) => (n === 1 ? "1 version deleted" : `${n} versions deleted`),
    version: (date) => `Version from ${date}`,
    place: (path) => `To ${path}`,
    times: (n) => `${n} attempts that day`,
  },
  help: "Help",
  helpPages: "Help pages",
  title: "Service status",
  intro: "The service runs your backups, even when this window is closed.",
  checking: "Checking…",
  running: "The service is running",
  unreachable: "The service is not responding",
  unreachableHelp: "It is stopped or not installed on this computer yet.",
  retry: "Check again",
  version: "Service version",
  restic: "restic engine",
  resticMissing: "Not found",
  uptime: "Running for",
  test: "Backup test",
  testIntro:
    "Creates a sample folder, backs it up, restores it and compares every file. Your files are not touched.",
  runTest: "Run the test",
  testing: "Test running…",
  testOk: "Test passed: the restored files are identical.",
  testFailed: "Test failed",
  access: "Access to your folders",
  accessIntro: "Folders the service can read on this computer.",
  allowed: "Access allowed",
  denied: "Access denied",
  partial: "Partial access",
  absent: "No folder",
  steps: {
    prepare: "Prepare the sample folder",
    create_repository: "Create the encrypted repository",
    backup: "Back up",
    verify: "Read the repository back",
    reject_wrong_password: "Reject a wrong password",
    restore: "Restore",
    compare: "Compare the files",
  },
  folders: {
    Desktop: "Desktop",
    Documents: "Documents",
    Downloads: "Downloads",
    "Library/Mail": "Mail",
    "Library/Mobile Documents": "iCloud Drive",
    "/Volumes": "External drives",
  },
};

export const locale = navigator.language.toLowerCase().startsWith("fr") ? "fr" : "en";
export const t = locale === "fr" ? fr : en;
export type StepName = keyof typeof fr.steps;

const UNITS =
  locale === "fr" ? ["o", "Ko", "Mo", "Go", "To", "Po"] : ["B", "KB", "MB", "GB", "TB", "PB"];

export function bytes(n: number): string {
  let i = 0;
  while (n >= 999.95 && i < UNITS.length - 1) {
    n /= 1000;
    i++;
  }
  const digits = i > 0 && n < 100 ? 1 : 0;
  const text = n.toLocaleString(locale, { maximumFractionDigits: digits });
  return `${text} ${UNITS[i]}`;
}

export const number = (n: number): string => n.toLocaleString(locale);
export const percent = (n: number): string =>
  n.toLocaleString(locale, { style: "percent", maximumFractionDigits: 0 });

export function when(iso: string): string {
  return new Date(iso).toLocaleString(locale, { dateStyle: "long", timeStyle: "short" });
}

const clock = (d: Date): string => {
  if (locale === "en") return d.toLocaleTimeString("en", { hour: "numeric", minute: "2-digit" });
  const m = d.getMinutes();
  // Espaces insécables : une heure ne se coupe pas en deux lignes.
  return `${d.getHours()}\u00a0h${m ? `\u00a0${String(m).padStart(2, "0")}` : ""}`;
};

/** Date proche : « aujourd’hui à 20 h », « demain à 8 h ». */
export function soon(iso: string): string {
  const d = new Date(iso);
  const start = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const days = Math.round((start(d) - start(new Date())) / 86_400_000);
  const day =
    Math.abs(days) <= 1
      ? new Intl.RelativeTimeFormat(locale, { numeric: "auto" }).format(days, "day")
      : d.toLocaleDateString(locale, { weekday: "long", day: "numeric", month: "long" });
  return `${day} ${locale === "fr" ? "à" : "at"} ${clock(d)}`;
}

/** Jour de la semaine, de 1 (lundi) à 7. Le 1er janvier 2024 était un lundi. */
export const weekday = (n: number): string =>
  new Date(2024, 0, n).toLocaleDateString(locale, { weekday: "long" });

export function scheduleText(s: Schedule): string {
  if (s.every === "manual") return t.schedule.manual;
  if (s.every === "hour") return t.schedule.hourly(String(s.minute).padStart(2, "0"));
  const time = clock(new Date(2024, 0, 1, s.hour, s.minute));
  if (s.every === "day") return t.schedule.daily(time);
  if (s.every === "week") return t.schedule.weekly(weekday(s.weekday), time);
  const day = locale === "fr" && s.day === 1 ? "1er" : String(s.day);
  return t.schedule.monthly(day, time);
}

/** Date locale pour un nom de fichier. */
export function today(): string {
  const d = new Date();
  const two = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
}

export function errorText(e: Failure): string {
  switch (e.code) {
    case "not_enough_space":
      return t.errors.not_enough_space(bytes(e.required), bytes(e.free));
    case "invalid_pattern":
      return `${t.errors.invalid_pattern} ${e.pattern}`;
    case "destination_unwritable":
    case "other":
      return `${t.errors[e.code]} ${e.detail}`;
    default:
      return t.errors[e.code];
  }
}

export function duration(seconds: number): string {
  const [value, unit] =
    seconds < 60
      ? ([seconds, "second"] as const)
      : seconds < 3600
        ? ([Math.floor(seconds / 60), "minute"] as const)
        : seconds < 86400
          ? ([Math.floor(seconds / 3600), "hour"] as const)
          : ([Math.floor(seconds / 86400), "day"] as const);
  return new Intl.NumberFormat(locale, { style: "unit", unit, unitDisplay: "long" }).format(value);
}
