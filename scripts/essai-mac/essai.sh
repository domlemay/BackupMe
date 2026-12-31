#!/bin/bash
# Installe le service BackupMe sur ce Mac et note ce qu'il peut faire.
#   essai.sh          installe, puis fait l'essai
#   essai.sh acces    guide l'accès complet au disque, puis refait l'essai
#   essai.sh retirer  retire le service
set -u
cd "$(dirname "$0")" || exit 1
SERVICE=./backupme-service
INSTALLE="/Library/Application Support/BackupMe/bin/backupme-service"
RESULTAT=resultat.txt

attendre() {
  for _ in 1 2 3 4 5 6 7 8 9 10; do "$SERVICE" status >/dev/null 2>&1 && return; sleep 1; done
  echo "Le service ne répond pas. Voir /Library/Logs/BackupMe.log"; exit 1
}

if [ ! -f restic ] && [ -f restic.bz2 ]; then bunzip2 -k restic.bz2 || exit 1; fi
xattr -d com.apple.quarantine "$SERVICE" ./restic 2>/dev/null
chmod +x "$SERVICE" ./restic
# Un Mac Apple Silicon refuse tout programme sans signature, même locale.
codesign --verify "$SERVICE" 2>/dev/null || codesign --force --sign - "$SERVICE" || exit 1

if [ "${1:-}" = "retirer" ]; then
  sudo "$SERVICE" uninstall && echo "Service retiré."
  exit
fi

echo "Installation du service. Votre mot de passe de Mac est demandé."
sudo "$SERVICE" install || exit 1
attendre

if [ "${1:-}" = "acces" ]; then
  open -R "$INSTALLE"
  open "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"
  cat <<'TEXTE'

Deux fenêtres s'ouvrent : le Finder et les Réglages.
  1. Glissez « backupme-service » du Finder vers la liste « Accès complet au disque ».
  2. Vérifiez que son interrupteur est activé.
TEXTE
  read -r -p "Appuyez ensuite sur Entrée ici. "
  sudo launchctl kickstart -k system/app.backupme.service || exit 1
  sleep 1
  attendre
fi

{
  echo "=== $(date) ${1:-} ==="
  sw_vers
  echo "Architecture : $(uname -m)"
  echo "--- état";  "$SERVICE" status
  echo "--- essai"; "$SERVICE" selftest
  echo "--- accès du service et de restic"; "$SERVICE" access
} 2>&1 | tee -a "$RESULTAT"

echo
echo "Terminé. Le résultat est dans $PWD/$RESULTAT"
