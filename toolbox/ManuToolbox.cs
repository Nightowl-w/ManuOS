// Manu Toolbox - apps installer + Windows tweaks (C# 5 compatible, builds with the csc.exe that ships with Windows)
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Text;
using System.Threading;
using System.Windows.Forms;

namespace ManuToolbox
{
    class App
    {
        public string Group, Name, Id;
        public bool Default;
        public App(string g, string n, string id) { Group = g; Name = n; Id = id; }
        public App(string g, string n, string id, bool def) { Group = g; Name = n; Id = id; Default = def; }
    }

    class Tweak
    {
        public string Group, Name, Apply, Undo;
        public Tweak(string g, string n, string a, string u) { Group = g; Name = n; Apply = a; Undo = u; }
    }

    static class Data
    {
        public static readonly Color Bg = Color.FromArgb(24, 24, 28);
        public static readonly Color Panel = Color.FromArgb(32, 32, 38);
        public static readonly Color Accent = Color.FromArgb(236, 44, 56);
        public static readonly Color Fg = Color.FromArgb(235, 235, 240);
        public static readonly Color Dim = Color.FromArgb(150, 150, 160);

        const string ADV = @"HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
        const string PERS = @"HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
        const string DATA = @"HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection";
        const string MM = @"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile";
        const string LCM = @"HKCU:\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}";

        public const string Prelude =
            @"$ErrorActionPreference='Continue';
function SetReg($p,$n,$v,$t='DWord'){ if(!(Test-Path $p)){New-Item $p -Force|Out-Null}; New-ItemProperty -Path $p -Name $n -Value $v -PropertyType $t -Force|Out-Null }
function DelReg($p,$n){ Remove-ItemProperty -Path $p -Name $n -ErrorAction SilentlyContinue }
";

        static string D(string p, string n, long v) { return "SetReg '" + p + "' '" + n + "' " + v + "; "; }
        static string S(string p, string n, string v) { return "SetReg '" + p + "' '" + n + "' '" + v + "' 'String'; "; }
        static string X(string p, string n) { return "DelReg '" + p + "' '" + n + "'; "; }
        // DWORD given as a hex literal (PowerShell reads 0xFFxxxxxx as a signed int, which is what the registry wants)
        static string H(string p, string n, string hex) { return "SetReg '" + p + "' '" + n + "' " + hex + "; "; }

        // ---- Windows Defender: persistent OFF / ON ----
        // Off: policy keys + Set-MpPreference + disabled Defender tasks + a startup task that re-applies it on every boot.
        // Tamper Protection must be switched off by the user first (Windows blocks scripts from doing it).
        public const string DefenderOff =
            Prelude + @"$ErrorActionPreference='SilentlyContinue';
$st = Get-MpComputerStatus; if($st -and $st.IsTamperProtected){ Write-Output 'TAMPER_ON'; exit 2 }
$p='HKLM:\SOFTWARE\Policies\Microsoft\Windows Defender'; $r=$p+'\Real-Time Protection';
SetReg $p 'DisableAntiSpyware' 1; SetReg $p 'DisableAntiVirus' 1;
foreach($n in 'DisableRealtimeMonitoring','DisableBehaviorMonitoring','DisableOnAccessProtection','DisableIOAVProtection','DisableScriptScanning'){ SetReg $r $n 1 };
SetReg ($p+'\Spynet') 'SpynetReporting' 0; SetReg ($p+'\Spynet') 'SubmitSamplesConsent' 2;
SetReg 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\System' 'EnableSmartScreen' 0;
Set-MpPreference -DisableRealtimeMonitoring $true -DisableBehaviorMonitoring $true -DisableIOAVProtection $true -DisableScriptScanning $true -DisableBlockAtFirstSeen $true -MAPSReporting 0 -SubmitSamplesConsent 2 -PUAProtection 0;
Get-ScheduledTask -TaskPath '\Microsoft\Windows\Windows Defender\*' | Disable-ScheduledTask | Out-Null;
$d = Join-Path $env:ProgramData 'ManuOS'; New-Item $d -ItemType Directory -Force | Out-Null;
$f = Join-Path $d 'defender-off.ps1';
$line = 'Set-MpPreference -DisableRealtimeMonitoring $true -DisableBehaviorMonitoring $true -DisableIOAVProtection $true -DisableScriptScanning $true -MAPSReporting 0 -SubmitSamplesConsent 2';
Set-Content -Path $f -Value $line -Encoding ASCII;
$a = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument ('-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File ' + $f);
$t = New-ScheduledTaskTrigger -AtStartup;
$pr = New-ScheduledTaskPrincipal -UserId 'SYSTEM' -RunLevel Highest;
Register-ScheduledTask -TaskName 'ManuDefenderOff' -Action $a -Trigger $t -Principal $pr -Force | Out-Null;
Write-Output 'DEFENDER_OFF';";

        public const string DefenderOn =
            Prelude + @"$ErrorActionPreference='SilentlyContinue';
Unregister-ScheduledTask -TaskName 'ManuDefenderOff' -Confirm:$false;
Remove-Item (Join-Path $env:ProgramData 'ManuOS\defender-off.ps1') -Force;
Remove-Item 'HKLM:\SOFTWARE\Policies\Microsoft\Windows Defender' -Recurse -Force;
DelReg 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\System' 'EnableSmartScreen';
Set-Service WinDefend -StartupType Automatic; Start-Service WinDefend;
Set-MpPreference -DisableRealtimeMonitoring $false -DisableBehaviorMonitoring $false -DisableIOAVProtection $false -DisableScriptScanning $false -DisableBlockAtFirstSeen $false -MAPSReporting 2 -SubmitSamplesConsent 1 -PUAProtection 1;
Get-ScheduledTask -TaskPath '\Microsoft\Windows\Windows Defender\*' | Enable-ScheduledTask | Out-Null;
Write-Output 'DEFENDER_ON';";

        public const string DefenderStatus =
            @"$s = Get-MpComputerStatus -ErrorAction SilentlyContinue;
if(-not $s){ Write-Output 'RT=?;TAMPER=?;TASK=?'; exit 0 }
$t = [bool](Get-ScheduledTask -TaskName 'ManuDefenderOff' -ErrorAction SilentlyContinue);
Write-Output ('RT=' + $s.RealTimeProtectionEnabled + ';TAMPER=' + $s.IsTamperProtected + ';TASK=' + $t)";

        // ---- WSL / Kali ----
        // wsl.exe writes UTF-16, so decode it properly before PowerShell re-emits it.
        public const string WslPrelude =
            @"function W { $old=[Console]::OutputEncoding; [Console]::OutputEncoding=[Text.Encoding]::Unicode; $r = & wsl.exe @args 2>&1; [Console]::OutputEncoding=$old; $r | ForEach-Object { ($_ -replace [char]0,'').ToString() } }
";
        public const string WslInstallKali =
            WslPrelude + @"W --install --no-distribution; W --set-default-version 2; W --install -d kali-linux --no-launch; W -l -v;
Write-Output 'If WSL was just enabled for the first time, restart Windows and press this button once more. Then use Open Kali to create your user.'";
        public const string WslKex =
            WslPrelude + @"W -d kali-linux -u root -- apt-get update; W -d kali-linux -u root -- apt-get install -y kali-win-kex;
Write-Output 'Done. In Kali run: kex --win -s   (Win-KeX desktop).'";
        public const string WslKaliTools =
            WslPrelude + @"W -d kali-linux -u root -- apt-get update; W -d kali-linux -u root -- env DEBIAN_FRONTEND=noninteractive apt-get install -y kali-linux-default;
Write-Output 'Kali default tools installed.'";

        public static List<App> Apps()
        {
            List<App> l = new List<App>();
            l.Add(new App("Browsers", "Brave", "Brave.Brave"));
            l.Add(new App("Browsers", "Firefox", "Mozilla.Firefox"));
            l.Add(new App("Browsers", "Google Chrome", "Google.Chrome"));

            l.Add(new App("Media", "VLC media player", "VideoLAN.VLC"));
            l.Add(new App("Media", "MPC-HC (light video player)", "clsid2.mpc-hc"));
            l.Add(new App("Media", "PotPlayer", "Daum.PotPlayer"));
            l.Add(new App("Media", "foobar2000 (music)", "PeterPawlowski.foobar2000"));
            l.Add(new App("Media", "Spotify", "Spotify.Spotify"));
            l.Add(new App("Media", "HandBrake (video converter)", "HandBrake.HandBrake"));
            l.Add(new App("Media", "OBS Studio", "OBSProject.OBSStudio"));

            l.Add(new App("Utilities", "7-Zip", "7zip.7zip"));
            l.Add(new App("Utilities", "PowerToys", "Microsoft.PowerToys"));
            l.Add(new App("Utilities", "Everything (instant file search)", "voidtools.Everything"));
            l.Add(new App("Utilities", "ShareX (screenshots/recording)", "ShareX.ShareX"));
            l.Add(new App("Utilities", "Notepad++", "Notepad++.Notepad++"));
            l.Add(new App("Utilities", "SumatraPDF", "SumatraPDF.SumatraPDF"));
            l.Add(new App("Utilities", "Flow Launcher", "Flow-Launcher.Flow-Launcher"));
            l.Add(new App("Utilities", "qBittorrent", "qBittorrent.qBittorrent"));
            l.Add(new App("Utilities", "Bitwarden", "Bitwarden.Bitwarden"));
            l.Add(new App("Utilities", "WinDirStat (disk usage)", "WinDirStat.WinDirStat"));
            l.Add(new App("Utilities", "HWiNFO (hardware monitor)", "REALiX.HWiNFO"));
            l.Add(new App("Utilities", "Rufus (USB creator)", "Rufus.Rufus"));

            l.Add(new App("Developer", "Visual Studio Code", "Microsoft.VisualStudioCode"));
            l.Add(new App("Developer", "Git", "Git.Git"));
            l.Add(new App("Developer", "Python 3.13 (system-wide, added to PATH)", "Python.Python.3.13", true));
            l.Add(new App("Developer", "Node.js LTS (system-wide, with npm)", "OpenJS.NodeJS.LTS", true));
            l.Add(new App("Developer", "Windows Terminal", "Microsoft.WindowsTerminal"));

            l.Add(new App("Gaming & Chat", "Steam", "Valve.Steam"));
            l.Add(new App("Gaming & Chat", "Epic Games Launcher", "EpicGames.EpicGamesLauncher"));
            l.Add(new App("Gaming & Chat", "Discord", "Discord.Discord"));

            l.Add(new App("Runtimes (recommended)", "Visual C++ Redistributable 2015-2022 x64", "Microsoft.VCRedist.2015+.x64"));
            l.Add(new App("Runtimes (recommended)", "Visual C++ Redistributable 2015-2022 x86", "Microsoft.VCRedist.2015+.x86"));
            l.Add(new App("Runtimes (recommended)", "DirectX End-User Runtime", "Microsoft.DirectX"));
            l.Add(new App("Runtimes (recommended)", ".NET Desktop Runtime 8", "Microsoft.DotNet.DesktopRuntime.8"));

            l.Add(new App("Minimal theme tools", "TranslucentTB (transparent taskbar)", "CharlesMilette.TranslucentTB"));
            l.Add(new App("Minimal theme tools", "Windhawk (Windows mods)", "RamenSoftware.Windhawk"));
            l.Add(new App("Minimal theme tools", "Rainmeter (minimal widgets)", "Rainmeter.Rainmeter"));
            return l;
        }

        public static List<Tweak> Tweaks()
        {
            List<Tweak> l = new List<Tweak>();
            string P = "Performance";

            l.Add(new Tweak(P, "Create a restore point first",
                "Enable-ComputerRestore -Drive ($env:SystemDrive + '\\'); Checkpoint-Computer -Description 'Manu Toolbox' -RestorePointType MODIFY_SETTINGS", ""));
            l.Add(new Tweak(P, "Ultimate Performance power plan",
                "$o = powercfg -duplicatescheme e9a42b02-d5df-448d-aa00-03f14749eb61; $g = [regex]::Match(($o -join ' '),'[0-9a-fA-F-]{36}').Value; if($g){ powercfg -setactive $g }",
                "powercfg -setactive 381b4222-f694-41f0-9685-ff5bb260df2e"));
            l.Add(new Tweak(P, "Disable hibernate and Fast Startup",
                "powercfg /hibernate off", "powercfg /hibernate on"));
            l.Add(new Tweak(P, "Turn off Game DVR background recording",
                D(@"HKCU:\System\GameConfigStore", "GameDVR_Enabled", 0) + D(@"HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled", 0),
                D(@"HKCU:\System\GameConfigStore", "GameDVR_Enabled", 1) + D(@"HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled", 1)));
            l.Add(new Tweak(P, "Game Mode on",
                D(@"HKCU:\Software\Microsoft\GameBar", "AutoGameModeEnabled", 1), D(@"HKCU:\Software\Microsoft\GameBar", "AutoGameModeEnabled", 0)));
            l.Add(new Tweak(P, "Hardware-accelerated GPU scheduling (restart needed)",
                D(@"HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode", 2), D(@"HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode", 1)));
            l.Add(new Tweak(P, "Better responsiveness (no network throttling)",
                H(MM, "NetworkThrottlingIndex", "0xFFFFFFFF") + D(MM, "SystemResponsiveness", 0),
                D(MM, "NetworkThrottlingIndex", 10) + D(MM, "SystemResponsiveness", 20)));
            l.Add(new Tweak(P, "Faster menus (no menu delay)",
                S(@"HKCU:\Control Panel\Desktop", "MenuShowDelay", "0"), S(@"HKCU:\Control Panel\Desktop", "MenuShowDelay", "400")));
            l.Add(new Tweak(P, "Disable mouse acceleration",
                S(@"HKCU:\Control Panel\Mouse", "MouseSpeed", "0") + S(@"HKCU:\Control Panel\Mouse", "MouseThreshold1", "0") + S(@"HKCU:\Control Panel\Mouse", "MouseThreshold2", "0"),
                S(@"HKCU:\Control Panel\Mouse", "MouseSpeed", "1") + S(@"HKCU:\Control Panel\Mouse", "MouseThreshold1", "6") + S(@"HKCU:\Control Panel\Mouse", "MouseThreshold2", "10")));
            l.Add(new Tweak(P, "Stop apps running in the background",
                D(@"HKLM:\SOFTWARE\Policies\Microsoft\Windows\AppPrivacy", "LetAppsRunInBackground", 2), X(@"HKLM:\SOFTWARE\Policies\Microsoft\Windows\AppPrivacy", "LetAppsRunInBackground")));
            l.Add(new Tweak(P, "Disable Delivery Optimization (no P2P updates)",
                D(@"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Config", "DODownloadMode", 0), D(@"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Config", "DODownloadMode", 1)));
            l.Add(new Tweak(P, "Cloudflare DNS (1.1.1.1) on active adapters",
                "Get-NetAdapter | Where-Object Status -eq 'Up' | Set-DnsClientServerAddress -ServerAddresses ('1.1.1.1','1.0.0.1')",
                "Get-NetAdapter | Where-Object Status -eq 'Up' | Set-DnsClientServerAddress -ResetServerAddresses"));

            string V = "Privacy";
            l.Add(new Tweak(V, "Disable telemetry and diagnostics services",
                D(DATA, "AllowTelemetry", 0) + "foreach($s in 'DiagTrack','dmwappushservice'){ Stop-Service $s -Force -ErrorAction SilentlyContinue; Set-Service $s -StartupType Disabled -ErrorAction SilentlyContinue }",
                X(DATA, "AllowTelemetry") + "foreach($s in 'DiagTrack','dmwappushservice'){ Set-Service $s -StartupType Automatic -ErrorAction SilentlyContinue; Start-Service $s -ErrorAction SilentlyContinue }"));
            l.Add(new Tweak(V, "Disable advertising ID and tailored ads",
                D(@"HKCU:\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", 0), D(@"HKCU:\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", 1)));
            l.Add(new Tweak(V, "Remove Bing web results from Start search",
                D(@"HKCU:\Software\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions", 1), X(@"HKCU:\Software\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions")));
            l.Add(new Tweak(V, "Disable Recall and Copilot",
                D(@"HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsAI", "DisableAIDataAnalysis", 1) + D(@"HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot", 1),
                X(@"HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsAI", "DisableAIDataAnalysis") + X(@"HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot")));
            l.Add(new Tweak(V, "Hide Start menu recommendations",
                D(ADV, "Start_IrisRecommendations", 0) + D(ADV, "Start_TrackDocs", 0), D(ADV, "Start_IrisRecommendations", 1) + D(ADV, "Start_TrackDocs", 1)));

            string T = "Theme";
            l.Add(new Tweak(T, "Dark mode (apps and system)",
                D(PERS, "AppsUseLightTheme", 0) + D(PERS, "SystemUsesLightTheme", 0), D(PERS, "AppsUseLightTheme", 1) + D(PERS, "SystemUsesLightTheme", 1)));
            l.Add(new Tweak(T, "Transparency effects (Mica / acrylic) on",
                D(PERS, "EnableTransparency", 1), D(PERS, "EnableTransparency", 0)));
            l.Add(new Tweak(T, "Manu red accent colour (matches the wallpaper)",
                H(@"HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent", "AccentColorMenu", "0xFF382CEC") +
                H(@"HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent", "StartColorMenu", "0xFF2A1FB0") +
                H(@"HKCU:\Software\Microsoft\Windows\DWM", "AccentColor", "0xFF382CEC") +
                H(@"HKCU:\Software\Microsoft\Windows\DWM", "ColorizationColor", "0xC4EC2C38") +
                D(@"HKCU:\Control Panel\Desktop", "AutoColorization", 0),
                H(@"HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent", "AccentColorMenu", "0xFFD77800") +
                H(@"HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent", "StartColorMenu", "0xFFA55A00") +
                H(@"HKCU:\Software\Microsoft\Windows\DWM", "AccentColor", "0xFFD77800") +
                H(@"HKCU:\Software\Microsoft\Windows\DWM", "ColorizationColor", "0xC40078D7") +
                D(@"HKCU:\Control Panel\Desktop", "AutoColorization", 1)));
            l.Add(new Tweak(T, "Clean look: no accent colour on taskbar and title bars",
                D(PERS, "ColorPrevalence", 0) + D(@"HKCU:\Software\Microsoft\Windows\DWM", "ColorPrevalence", 0), D(PERS, "ColorPrevalence", 1) + D(@"HKCU:\Software\Microsoft\Windows\DWM", "ColorPrevalence", 1)));
            l.Add(new Tweak(T, "Classic right-click menu",
                "New-Item -Path '" + LCM + @"\InprocServer32' -Force -Value '' | Out-Null", "Remove-Item -Path '" + LCM + "' -Recurse -Force -ErrorAction SilentlyContinue"));
            l.Add(new Tweak(T, "Hide taskbar search box",
                D(@"HKCU:\Software\Microsoft\Windows\CurrentVersion\Search", "SearchboxTaskbarMode", 0), D(@"HKCU:\Software\Microsoft\Windows\CurrentVersion\Search", "SearchboxTaskbarMode", 1)));
            l.Add(new Tweak(T, "Hide Task View and Widgets buttons",
                D(ADV, "ShowTaskViewButton", 0) + "try{" + D(ADV, "TaskbarDa", 0) + "}catch{}", D(ADV, "ShowTaskViewButton", 1) + "try{" + D(ADV, "TaskbarDa", 1) + "}catch{}"));
            l.Add(new Tweak(T, "Left-aligned taskbar icons",
                D(ADV, "TaskbarAl", 0), D(ADV, "TaskbarAl", 1)));
            l.Add(new Tweak(T, "Hide all desktop icons",
                D(ADV, "HideIcons", 1), D(ADV, "HideIcons", 0)));
            l.Add(new Tweak(T, "Show file extensions and hidden files",
                D(ADV, "HideFileExt", 0) + D(ADV, "Hidden", 1), D(ADV, "HideFileExt", 1) + D(ADV, "Hidden", 2)));
            l.Add(new Tweak(T, "Explorer opens 'This PC'",
                D(ADV, "LaunchTo", 1), D(ADV, "LaunchTo", 2)));
            string E = "Extras";
            l.Add(new Tweak(E, "'End task' in the taskbar right-click menu",
                D(ADV + @"\TaskbarDeveloperSettings", "TaskbarEndTask", 1), D(ADV + @"\TaskbarDeveloperSettings", "TaskbarEndTask", 0)));
            l.Add(new Tweak(E, "Show seconds in the taskbar clock",
                D(ADV, "ShowSecondsInSystemClock", 1), D(ADV, "ShowSecondsInSystemClock", 0)));
            l.Add(new Tweak(E, "Compact Explorer view (denser file lists)",
                D(ADV, "UseCompactMode", 1), D(ADV, "UseCompactMode", 0)));
            l.Add(new Tweak(E, "Enable long file paths (over 260 characters)",
                D(@"HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem", "LongPathsEnabled", 1), D(@"HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem", "LongPathsEnabled", 0)));
            l.Add(new Tweak(E, "Disable lock-screen Spotlight tips and ads",
                D(@"HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "RotatingLockScreenOverlayEnabled", 0) + D(@"HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338387Enabled", 0),
                D(@"HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "RotatingLockScreenOverlayEnabled", 1) + D(@"HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338387Enabled", 1)));
            l.Add(new Tweak(E, "Stop 'finish setting up your device' nags",
                D(@"HKCU:\Software\Microsoft\Windows\CurrentVersion\UserProfileEngagement", "ScoobeSystemSettingEnabled", 0), D(@"HKCU:\Software\Microsoft\Windows\CurrentVersion\UserProfileEngagement", "ScoobeSystemSettingEnabled", 1)));
            l.Add(new Tweak(E, "Disable Sticky Keys shortcut popup",
                S(@"HKCU:\Control Panel\Accessibility\StickyKeys", "Flags", "506"), S(@"HKCU:\Control Panel\Accessibility\StickyKeys", "Flags", "510")));
            l.Add(new Tweak(E, "Disable Snap layouts flyout on maximize hover",
                D(ADV, "EnableSnapAssistFlyout", 0), D(ADV, "EnableSnapAssistFlyout", 1)));
            l.Add(new Tweak(E, "Hide search highlights in the search box",
                D(@"HKCU:\Software\Microsoft\Windows\CurrentVersion\SearchSettings", "IsDynamicSearchBoxEnabled", 0), D(@"HKCU:\Software\Microsoft\Windows\CurrentVersion\SearchSettings", "IsDynamicSearchBoxEnabled", 1)));
            l.Add(new Tweak(E, "No automatic restart for updates while signed in",
                D(@"HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU", "NoAutoRebootWithLoggedOnUsers", 1), X(@"HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU", "NoAutoRebootWithLoggedOnUsers")));
            l.Add(new Tweak(E, "Verbose sign-in/shutdown status messages",
                D(@"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System", "VerboseStatus", 1), D(@"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System", "VerboseStatus", 0)));

            l.Add(new Tweak(T, "Minimal Manu wallpaper",
                @"$w = Join-Path $env:SystemRoot 'Web\Wallpaper\Manu\manu-dark.jpg'; if(Test-Path $w){ " +
                @"Add-Type 'using System.Runtime.InteropServices; public class WP { [DllImport(""user32.dll"", CharSet=CharSet.Auto)] public static extern int SystemParametersInfo(int a,int b,string c,int d); }'; " +
                @"[WP]::SystemParametersInfo(20,0,$w,3) | Out-Null } else { Write-Output 'Wallpaper file not found (run the Manu playbook first).' }", ""));
            return l;
        }
    }

    class MainForm : Form
    {
        Panel nav, content;
        RichTextBox log;
        Label status;
        List<Panel> pages = new List<Panel>();
        List<Button> navButtons = new List<Button>();
        List<CheckBox> appBoxes = new List<CheckBox>();
        List<CheckBox> tweakBoxes = new List<CheckBox>();
        List<Button> actionButtons = new List<Button>();
        volatile bool busy;

        public MainForm()
        {
            Text = "Manu Toolbox";
            Size = new Size(1040, 760);
            MinimumSize = new Size(900, 640);
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = Data.Bg;
            ForeColor = Data.Fg;
            Font = new Font("Segoe UI", 9.5f);

            nav = new Panel { Dock = DockStyle.Left, Width = 190, BackColor = Data.Panel };
            Label title = new Label { Text = "MANU", Font = new Font("Segoe UI Semibold", 20f), ForeColor = Data.Accent, Dock = DockStyle.Top, Height = 70, TextAlign = ContentAlignment.MiddleCenter };
            Label sub = new Label { Text = "T O O L B O X", ForeColor = Data.Dim, Dock = DockStyle.Top, Height = 22, TextAlign = ContentAlignment.TopCenter, Font = new Font("Segoe UI", 8f) };
            nav.Controls.Add(sub);
            nav.Controls.Add(title);

            Panel bottom = new Panel { Dock = DockStyle.Bottom, Height = 200, BackColor = Data.Bg, Padding = new Padding(10) };
            status = new Label { Dock = DockStyle.Top, Height = 24, ForeColor = Data.Accent, Text = "Ready" };
            log = new RichTextBox { Dock = DockStyle.Fill, BackColor = Color.FromArgb(16, 16, 20), ForeColor = Data.Fg, BorderStyle = BorderStyle.None, ReadOnly = true, Font = new Font("Consolas", 9f) };
            bottom.Controls.Add(log);
            bottom.Controls.Add(status);

            content = new Panel { Dock = DockStyle.Fill, BackColor = Data.Bg };
            Controls.Add(content);
            Controls.Add(bottom);
            Controls.Add(nav);

            pages.Add(BuildAppsPage());
            pages.Add(BuildTweakPage("Performance", "Performance tweaks", true));
            pages.Add(BuildTweakPage("Privacy", "Privacy tweaks", false));
            pages.Add(BuildTweakPage("Theme", "Minimal clean transparent theme", true));
            pages.Add(BuildTweakPage("Extras", "Extra tweaks", true));
            pages.Add(BuildDefenderPage());
            pages.Add(BuildLinuxPage());
            pages.Add(BuildMaintenancePage());
            string[] names = { "Install apps", "Performance", "Privacy", "Theme", "Extras", "Defender", "Linux (WSL + Kali)", "Maintenance" };

            for (int i = pages.Count - 1; i >= 0; i--)
            {
                pages[i].Dock = DockStyle.Fill;
                pages[i].Visible = false;
                content.Controls.Add(pages[i]);
                Button b = new Button { Text = names[i], Dock = DockStyle.Top, Height = 44, FlatStyle = FlatStyle.Flat, ForeColor = Data.Fg, BackColor = Data.Panel, TextAlign = ContentAlignment.MiddleLeft, Padding = new Padding(16, 0, 0, 0), Cursor = Cursors.Hand };
                b.FlatAppearance.BorderSize = 0;
                int idx = i;
                b.Click += delegate { ShowPage(idx); };
                navButtons.Insert(0, b);
                nav.Controls.Add(b);
            }
            nav.Controls.SetChildIndex(title, nav.Controls.Count - 1);
            ShowPage(0);
            Log("Manu Toolbox ready. Running as administrator: " + IsAdmin());
            if (WingetPath() == null) Log("WARNING: winget not found. Install 'App Installer' from the Microsoft Store to use the app installer.");
        }

        static bool IsAdmin()
        {
            return new System.Security.Principal.WindowsPrincipal(System.Security.Principal.WindowsIdentity.GetCurrent()).IsInRole(System.Security.Principal.WindowsBuiltInRole.Administrator);
        }

        static string WingetPath()
        {
            string local = Path.Combine(Environment.GetEnvironmentVariable("LOCALAPPDATA") ?? "", @"Microsoft\WindowsApps\winget.exe");
            if (File.Exists(local)) return local;
            foreach (string dir in (Environment.GetEnvironmentVariable("PATH") ?? "").Split(';'))
            {
                try { string p = Path.Combine(dir.Trim(), "winget.exe"); if (File.Exists(p)) return p; } catch { }
            }
            return null;
        }

        void ShowPage(int idx)
        {
            for (int i = 0; i < pages.Count; i++)
            {
                pages[i].Visible = (i == idx);
                navButtons[i].BackColor = (i == idx) ? Color.FromArgb(48, 48, 58) : Data.Panel;
                navButtons[i].ForeColor = (i == idx) ? Data.Accent : Data.Fg;
            }
        }

        Button MakeButton(string text, bool primary)
        {
            Button b = new Button { Text = text, AutoSize = true, MinimumSize = new Size(120, 34), FlatStyle = FlatStyle.Flat, Cursor = Cursors.Hand, Margin = new Padding(0, 0, 8, 0) };
            b.FlatAppearance.BorderColor = primary ? Data.Accent : Data.Dim;
            b.BackColor = primary ? Data.Accent : Data.Panel;
            b.ForeColor = primary ? Color.White : Data.Fg;
            actionButtons.Add(b);
            return b;
        }

        Panel BuildAppsPage()
        {
            Panel page = new Panel { Padding = new Padding(16) };
            Label h = new Label { Text = "Install apps (via winget)", Dock = DockStyle.Top, Height = 36, Font = new Font("Segoe UI Semibold", 13f) };
            FlowLayoutPanel buttons = new FlowLayoutPanel { Dock = DockStyle.Bottom, Height = 46, Padding = new Padding(0, 8, 0, 0) };
            Button install = MakeButton("Install selected", true);
            Button none = MakeButton("Select none", false);
            Button upgrade = MakeButton("Upgrade all apps", false);
            buttons.Controls.Add(install); buttons.Controls.Add(none); buttons.Controls.Add(upgrade);

            FlowLayoutPanel list = new FlowLayoutPanel { Dock = DockStyle.Fill, AutoScroll = true, WrapContents = true, FlowDirection = FlowDirection.LeftToRight };
            string lastGroup = null;
            foreach (App a in Data.Apps())
            {
                if (a.Group != lastGroup)
                {
                    Label gl = new Label { Text = a.Group.ToUpper(), ForeColor = Data.Accent, Width = 720, Height = 30, Padding = new Padding(0, 10, 0, 0), Font = new Font("Segoe UI Semibold", 9f) };
                    list.Controls.Add(gl);
                    list.SetFlowBreak(gl, true);
                    lastGroup = a.Group;
                }
                CheckBox cb = new CheckBox { Text = a.Name, Tag = a, Width = 340, Height = 26, ForeColor = Data.Fg, Checked = a.Default };
                appBoxes.Add(cb);
                list.Controls.Add(cb);
            }
            page.Controls.Add(list);
            page.Controls.Add(buttons);
            page.Controls.Add(h);

            install.Click += delegate { InstallSelected(); };
            none.Click += delegate { foreach (CheckBox c in appBoxes) c.Checked = false; };
            upgrade.Click += delegate { RunJob("Upgrading all apps", delegate { RunExe(WingetPath(), "upgrade --all --silent --accept-package-agreements --accept-source-agreements --include-unknown"); }); };
            return page;
        }

        Panel BuildTweakPage(string group, string heading, bool restartExplorer)
        {
            Panel page = new Panel { Padding = new Padding(16) };
            Label h = new Label { Text = heading, Dock = DockStyle.Top, Height = 36, Font = new Font("Segoe UI Semibold", 13f) };
            FlowLayoutPanel buttons = new FlowLayoutPanel { Dock = DockStyle.Bottom, Height = 46, Padding = new Padding(0, 8, 0, 0) };
            Button apply = MakeButton("Apply selected", true);
            Button undo = MakeButton("Undo selected", false);
            Button all = MakeButton("Select all", false);
            buttons.Controls.Add(apply); buttons.Controls.Add(undo); buttons.Controls.Add(all);

            FlowLayoutPanel list = new FlowLayoutPanel { Dock = DockStyle.Fill, AutoScroll = true, FlowDirection = FlowDirection.TopDown, WrapContents = false };
            List<CheckBox> mine = new List<CheckBox>();
            foreach (Tweak t in Data.Tweaks())
            {
                if (t.Group != group) continue;
                CheckBox cb = new CheckBox { Text = t.Name, Tag = t, Width = 700, Height = 28, ForeColor = Data.Fg };
                mine.Add(cb); tweakBoxes.Add(cb);
                list.Controls.Add(cb);
            }
            page.Controls.Add(list);
            page.Controls.Add(buttons);
            page.Controls.Add(h);

            all.Click += delegate { foreach (CheckBox c in mine) c.Checked = true; };
            apply.Click += delegate { RunTweaks(mine, true, restartExplorer); };
            undo.Click += delegate { RunTweaks(mine, false, restartExplorer); };
            return page;
        }

        Panel BuildMaintenancePage()
        {
            Panel page = new Panel { Padding = new Padding(16) };
            Label h = new Label { Text = "Maintenance and repair", Dock = DockStyle.Top, Height = 36, Font = new Font("Segoe UI Semibold", 13f) };
            FlowLayoutPanel list = new FlowLayoutPanel { Dock = DockStyle.Fill, AutoScroll = true, FlowDirection = FlowDirection.TopDown, WrapContents = false };
            AddAction(list, "Clean temp files and empty Recycle Bin", "Clean up",
                Data.Prelude + @"$t=@($env:TEMP,(Join-Path $env:SystemRoot 'Temp'),(Join-Path $env:SystemRoot 'Prefetch')); foreach($d in $t){ Get-ChildItem $d -Force -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue }; Clear-RecycleBin -Force -ErrorAction SilentlyContinue; 'Done.'");
            AddAction(list, "System File Checker (sfc /scannow)", "Run SFC", "sfc /scannow");
            AddAction(list, "Repair Windows image (DISM RestoreHealth)", "Run DISM", "DISM /Online /Cleanup-Image /RestoreHealth");
            AddAction(list, "Flush DNS cache", "Flush DNS", "ipconfig /flushdns");
            AddAction(list, "Reset network stack (restart needed)", "Reset network", "netsh winsock reset; netsh int ip reset; ipconfig /flushdns");
            AddAction(list, "Restart Windows Explorer", "Restart Explorer", "Stop-Process -Name explorer -Force");
            AddAction(list, "Create a restore point", "Restore point", Data.Prelude + "Enable-ComputerRestore -Drive ($env:SystemDrive + '\\'); Checkpoint-Computer -Description 'Manu Toolbox' -RestorePointType MODIFY_SETTINGS; 'Restore point requested.'");
            AddAction(list, "Open Windows Update", "Open Update", "Start-Process 'ms-settings:windowsupdate'");
            page.Controls.Add(list);
            page.Controls.Add(h);
            return page;
        }

        Label defStatus;

        Panel BuildDefenderPage()
        {
            Panel page = new Panel { Padding = new Padding(16) };
            Label h = new Label { Text = "Windows Defender", Dock = DockStyle.Top, Height = 36, Font = new Font("Segoe UI Semibold", 13f) };
            defStatus = new Label { Dock = DockStyle.Top, Height = 34, Font = new Font("Segoe UI Semibold", 11f), ForeColor = Data.Dim, Text = "Status: press Refresh" };
            Label info = new Label
            {
                Dock = DockStyle.Top,
                Height = 150,
                ForeColor = Data.Dim,
                Text = "Disable Defender turns real-time protection, behaviour monitoring, cloud reporting and SmartScreen off, and adds a startup task " +
                       "that keeps them off after every restart. It stays off until YOU press 'Enable Defender' (or a Windows feature update resets it).\r\n\r\n" +
                       "Step 1: turn OFF Tamper Protection in Windows Security (Virus && threat protection > Manage settings). Windows does not let any program do this for you.\r\n" +
                       "Step 2: press 'Disable Defender permanently'.\r\n\r\n" +
                       "Security warning: without an antivirus, malware is not blocked. Only use this if you know what you download."
            };
            FlowLayoutPanel buttons = new FlowLayoutPanel { Dock = DockStyle.Top, Height = 54, Padding = new Padding(0, 8, 0, 0) };
            Button refresh = MakeButton("Refresh status", false);
            Button open = MakeButton("Open Windows Security", false);
            Button off = MakeButton("Disable Defender permanently", true);
            Button on = MakeButton("Enable Defender", false);
            off.MinimumSize = new Size(210, 34);
            buttons.Controls.Add(refresh); buttons.Controls.Add(open); buttons.Controls.Add(off); buttons.Controls.Add(on);
            page.Controls.Add(buttons);
            page.Controls.Add(info);
            page.Controls.Add(defStatus);
            page.Controls.Add(h);

            refresh.Click += delegate { RunJob("Checking Defender", delegate { RefreshDefender(); }); };
            open.Click += delegate { try { Process.Start("windowsdefender://threatsettings"); } catch (Exception ex) { Log("Could not open Windows Security: " + ex.Message); } };
            off.Click += delegate
            {
                DialogResult r = MessageBox.Show(this,
                    "This turns Windows Defender off and keeps it off after restarts, until you press 'Enable Defender'.\r\n\r\nYour PC will have no real-time malware protection. Continue?",
                    "Disable Windows Defender", MessageBoxButtons.YesNo, MessageBoxIcon.Warning, MessageBoxDefaultButton.Button2);
                if (r != DialogResult.Yes) return;
                RunJob("Disabling Defender", delegate
                {
                    string o = RunPSCapture(Data.DefenderOff);
                    if (o.Contains("TAMPER_ON"))
                    {
                        Log("Tamper Protection is ON, so Windows blocked the change. Turn it off in Windows Security, then press the button again.");
                        try { Process.Start("windowsdefender://threatsettings"); } catch { }
                    }
                    else if (o.Contains("DEFENDER_OFF")) Log("Defender is now OFF and will stay off after restarts. Press 'Enable Defender' to turn it back on.");
                    else Log("Defender change finished, but the result is unclear. Press Refresh to check.");
                    RefreshDefender();
                });
            };
            on.Click += delegate
            {
                RunJob("Enabling Defender", delegate
                {
                    string o = RunPSCapture(Data.DefenderOn);
                    Log(o.Contains("DEFENDER_ON") ? "Defender is ON again (startup task removed). A restart may be needed." : "Finished. Press Refresh to check.");
                    RefreshDefender();
                });
            };
            return page;
        }

        void RefreshDefender()
        {
            string o = RunPSCapture(Data.DefenderStatus).Trim();
            string text; Color c;
            if (o.Contains("RT=True")) { text = "Status: Defender real-time protection is ON"; c = Color.FromArgb(120, 220, 140); }
            else if (o.Contains("RT=False")) { text = "Status: Defender real-time protection is OFF" + (o.Contains("TASK=True") ? "  (kept off after restarts)" : ""); c = Color.FromArgb(255, 150, 120); }
            else { text = "Status: unknown (Defender may be fully disabled or replaced by another antivirus)"; c = Data.Dim; }
            if (o.Contains("TAMPER=True")) text += "  |  Tamper Protection: ON";
            BeginInvoke(new Action(delegate { defStatus.Text = text; defStatus.ForeColor = c; }));
        }

        Panel BuildLinuxPage()
        {
            Panel page = new Panel { Padding = new Padding(16) };
            Label h = new Label { Text = "WSL and Kali Linux", Dock = DockStyle.Top, Height = 36, Font = new Font("Segoe UI Semibold", 13f) };
            Label info = new Label
            {
                Dock = DockStyle.Top,
                Height = 78,
                ForeColor = Data.Dim,
                Text = "Order: 1) Install WSL + Kali, restart if asked, 2) Open Kali once and create your user, 3) optionally add Win-KeX (desktop) and the Kali tools."
            };
            FlowLayoutPanel list = new FlowLayoutPanel { Dock = DockStyle.Fill, AutoScroll = true, FlowDirection = FlowDirection.TopDown, WrapContents = false };
            page.Controls.Add(list);
            page.Controls.Add(info);
            page.Controls.Add(h);
            AddAction(list, "Enable WSL 2 and install Kali Linux", "Install WSL + Kali", Data.WslInstallKali);
            AddAction(list, "Open Kali Linux (first run creates your user)", "Open Kali", "Start-Process wsl.exe -ArgumentList '-d kali-linux'");
            AddAction(list, "Install Win-KeX (Kali desktop in a window)", "Install Win-KeX", Data.WslKex);
            AddAction(list, "Install Kali default tools (large download, several GB)", "Kali tools", Data.WslKaliTools);
            AddAction(list, "Update the WSL kernel", "Update WSL", Data.WslPrelude + "W --update");
            AddAction(list, "Show installed Linux distributions", "List distros", Data.WslPrelude + "W -l -v");
            return page;
        }

        string RunPSCapture(string script)
        {
            string enc = Convert.ToBase64String(Encoding.Unicode.GetBytes(script));
            ProcessStartInfo psi = new ProcessStartInfo("powershell.exe", "-NoProfile -ExecutionPolicy Bypass -EncodedCommand " + enc);
            psi.UseShellExecute = false;
            psi.RedirectStandardOutput = true;
            psi.RedirectStandardError = true;
            psi.CreateNoWindow = true;
            psi.StandardOutputEncoding = Encoding.UTF8;
            using (Process p = new Process())
            {
                p.StartInfo = psi;
                p.Start();
                string err = null;
                p.ErrorDataReceived += delegate { };
                p.BeginErrorReadLine();
                string o = p.StandardOutput.ReadToEnd();
                p.WaitForExit();
                if (err != null) o += err;
                return o;
            }
        }

        void AddAction(FlowLayoutPanel host, string label, string buttonText, string script)
        {
            FlowLayoutPanel row = new FlowLayoutPanel { Width = 760, Height = 44, WrapContents = false };
            Button b = MakeButton(buttonText, false);
            b.Width = 150;
            Label l = new Label { Text = label, AutoSize = false, Width = 520, Height = 34, TextAlign = ContentAlignment.MiddleLeft };
            b.Click += delegate { RunJob(label, delegate { RunPS(script); }); };
            row.Controls.Add(b); row.Controls.Add(l);
            host.Controls.Add(row);
        }

        // ---------- jobs ----------
        void InstallSelected()
        {
            List<App> sel = new List<App>();
            foreach (CheckBox c in appBoxes) if (c.Checked) sel.Add((App)c.Tag);
            if (sel.Count == 0) { Log("Nothing selected."); return; }
            string wg = WingetPath();
            if (wg == null) { Log("winget was not found."); return; }
            RunJob("Installing apps", delegate
            {
                int ok = 0, fail = 0, n = 0;
                foreach (App a in sel)
                {
                    n++;
                    SetStatus("Installing " + a.Name + " (" + n + "/" + sel.Count + ")");
                    Log("==> " + a.Name + "  [" + a.Id + "]");
                    int code = RunExe(wg, "install -e --id " + a.Id + " --silent --accept-package-agreements --accept-source-agreements");
                    // 0 = ok, -1978335189 = already installed / no applicable upgrade
                    if (code == 0 || code == -1978335189) ok++; else { fail++; Log("    failed with exit code " + code); }
                }
                Log("Finished: " + ok + " ok, " + fail + " failed.");
            });
        }

        void RunTweaks(List<CheckBox> boxes, bool apply, bool restartExplorer)
        {
            List<Tweak> sel = new List<Tweak>();
            foreach (CheckBox c in boxes) if (c.Checked) sel.Add((Tweak)c.Tag);
            if (sel.Count == 0) { Log("Nothing selected."); return; }
            RunJob(apply ? "Applying tweaks" : "Undoing tweaks", delegate
            {
                foreach (Tweak t in sel)
                {
                    string script = apply ? t.Apply : t.Undo;
                    if (string.IsNullOrEmpty(script)) { Log("-- " + t.Name + ": nothing to undo."); continue; }
                    Log((apply ? "++ " : "-- ") + t.Name);
                    RunPS(Data.Prelude + script);
                }
                if (restartExplorer) { Log("Restarting Explorer..."); RunPS("Stop-Process -Name explorer -Force"); }
                Log("Done. Some changes need a sign-out or restart.");
            });
        }

        void RunJob(string name, ThreadStart work)
        {
            if (busy) { Log("Another task is still running."); return; }
            busy = true;
            SetEnabled(false);
            SetStatus(name + "...");
            Thread t = new Thread(delegate ()
            {
                try { work(); }
                catch (Exception ex) { Log("ERROR: " + ex.Message); }
                finally { busy = false; SetEnabled(true); SetStatus("Ready"); }
            });
            t.IsBackground = true;
            t.Start();
        }

        int RunPS(string script)
        {
            string enc = Convert.ToBase64String(Encoding.Unicode.GetBytes(script));
            return RunExe("powershell.exe", "-NoProfile -ExecutionPolicy Bypass -EncodedCommand " + enc);
        }

        int RunExe(string file, string args)
        {
            ProcessStartInfo psi = new ProcessStartInfo(file, args);
            psi.UseShellExecute = false;
            psi.RedirectStandardOutput = true;
            psi.RedirectStandardError = true;
            psi.CreateNoWindow = true;
            psi.StandardOutputEncoding = Encoding.UTF8;
            psi.StandardErrorEncoding = Encoding.UTF8;
            using (Process p = new Process())
            {
                p.StartInfo = psi;
                DataReceivedEventHandler h = delegate (object s, DataReceivedEventArgs e)
                {
                    if (e.Data == null) return;
                    string line = e.Data.Replace("\r", "").Trim();
                    if (line.Length < 3) return; // spinner characters
                    Log("    " + line);
                };
                p.OutputDataReceived += h;
                p.ErrorDataReceived += h;
                p.Start();
                p.BeginOutputReadLine();
                p.BeginErrorReadLine();
                p.WaitForExit();
                return p.ExitCode;
            }
        }

        void Log(string text)
        {
            if (InvokeRequired) { BeginInvoke(new Action<string>(Log), text); return; }
            log.AppendText(text + Environment.NewLine);
            log.SelectionStart = log.TextLength;
            log.ScrollToCaret();
        }

        void SetStatus(string text)
        {
            if (InvokeRequired) { BeginInvoke(new Action<string>(SetStatus), text); return; }
            status.Text = text;
        }

        void SetEnabled(bool on)
        {
            if (InvokeRequired) { BeginInvoke(new Action<bool>(SetEnabled), on); return; }
            foreach (Button b in actionButtons) b.Enabled = on;
        }
    }

    static class Program
    {
        [STAThread]
        static int Main(string[] args)
        {
            // Headless mode used by the Manu OS playbook:  ManuToolbox.exe --defender-off | --defender-on
            if (args.Length > 0 && (args[0] == "--defender-off" || args[0] == "--defender-on"))
            {
                string script = args[0] == "--defender-off" ? Data.DefenderOff : Data.DefenderOn;
                string enc = Convert.ToBase64String(Encoding.Unicode.GetBytes(script));
                ProcessStartInfo psi = new ProcessStartInfo("powershell.exe", "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -EncodedCommand " + enc);
                psi.UseShellExecute = false;
                psi.CreateNoWindow = true;
                using (Process p = Process.Start(psi)) { p.WaitForExit(); return p.ExitCode; }
            }
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.Run(new MainForm());
            return 0;
        }
    }
}
