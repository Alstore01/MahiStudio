Unicode True
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"
!ifndef VER
  !error "Set VER"
!endif
!ifndef CPU
  !error "Set CPU to x86_64 or arm64"
!endif
!define NAME "MahiStudio"
!define SOURCE "..\dist\MahiStudio-${VER}-windows-${CPU}"
!define REMOVE "Software\Microsoft\Windows\CurrentVersion\Uninstall\MahiStudio"
Name "MahiStudio ${VER} (${CPU})"
OutFile "..\dist\MahiStudio-${VER}-windows-${CPU}-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\MahiStudio"
RequestExecutionLevel user
SetCompressor /SOLID zlib
CRCCheck force
ShowInstDetails show
ShowUninstDetails show
BrandingText "MahiStudio"
VIProductVersion "${VER}.0"
VIAddVersionKey "ProductName" "MahiStudio"
VIAddVersionKey "FileDescription" "MahiStudio Setup (${CPU})"
VIAddVersionKey "FileVersion" "${VER}"
VIAddVersionKey "ProductVersion" "${VER}"
VIAddVersionKey "LegalCopyright" "MahiStudio"
!define MUI_ICON "..\assets\icons\mahistudio.ico"
!define MUI_UNICON "..\assets\icons\mahistudio.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\MahiStudio.exe"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_UNPAGE_FINISH
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Indonesian"
!insertmacro MUI_LANGUAGE "Malay"
!insertmacro MUI_LANGUAGE "Spanish"
!insertmacro MUI_LANGUAGE "PortugueseBR"
!insertmacro MUI_LANGUAGE "French"
!insertmacro MUI_LANGUAGE "German"
!insertmacro MUI_LANGUAGE "Russian"
!insertmacro MUI_LANGUAGE "Turkish"
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "Japanese"
!insertmacro MUI_LANGUAGE "Korean"

Function .onInit
  SetShellVarContext current
  !if "${CPU}" == "arm64"
    ${IfNot} ${IsNativeARM64}
      MessageBox MB_OK|MB_ICONSTOP "MahiStudio ARM64 requires Windows on ARM64. Choose the x86_64 installer for an Intel or AMD PC." /SD IDOK
      Abort
    ${EndIf}
  !else if "${CPU}" == "x86_64"
    ${IfNot} ${IsNativeAMD64}
      MessageBox MB_OK|MB_ICONSTOP "MahiStudio x86_64 requires 64-bit Windows on Intel or AMD. Choose the ARM64 installer for Windows on ARM." /SD IDOK
      Abort
    ${EndIf}
  !else
    !error "Unsupported CPU"
  !endif
  !insertmacro MUI_LANGDLL_DISPLAY
FunctionEnd

Section "MahiStudio"
  SetOutPath "$INSTDIR"
  File "${SOURCE}\MahiStudio.exe"
  File "${SOURCE}\mstudio.exe"
  File "${SOURCE}\mahistudiod.exe"
  File "${SOURCE}\LICENSE-OpenSSL.txt"
  File "${SOURCE}\LICENSE-LobeHub"
  File "${SOURCE}\LICENSE-models.dev"
  File "${SOURCE}\providers.md"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\MahiStudio.lnk" "$INSTDIR\MahiStudio.exe"
  WriteRegStr HKCU "${REMOVE}" "DisplayName" "MahiStudio (${CPU})"
  WriteRegStr HKCU "${REMOVE}" "DisplayVersion" "${VER}"
  WriteRegStr HKCU "${REMOVE}" "DisplayIcon" "$INSTDIR\MahiStudio.exe"
  WriteRegStr HKCU "${REMOVE}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${REMOVE}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${REMOVE}" "NoModify" 1
  WriteRegDWORD HKCU "${REMOVE}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$INSTDIR\MahiStudio.exe"
  Delete "$INSTDIR\.mahistudio-previous\MahiStudio.exe"
  Delete "$INSTDIR\.mahistudio-previous\mstudio.exe"
  Delete "$INSTDIR\.mahistudio-previous\mahistudiod.exe"
  RMDir "$INSTDIR\.mahistudio-previous"
  Delete "$INSTDIR\.update.lock"
  Delete "$INSTDIR\mahistudiod.exe"
  Delete "$INSTDIR\mstudio.exe"
  Delete "$INSTDIR\LICENSE-OpenSSL.txt"
  Delete "$INSTDIR\LICENSE-LobeHub"
  Delete "$INSTDIR\LICENSE-models.dev"
  Delete "$INSTDIR\providers.md"
  Delete "$SMPROGRAMS\MahiStudio.lnk"
  DeleteRegKey HKCU "${REMOVE}"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
