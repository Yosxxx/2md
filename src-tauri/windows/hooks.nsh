; AI apps keep the helper running, and Windows cannot replace or delete a program
; that is in use. They start it again the next time they are opened.
!macro STOP_HELPER
  nsExec::Exec 'taskkill /F /IM doc2md-helper.exe'
  Pop $0
  Sleep 500
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro STOP_HELPER
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Installing a new version usually removes the old one first, which disconnects
  ; every AI app. This connects the same apps again.
  nsExec::Exec '"$INSTDIR\${MAINBINARYNAME}.exe" --reconnect'
  Pop $0
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ${If} $DeleteAppDataCheckboxState = 1
      nsExec::Exec '"$INSTDIR\${MAINBINARYNAME}.exe" --disconnect-all --forget'
    ${Else}
      nsExec::Exec '"$INSTDIR\${MAINBINARYNAME}.exe" --disconnect-all'
    ${EndIf}
    Pop $0
  ${EndIf}
  !insertmacro STOP_HELPER
!macroend
