; RGmusic Windows 安装包脚本（Inno Setup 6）
; 一键打包: powershell -ExecutionPolicy Bypass -File installer\build.ps1
;          （等价于: cargo build -p rgmusic-app --release --locked → 本脚本编译）
; 输出: installer\output\RGmusic_<版本>_x64-setup.exe

#define MyAppName "RGmusic"
#define MyAppExeName "rgmusic.exe"
; 版本号由 build.ps1 从 workspace Cargo.toml 显式传入；
; 直接调用 ISCC 时回退读取 PE 版本资源（四段 X.Y.Z.0 去掉末尾 ".0"）
#ifndef MyAppVersion
  #define RawVersion GetFileVersion("..\target\release\rgmusic.exe")
  #define MyAppVersion Copy(RawVersion, 1, Len(RawVersion) - 2)
#endif

[Setup]
AppId={{B7DA4657-0D10-4718-A6D5-A02863D39352}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppName}
DefaultDirName={autopf}\{#MyAppName}
DisableProgramGroupPage=yes
OutputDir=output
OutputBaseFilename=RGmusic_{#MyAppVersion}_x64-setup
SetupIconFile=..\crates\rgmusic-app\assets\icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; 优先按当前用户安装（{autopf} 解析为 %LOCALAPPDATA%\Programs），
; 用户可在向导中改为为所有用户安装
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ShowLanguageDialog=no

[Languages]
; 语言文件随仓库分发（installer\ChineseSimplified.isl，取自 issrc is-6_7_1），
; 不依赖 Inno Setup 安装目录自带的 Languages 翻译文件（GitHub runner 上并未安装中文语言包）
Name: "chinesesimplified"; MessagesFile: "ChineseSimplified.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
; 覆盖前先结束正在运行的实例
Source: "..\target\release\rgmusic.exe"; DestDir: "{app}"; Flags: ignoreversion; BeforeInstall: KillRunningApp

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#MyAppName}}"; Flags: nowait postinstall skipifsilent

[Code]
procedure KillRunningApp;
var
  R: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/f /im {#MyAppExeName}', '', SW_HIDE, ewWaitUntilTerminated, R);
end;
