#!/bin/bash
# Installe le service BackupMe sur ce Mac et note ce qu'il peut faire.
# Seule l'installation demande le mot de passe administrateur.
set -u
cd "$(dirname "$0")" || exit 1
SERVICE=./backupme-service
RESULTAT=resultat.txt

if [ "${1:-}" = "retirer" ]; then
  sudo "$SERVICE" uninstall && echo "Service retiré."
  exit
fi

if [ ! -f restic ] && [ -f restic.bz2 ]; then bunzip2 -k restic.bz2 || exit 1; fi
xattr -d com.apple.quarantine "$SERVICE" ./restic 2>/dev/null
chmod +x "$SERVICE" ./restic
# Un Mac Apple Silicon refuse tout programme sans signature, même locale.
codesign --verify "$SERVICE" 2>/dev/null || codesign --force --sign - "$SERVICE" || exit 1

if ! "$SERVICE" status >/dev/null 2>&1; then
  echo "Installation du service. Votre mot de passe de Mac est demandé."
  sudo "$SERVICE" install || exit 1
  for _ in 1 2 3 4 5 6 7 8 9 10; do "$SERVICE" status >/dev/null 2>&1 && break; sleep 1; done
fi

{
  echo "=== $(date) ==="
  sw_vers
  echo "Architecture : $(uname -m)"
  echo "--- état";  "$SERVICE" status
  echo "--- essai"; "$SERVICE" selftest
  echo "--- accès du service"; "$SERVICE" access
} 2>&1 | tee -a "$RESULTAT"

echo
echo "Terminé. Le résultat est dans $PWD/$RESULTAT"
