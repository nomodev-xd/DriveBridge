!macro NSIS_HOOK_PREINSTALL
  Delete /REBOOTOK "$INSTDIR\drivebridge_overlay.dll.old"
  Rename "$INSTDIR\drivebridge_overlay.dll" "$INSTDIR\drivebridge_overlay.dll.old"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ExecWait '"$SYSDIR\regsvr32.exe" /s "$INSTDIR\drivebridge_overlay.dll"'
  Delete /REBOOTOK "$INSTDIR\drivebridge_overlay.dll.old"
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
  Rename "$INSTDIR\drivebridge_overlay.dll" "$INSTDIR\drivebridge_overlay.dll.old"
  Delete /REBOOTOK "$INSTDIR\drivebridge_overlay.dll.old"
!macroend
