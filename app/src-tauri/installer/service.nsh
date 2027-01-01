; Le service s'installe et se retire avec l'application : une seule demande
; d'accord, et rien qui reste derrière.

!macro NSIS_HOOK_PREINSTALL
  ; Le service d'une version précédente tient peut-être ces fichiers.
  nsExec::Exec '"$SYSDIR\net.exe" stop BackupMe'
  Pop $0
!macroend

!macro NSIS_HOOK_POSTINSTALL
  DetailPrint "BackupMe : service"
  nsExec::ExecToLog '"$INSTDIR\backupme-service.exe" install'
  Pop $0
  ; Un échec n'empêche rien : la fenêtre propose d'installer le service.
  ${If} $0 != 0
    DetailPrint "BackupMe : service ($0)"
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    nsExec::ExecToLog '"$INSTDIR\backupme-service.exe" uninstall'
    Pop $0
  ${EndIf}
!macroend
