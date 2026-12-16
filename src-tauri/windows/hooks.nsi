!macro NSIS_HOOK_POSTINSTALL
  ${IfNot} ${Silent}
    MessageBox MB_YESNO|MB_ICONQUESTION "Start StickyDock automatically when Windows starts?" IDNO skip_stickydock_autostart
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "StickyDock" '"$INSTDIR\stickydock.exe" --minimized'
    skip_stickydock_autostart:
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "StickyDock"
!macroend
