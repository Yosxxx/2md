; Claude keeps the helper running, and Windows cannot replace or delete a program
; that is in use. Claude starts it again the next time Claude is opened.
!macro STOP_HELPER
  nsExec::Exec 'taskkill /F /IM doc2md-helper.exe'
  Pop $0
  Sleep 500
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro STOP_HELPER
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Leave Claude's settings alone when this is only an update.
  ${If} $UpdateMode <> 1
    nsExec::Exec '"$INSTDIR\${MAINBINARYNAME}.exe" --disconnect-all'
    Pop $0
  ${EndIf}
  !insertmacro STOP_HELPER
!macroend
