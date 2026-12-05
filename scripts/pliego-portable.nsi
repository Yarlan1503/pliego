; Single-file portable launcher: no installation, updates, or registry entries.
Unicode true
!include "LogicLib.nsh"
!include "FileFunc.nsh"
!include "x64.nsh"

Name "Pliego"
OutFile "${OUTPUT}"
Icon "${APP_ICON}"
SilentInstall silent
RequestExecutionLevel user
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1033 "FileDescription" "Pliego — herramientas para PDF"
VIAddVersionKey /LANG=1033 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "ProductName" "Pliego"
VIAddVersionKey /LANG=1033 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "LegalCopyright" "Pliego y sus colaboradores"

Section
  ${GetParameters} $0
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "Esta versión de Pliego requiere Windows de 64 bits."
    SetErrorLevel 1
    Quit
  ${EndIf}

  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File /r "${PAYLOAD}\*"

  StrCpy $1 ""
  ${If} $0 == "--verificar-motores"
    StrCpy $1 "--verificar-motores"
  ${EndIf}
  ClearErrors
  ExecWait '"$PLUGINSDIR\PliegoApp.exe" $1' $2
  ${If} ${Errors}
    StrCpy $2 1
  ${EndIf}
  SetOutPath "$TEMP"
  ${If} $2 != 0
  ${AndIf} $1 == ""
    MessageBox MB_OK|MB_ICONSTOP "Pliego no pudo abrirse. Comprueba que usas Windows de 64 bits y que sus controladores de video están al día."
  ${EndIf}
  SetErrorLevel $2
SectionEnd
