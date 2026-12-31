Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Diskglint"
!define FOLDER "$LOCALAPPDATA\Programs\Diskglint"
!define REPO "https://github.com/AustinGarrod/diskglint"

Name "Diskglint"
OutFile "${OUTPUT}"
InstallDir "${FOLDER}"
RequestExecutionLevel user
SetCompressor /SOLID zlib
ManifestDPIAware true
ShowInstDetails nevershow
BrandingText "Diskglint  ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "CompanyName" "Austin Garrod"
VIAddVersionKey "ProductName" "Diskglint"
VIAddVersionKey "FileDescription" "Diskglint Setup"
VIAddVersionKey "LegalCopyright" "© 2026 Austin Garrod"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

!define MUI_ICON "..\..\assets\diskglint.ico"
!define MUI_UNICON "..\..\assets\diskglint.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEFINISHPAGE_BITMAP "sidebar.bmp"
!define MUI_WELCOMEFINISHPAGE_BITMAP_STRETCH FitControl
!define MUI_WELCOMEPAGE_TITLE "Install Diskglint"
!define MUI_WELCOMEPAGE_TEXT "This will install Diskglint ${VERSION} for your Windows account and add a Start menu shortcut.$\r$\n$\r$\nClose any running copies of Diskglint before continuing.$\r$\n$\r$\nDestination$\r$\n$INSTDIR"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Diskglint.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open Diskglint"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "This version requires 64-bit Windows." /SD IDOK
    Abort
  ${EndIf}
  SetShellVarContext current
  SetRegView 64
  ; Keep installation and removal confined to the same per-user location.
  StrCpy $INSTDIR "${FOLDER}"
  ReadRegStr $0 HKCU "${KEY}" "InstallLocation"
  ${If} $0 != "$INSTDIR"
    ${If} ${FileExists} "$INSTDIR\*.*"
    ${OrIf} ${FileExists} "$SMPROGRAMS\Diskglint.lnk"
      MessageBox MB_OK|MB_ICONSTOP "This folder or Start menu shortcut is already in use. Check $INSTDIR before trying again." /SD IDOK
      Abort
    ${EndIf}
  ${EndIf}
FunctionEnd

Section "Diskglint"
  SetOutPath "$INSTDIR"
  SetOverwrite on
  ClearErrors
  File "${STAGE}\Diskglint.exe"
  File "${STAGE}\README.txt"
  File "${STAGE}\LICENSE.txt"
  File "${STAGE}\THIRD-PARTY.txt"
  File "${STAGE}\Rust-Notices.html"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Diskglint.lnk" "$INSTDIR\Diskglint.exe" "" "$INSTDIR\Diskglint.exe" 0
  IfErrors failed
  WriteRegStr HKCU "${KEY}" "DisplayName" "Diskglint"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "Publisher" "Austin Garrod"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\Diskglint.exe,0"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "URLInfoAbout" "${REPO}"
  WriteRegStr HKCU "${KEY}" "HelpLink" "${REPO}/issues"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${KEY}" "EstimatedSize" ${SIZE_KB}
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
  IfErrors failed done
  failed:
    MessageBox MB_OK|MB_ICONSTOP "Diskglint could not be installed. Close Diskglint and try again." /SD IDOK
    Abort
  done:
SectionEnd

Function un.onInit
  SetShellVarContext current
  SetRegView 64
  ReadRegStr $0 HKCU "${KEY}" "InstallLocation"
  ${If} $INSTDIR != "${FOLDER}"
  ${OrIf} $0 != "$INSTDIR"
    MessageBox MB_OK|MB_ICONSTOP "The registered location does not match this uninstaller." /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

Section "Uninstall"
  Delete "$INSTDIR\Diskglint.exe"
  ${If} ${FileExists} "$INSTDIR\Diskglint.exe"
    MessageBox MB_OK|MB_ICONSTOP "Close Diskglint before uninstalling." /SD IDOK
    Abort
  ${EndIf}
  Delete "$SMPROGRAMS\Diskglint.lnk"
  Delete "$INSTDIR\README.txt"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\THIRD-PARTY.txt"
  Delete "$INSTDIR\Rust-Notices.html"
  Delete "$INSTDIR\Uninstall.exe"
  DeleteRegKey HKCU "${KEY}"
  ; Leave preferences and any extra user files alone.
  RMDir "$INSTDIR"
SectionEnd
