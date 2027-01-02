; Build with NSIS 3.11 after cargo build --release --locked.
Unicode true
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor /SOLID zlib
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"
!ifdef FRAMEGUIDE_X86
  !define APP "..\target\i686-pc-windows-msvc\release\frameguide.exe"
  !define ARCH "x86"
!else
  !define APP "..\target\release\frameguide.exe"
  !define ARCH "x64"
!endif
!getdllversion "${APP}" FG_
!define VERSION "${FG_1}.${FG_2}.${FG_3}"
!define ENTRY "Software\Microsoft\Windows\CurrentVersion\Uninstall\FrameGuide"
Name "FrameGuide ${VERSION}"
Caption "FrameGuide Setup (${ARCH})"
BrandingText "FrameGuide ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "FrameGuide"
VIAddVersionKey "FileDescription" "FrameGuide Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Copyright 2027 Y0SK4R"
!ifdef ISOLATED_BUILD
  OutFile "..\target\dist\Setup-Test.exe"
  !define BASE "$EXEDIR\Isolated"
  !define LINK "$INSTDIR\FrameGuide.lnk"
!else
  !ifdef FRAMEGUIDE_X86
    OutFile "..\target\dist\FrameGuide-Setup-x86.exe"
  !else
    OutFile "..\target\dist\FrameGuide-Setup.exe"
  !endif
  !define BASE "$LOCALAPPDATA\Programs\FrameGuide"
  !define LINK "$SMPROGRAMS\FrameGuide.lnk"
!endif
!define MUI_ICON "FrameGuide.ico"
!define MUI_UNICON "FrameGuide.ico"
!define MUI_WELCOMEPAGE_TITLE "Install FrameGuide"
!define MUI_WELCOMEPAGE_TEXT "Setup will install FrameGuide ${VERSION} for your Windows account and add a Start menu shortcut.$\r$\n$\r$\nYou can remove it later from Settings > Apps > Installed apps. Your saved guides and shortcuts will be kept."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\FrameGuide.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open FrameGuide"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!macro RequireClosed
  FindWindow $0 "FrameGuide.Overlay.v1"
  ${If} $0 != 0
    MessageBox MB_OK|MB_ICONEXCLAMATION "Close FrameGuide, then try again." /SD IDOK
    SetErrorLevel 2
    Abort
  ${EndIf}
!macroend

Function .onInit
  !ifndef FRAMEGUIDE_X86
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "Use the FrameGuide x86 installer on 32-bit Windows." /SD IDOK
    SetErrorLevel 3
    Abort
  ${EndIf}
  !endif
  !insertmacro RequireClosed
  SetShellVarContext current
  StrCpy $INSTDIR "${BASE}"
FunctionEnd

Section "FrameGuide"
  SetOutPath "$INSTDIR"
  SetOverwrite on
  File /oname=FrameGuide.exe "${APP}"
  File "..\LICENSE"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  IfErrors failed
  CreateShortcut "${LINK}" "$INSTDIR\FrameGuide.exe" "" "$INSTDIR\FrameGuide.exe" 0
  IfErrors failed
  !ifndef ISOLATED_BUILD
    WriteRegStr HKCU "${ENTRY}" "DisplayName" "FrameGuide"
    WriteRegStr HKCU "${ENTRY}" "Publisher" "Y0SK4R"
    WriteRegStr HKCU "${ENTRY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${ENTRY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${ENTRY}" "DisplayIcon" "$INSTDIR\FrameGuide.exe"
    WriteRegStr HKCU "${ENTRY}" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\"'
    WriteRegDWORD HKCU "${ENTRY}" "NoModify" 1
    WriteRegDWORD HKCU "${ENTRY}" "NoRepair" 1
    IfErrors failed
  !endif
  Goto done
  failed:
    MessageBox MB_OK|MB_ICONSTOP "Windows could not finish the installation. Check access to your user folders or ask your device administrator." /SD IDOK
    SetErrorLevel 4
    Abort
  done:
SectionEnd

Function un.onInit
  SetShellVarContext current
  !insertmacro RequireClosed
  !ifndef ISOLATED_BUILD
    StrCpy $INSTDIR "${BASE}"
  !endif
FunctionEnd
Section "Uninstall"
  Delete "$INSTDIR\FrameGuide.exe"
  IfErrors failed
  Delete "$INSTDIR\LICENSE"
  Delete "${LINK}"
  !ifndef ISOLATED_BUILD
    DeleteRegKey HKCU "${ENTRY}"
  !endif
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Goto done
  failed:
    MessageBox MB_OK|MB_ICONSTOP "Close FrameGuide and try again." /SD IDOK
    SetErrorLevel 5
    Abort
  done:
SectionEnd
