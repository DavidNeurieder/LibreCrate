; LibreCrate Windows installer (NSIS 3.x, per-user install, no admin required).
;
; Build via packaging/windows/package-windows.ps1, or directly:
;   makensis /DVERSION=0.7.0 /DGUI_EXE=... /DHAS_CLI=0 /DCLI_EXE="" \
;            /DOUTFILE=librecrate-0.7.0-setup.exe packaging\windows\librecrate.nsi

Unicode true

!include "MUI2.nsh"

!define APPNAME "LibreCrate"
!ifndef VERSION
  !define VERSION "0.7.0"
!endif
!ifndef GUI_EXE
  !define GUI_EXE "..\..\vault-native\target\release\librecrate-gui.exe"
!endif
!ifndef HAS_CLI
  !define HAS_CLI 0
!endif
!ifndef CLI_EXE
  !define CLI_EXE ""
!endif
!ifndef OUTFILE
  !define OUTFILE "librecrate-${VERSION}-setup.exe"
!endif

Name "${APPNAME} ${VERSION}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\${APPNAME}"
InstallDirRegKey HKCU "Software\${APPNAME}" "InstallDir"
RequestExecutionLevel user

!define MUI_ICON "librecrate-gui.ico"
!define MUI_UNICON "librecrate-gui.ico"
!define MUI_ABORTWARNING

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\..\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

!macro RegisterExtension ext
  WriteRegStr HKCU "Software\Classes\.${ext}\OpenWithProgids" "LibreCrate.Document" ""
!macroend

!macro UnregisterExtension ext
  DeleteRegValue HKCU "Software\Classes\.${ext}\OpenWithProgids" "LibreCrate.Document"
  DeleteRegKey /ifempty HKCU "Software\Classes\.${ext}\OpenWithProgids"
!macroend

Section "Install" SecMain
  SetOutPath "$INSTDIR"

  File "/oname=librecrate-gui.exe" "${GUI_EXE}"
  !if ${HAS_CLI}
    File "/oname=librecrate.exe" "${CLI_EXE}"
  !endif
  File "..\..\LICENSE"
  File "..\..\README.md"

  CreateDirectory "$SMPROGRAMS\${APPNAME}"
  CreateShortcut "$SMPROGRAMS\${APPNAME}\${APPNAME}.lnk" \
    "$INSTDIR\librecrate-gui.exe" "" "$INSTDIR\librecrate-gui.exe" 0
  CreateShortcut "$DESKTOP\${APPNAME}.lnk" \
    "$INSTDIR\librecrate-gui.exe" "" "$INSTDIR\librecrate-gui.exe" 0

  WriteRegStr HKCU "Software\${APPNAME}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}" \
    "DisplayName" "${APPNAME} ${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}" \
    "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}" \
    "DisplayIcon" '"$INSTDIR\librecrate-gui.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}" \
    "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}" \
    "Publisher" "${APPNAME}"
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}" \
    "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}" \
    "NoRepair" 1

  WriteUninstaller "$INSTDIR\Uninstall.exe"
SectionEnd

; Adds LibreCrate to the "Open with" menu without taking over the user's
; default application for any file type.
Section "Add to Open with menu (optional)" SecAssoc
  WriteRegStr HKCU "Software\Classes\LibreCrate.Document" "" "${APPNAME} Document"
  WriteRegStr HKCU "Software\Classes\LibreCrate.Document\DefaultIcon" \
    "" '"$INSTDIR\librecrate-gui.exe",0'
  WriteRegStr HKCU "Software\Classes\LibreCrate.Document\shell\open\command" \
    "" '"$INSTDIR\librecrate-gui.exe" "%1"'

  !insertmacro RegisterExtension pdf
  !insertmacro RegisterExtension epub
  !insertmacro RegisterExtension cbz
  !insertmacro RegisterExtension fb2
  !insertmacro RegisterExtension jpg
  !insertmacro RegisterExtension jpeg
  !insertmacro RegisterExtension png
  !insertmacro RegisterExtension md
  !insertmacro RegisterExtension librecrate-backup
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\librecrate-gui.exe"
  Delete "$INSTDIR\librecrate.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\${APPNAME}\${APPNAME}.lnk"
  RMDir "$SMPROGRAMS\${APPNAME}"
  Delete "$DESKTOP\${APPNAME}.lnk"

  DeleteRegKey HKCU "Software\${APPNAME}"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}"
  DeleteRegKey HKCU "Software\Classes\LibreCrate.Document"

  !insertmacro UnregisterExtension pdf
  !insertmacro UnregisterExtension epub
  !insertmacro UnregisterExtension cbz
  !insertmacro UnregisterExtension fb2
  !insertmacro UnregisterExtension jpg
  !insertmacro UnregisterExtension jpeg
  !insertmacro UnregisterExtension png
  !insertmacro UnregisterExtension md
  !insertmacro UnregisterExtension librecrate-backup
SectionEnd
