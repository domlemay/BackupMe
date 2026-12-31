const fr = {
  nav: "État",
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
  nav: "Status",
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
