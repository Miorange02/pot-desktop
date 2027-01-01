Target amd64-unicode
Unicode true
RequestExecutionLevel user
!include "MUI2.nsh"
!include "x64.nsh"
SetCompressor /SOLID lzma
!define MUI_ICON "../src-tauri/icons/icon.ico"
!define ARP "Software\Microsoft\Windows\CurrentVersion\Uninstall\pico"
Name "pico"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\pico"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "pico"
VIAddVersionKey "FileDescription" "pico 安装程序"
VIAddVersionKey "LegalCopyright" "pico contributors"
VIAddVersionKey "FileVersion" "${VERSION}"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\pico.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_LANGUAGE "SimpChinese"

Function .onInit
    ${IfNot} ${RunningX64}
        MessageBox MB_OK|MB_ICONSTOP "请使用 64 位 Windows。" /SD IDOK
        Abort
    ${EndIf}
    SetRegView 64
    IfFileExists "$INSTDIR\pico.portable" conflict
    IfFileExists "$INSTDIR\pico.installed" ready
    IfFileExists "$INSTDIR\pico.exe" conflict ready
conflict:
    MessageBox MB_OK|MB_ICONSTOP "请先移走现有文件夹 $INSTDIR，再重新安装。" /SD IDOK
    Abort
ready:
FunctionEnd

Section
    SetShellVarContext current
    SetRegView 64
    SetOutPath "$INSTDIR"
    File "${SOURCE}/pico.exe"
    File /r /x pico.exe "${SOURCE}/*"
    CreateShortCut "$SMPROGRAMS\pico.lnk" "$INSTDIR\pico.exe"
    WriteRegStr HKCU "${ARP}" "DisplayName" "pico"
    WriteRegStr HKCU "${ARP}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${ARP}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${ARP}" "DisplayIcon" "$INSTDIR\pico.exe"
    WriteRegStr HKCU "${ARP}" "UninstallString" '"$INSTDIR\uninstall.exe"'
    WriteRegDWORD HKCU "${ARP}" "NoModify" 1
    WriteRegDWORD HKCU "${ARP}" "NoRepair" 1
SectionEnd
