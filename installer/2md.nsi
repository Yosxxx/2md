; The installer, for the current user only. `npm run installer` builds it and passes VERSION, PROGRAM, FILES, ICON,
; OUT, and UNINSTALLER: a command that signs, copies or replaces the uninstaller, %1.
;
; It uses the same folder and the same registry keys as the installers up to 0.3.0, which were made by Tauri. So a new
; version takes the place of the old one, and connected AI apps keep working because no path changes.
; Options: /S installs without a window.

Unicode true
ManifestDPIAware true
ManifestDPIAwareness PerMonitorV2
SetCompressor /SOLID lzma
RequestExecutionLevel user

!include MUI2.nsh
!include LogicLib.nsh
!include FileFunc.nsh
!include x64.nsh

!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\2md"
!define PRODUCT_KEY "Software\2md\2md"
; What Tauri called the app. Only the folder of its browser is left of that.
!define OLD_DATA "$LOCALAPPDATA\app.2md.desktop"

Name "2md"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\2md"
InstallDirRegKey HKCU "${PRODUCT_KEY}" ""
BrandingText " "
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "2md"
VIAddVersionKey "FileDescription" "2md"
VIAddVersionKey "LegalCopyright" ""
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

!uninstfinalize '${UNINSTALLER}'

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\2md.exe"
!define MUI_FINISHPAGE_SHOWREADME
!define MUI_FINISHPAGE_SHOWREADME_TEXT "Create a desktop shortcut"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION DesktopShortcut
!insertmacro MUI_PAGE_FINISH

Var ForgetBox
Var Forget
!define MUI_PAGE_CUSTOMFUNCTION_SHOW un.ShowForget
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE un.ReadForget
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; Windows cannot replace a program that runs. The window can lose a list of converted files, so people are asked first.
; AI apps keep the helper running, and start it again the next time they need it.
!macro STOP_PROGRAMS UN
Function ${UN}StopPrograms
  again:
  nsExec::ExecToStack 'cmd /c $SYSDIR\tasklist.exe /FI "IMAGENAME eq 2md.exe" /NH | $SYSDIR\find.exe /I "2md.exe"'
  Pop $0
  Pop $1
  ${If} $0 == 0
    MessageBox MB_OKCANCEL|MB_ICONEXCLAMATION "2md is open. Close it, then click OK." /SD IDCANCEL IDOK again
    Abort
  ${EndIf}
  nsExec::Exec '$SYSDIR\taskkill.exe /F /IM 2md-helper.exe'
  Pop $0
  Sleep 500
FunctionEnd
!macroend
!insertmacro STOP_PROGRAMS ""
!insertmacro STOP_PROGRAMS "un."

; Someone may have chosen a folder that already had a "helper" or "licenses" of another program.
!macro REMOVE_FOLDERS
  ${If} ${FileExists} "$INSTDIR\helper\2md-helper.exe"
    RMDir /r "$INSTDIR\helper"
    RMDir /r "$INSTDIR\licenses"
  ${EndIf}
!macroend

Function DesktopShortcut
  CreateShortcut "$DESKTOP\2md.lnk" "$INSTDIR\2md.exe"
FunctionEnd

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "2md needs a 64-bit version of Windows." /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

Section Install
  Call StopPrograms
  SetOutPath "$INSTDIR"
  File "${PROGRAM}"
  ; Files of an older version must not stay behind.
  !insertmacro REMOVE_FOLDERS
  File /r "${FILES}\helper"
  File /r "${FILES}\licenses"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "${PRODUCT_KEY}" "" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "MainBinaryName" "2md.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "2md"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" '"$INSTDIR\2md.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "2md"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" '"$INSTDIR"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" "$0"

  CreateShortcut "$SMPROGRAMS\2md.lnk" "$INSTDIR\2md.exe"
  RMDir /r "${OLD_DATA}"

  ; When the old version was removed first, that disconnected every AI app. This connects the same apps again.
  nsExec::Exec '"$INSTDIR\2md.exe" --reconnect'
  Pop $0
SectionEnd

Function un.ShowForget
  FindWindow $0 "#32770" "" $HWNDPARENT
  System::Call 'user32::GetDpiForWindow(p r0) i .r1'
  ${If} $1 = 0
    StrCpy $1 96
  ${EndIf}
  IntOp $2 10 * $1
  IntOp $2 $2 / 96
  IntOp $3 100 * $1
  IntOp $3 $3 / 96
  IntOp $4 400 * $1
  IntOp $4 $4 / 96
  IntOp $5 25 * $1
  IntOp $5 $5 / 96
  System::Call 'user32::CreateWindowEx(i 0, t "BUTTON", t "Also delete the settings of 2md", i 0x50010003, i r2, i r3, i r4, i r5, p r0, p 0, p 0, p 0) p .s'
  Pop $ForgetBox
  SendMessage $HWNDPARENT ${WM_GETFONT} 0 0 $1
  SendMessage $ForgetBox ${WM_SETFONT} $1 1
FunctionEnd

Function un.ReadForget
  SendMessage $ForgetBox ${BM_GETCHECK} 0 0 $Forget
FunctionEnd

Section Uninstall
  Call un.StopPrograms
  ${If} $Forget = 1
    nsExec::Exec '"$INSTDIR\2md.exe" --disconnect-all --forget'
  ${Else}
    nsExec::Exec '"$INSTDIR\2md.exe" --disconnect-all'
  ${EndIf}
  Pop $0

  ; Only what was installed. People may have chosen a folder with other things in it.
  Delete "$INSTDIR\2md.exe"
  !insertmacro REMOVE_FOLDERS
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\2md.lnk"
  Delete "$DESKTOP\2md.lnk"
  RMDir /r "${OLD_DATA}"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  ${If} $Forget = 1
    DeleteRegKey HKCU "${PRODUCT_KEY}"
    DeleteRegKey /ifempty HKCU "Software\2md"
  ${EndIf}
SectionEnd
