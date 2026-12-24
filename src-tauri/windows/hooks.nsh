!macro DISCARD_OVERLAY
  Push $0
  Delete /REBOOTOK "$INSTDIR\drivebridge_overlay.dll.old"
  GetTempFileName $0 "$INSTDIR"
  Delete "$0"
  Rename "$INSTDIR\drivebridge_overlay.dll" "$0"
  Delete /REBOOTOK "$0"
  Pop $0
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro DISCARD_OVERLAY
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ExecWait '"$SYSDIR\regsvr32.exe" /s "$INSTDIR\drivebridge_overlay.dll"'
  IfFileExists "$INSTDIR\winfsp.msi" 0 winfsp_done
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\WinFsp" "InstallDir"
  StrCmp $0 "" 0 winfsp_ready
  ExecWait 'msiexec /i "$INSTDIR\winfsp.msi" /qn /norestart'
  winfsp_ready:
  Delete "$INSTDIR\winfsp.msi"
  winfsp_done:
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ExecWait '"$SYSDIR\regsvr32.exe" /u /s "$INSTDIR\drivebridge_overlay.dll"'
  !insertmacro DISCARD_OVERLAY
!macroend
