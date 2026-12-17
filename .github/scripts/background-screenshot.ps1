param(
    [Parameter(Mandatory)] [string] $Screenshot,
    [Parameter(Mandatory)] [string] $App,
    [Parameter(Mandatory)] [string] $Recording,
    [Parameter(Mandatory)] [string] $Out
)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'this changes the display resolution and scale and types keys, so it runs only on a CI runner' }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;

public class Comparison {
    public Size Left, Right, Compared;
    public int DifferentPixels, LargestChannelDifference, LitPixels;

    public override string ToString() {
        return "sizes " + Left + " and " + Right + ", middle " + Compared + ": " + DifferentPixels + " of " + Compared.Width * Compared.Height + " pixels differ, largest channel difference " + LargestChannelDifference + ", " + LitPixels + " pixels are not black";
    }
}

public static class Desktop {
    const int PerMonitorAwareV2 = -4;
    const uint EventSystemForeground = 3;
    const uint WinEventOutOfContext = 0;

    const int CurrentDisplaySettings = -1;
    const int CouldNotReadDisplaySettings = -100;
    const int DevModeSize = 220;
    const int DevModeSizeOffset = 68;
    const int DevModeFieldsOffset = 72;
    const int DevModeWidthOffset = 172;
    const int DevModeHeightOffset = 176;
    const int DevModeWidthField = 0x80000;
    const int DevModeHeightField = 0x100000;

    const uint OnlyActivePaths = 2;
    const int DisplayPathSize = 72;
    const int DisplayModeSize = 64;
    const int AdapterLowOffset = 0;
    const int AdapterHighOffset = 4;
    const int SourceIdOffset = 8;
    const int GetScaleRequest = -3;
    const int SetScaleRequest = -4;
    const int LowestStepField = 5;
    const int CurrentStepField = 6;
    const int HighestStepField = 7;

    const int AlwaysOnTop = -1;
    const uint KeepSize = 0x0001;
    const uint KeepPosition = 0x0002;
    const uint KeepOrder = 0x0004;
    const uint DoNotActivate = 0x0010;

    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    delegate bool EnumProc(IntPtr window, IntPtr data);

    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc callback, IntPtr data);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr window, out RECT rect);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr window, ref POINT point);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr window);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int w, int h, uint flags);
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(byte[] mode, uint flags);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettingsW(string device, int index, byte[] mode);
    [DllImport("user32.dll")] static extern int GetDisplayConfigBufferSizes(uint flags, out uint paths, out uint modes);
    [DllImport("user32.dll")] static extern int QueryDisplayConfig(uint flags, ref uint paths, byte[] path, ref uint modes, byte[] mode, IntPtr topology);
    [DllImport("user32.dll")] static extern int DisplayConfigGetDeviceInfo(int[] packet);
    [DllImport("user32.dll")] static extern int DisplayConfigSetDeviceInfo(int[] packet);

    delegate void ForegroundProc(IntPtr hook, uint kind, IntPtr window, int target, int child, uint thread, uint time);
    [DllImport("user32.dll")] static extern IntPtr SetWinEventHook(uint first, uint last, IntPtr module, ForegroundProc callback, uint process, uint thread, uint flags);
    static readonly ForegroundProc OnForeground = delegate { ForegroundChanges++; };
    public static int ForegroundChanges;

    public static bool QueueEveryForegroundChange() {
        return SetWinEventHook(EventSystemForeground, EventSystemForeground, IntPtr.Zero, OnForeground, 0, 0, WinEventOutOfContext) != IntPtr.Zero;
    }

    public static void UsePhysicalPixels() { SetThreadDpiAwarenessContext(new IntPtr(PerMonitorAwareV2)); }

    public static int SetResolution(int width, int height) {
        byte[] mode = new byte[DevModeSize];
        BitConverter.GetBytes((ushort)DevModeSize).CopyTo(mode, DevModeSizeOffset);
        if (!EnumDisplaySettingsW(null, CurrentDisplaySettings, mode)) return CouldNotReadDisplaySettings;
        BitConverter.GetBytes(DevModeWidthField | DevModeHeightField).CopyTo(mode, DevModeFieldsOffset);
        BitConverter.GetBytes(width).CopyTo(mode, DevModeWidthOffset);
        BitConverter.GetBytes(height).CopyTo(mode, DevModeHeightOffset);
        return ChangeDisplaySettingsW(mode, 0);
    }

    static void Require(string call, int result) {
        if (result != 0) throw new InvalidOperationException(call + " returned " + result);
    }

    public static string SetScaleToStepsAboveLowest(int steps) {
        uint paths, modes;
        Require("GetDisplayConfigBufferSizes", GetDisplayConfigBufferSizes(OnlyActivePaths, out paths, out modes));
        byte[] path = new byte[paths * DisplayPathSize], mode = new byte[modes * DisplayModeSize];
        Require("QueryDisplayConfig", QueryDisplayConfig(OnlyActivePaths, ref paths, path, ref modes, mode, IntPtr.Zero));
        int low = BitConverter.ToInt32(path, AdapterLowOffset), high = BitConverter.ToInt32(path, AdapterHighOffset), id = BitConverter.ToInt32(path, SourceIdOffset);
        int[] get = { GetScaleRequest, 8 * sizeof(int), low, high, id, 0, 0, 0 };
        Require("DisplayConfigGetDeviceInfo", DisplayConfigGetDeviceInfo(get));
        int[] set = { SetScaleRequest, 6 * sizeof(int), low, high, id, get[LowestStepField] + steps };
        Require("DisplayConfigSetDeviceInfo", DisplayConfigSetDeviceInfo(set));
        return "lowest step " + get[LowestStepField] + ", was " + get[CurrentStepField] + ", highest " + get[HighestStepField];
    }

    public static IntPtr[] VisibleWindows(int process) {
        List<IntPtr> found = new List<IntPtr>();
        EnumWindows(delegate(IntPtr window, IntPtr data) {
            uint owner;
            GetWindowThreadProcessId(window, out owner);
            if (owner == process && IsWindowVisible(window)) found.Add(window);
            return true;
        }, IntPtr.Zero);
        return found.ToArray();
    }

    public static void Resize(IntPtr window, int width, int height) { SetWindowPos(window, IntPtr.Zero, 0, 0, width, height, KeepPosition | KeepOrder | DoNotActivate); }

    public static void PinToCorner(IntPtr window) { SetWindowPos(window, new IntPtr(AlwaysOnTop), 0, 0, 0, 0, KeepSize | DoNotActivate); }

    public static Bitmap CaptureClient(IntPtr window) {
        RECT client; POINT origin = new POINT();
        GetClientRect(window, out client);
        ClientToScreen(window, ref origin);
        Bitmap image = new Bitmap(client.R, client.B, PixelFormat.Format32bppArgb);
        using (Graphics graphics = Graphics.FromImage(image))
            graphics.CopyFromScreen(origin.X, origin.Y, 0, 0, image.Size, CopyPixelOperation.SourceCopy);
        return image;
    }

    static byte[] Pixels(Bitmap image) {
        Rectangle all = new Rectangle(Point.Empty, image.Size);
        BitmapData data = image.LockBits(all, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        byte[] bytes = new byte[data.Stride * data.Height];
        Marshal.Copy(data.Scan0, bytes, 0, bytes.Length);
        image.UnlockBits(data);
        return bytes;
    }

    static Bitmap Middle(Bitmap image, Size size) {
        Point corner = new Point((image.Width - size.Width) / 2, (image.Height - size.Height) / 2);
        return image.Clone(new Rectangle(corner, size), PixelFormat.Format32bppArgb);
    }

    public static Comparison Compare(Bitmap left, Bitmap right) {
        Comparison found = new Comparison { Left = left.Size, Right = right.Size };
        found.Compared = new Size(Math.Min(left.Width, right.Width), Math.Min(left.Height, right.Height));
        byte[] a = Pixels(Middle(left, found.Compared)), b = Pixels(Middle(right, found.Compared));
        for (int i = 0; i < a.Length; i += 4) {
            int most = 0;
            for (int channel = 0; channel < 3; channel++) most = Math.Max(most, Math.Abs(a[i + channel] - b[i + channel]));
            if (most > 0) found.DifferentPixels++;
            if (a[i] + a[i + 1] + a[i + 2] > 0) found.LitPixels++;
            found.LargestChannelDifference = Math.Max(found.LargestChannelDifference, most);
        }
        return found;
    }
}
'@
[Desktop]::UsePhysicalPixels()
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$Screenshot = (Resolve-Path $Screenshot).Path
$App = (Resolve-Path $App).Path
$Recording = (Resolve-Path $Recording).Path
$evidence = Join-Path $Out 'evidence.txt'
$failed = $false
function Note([string] $line) { Write-Host $line; Add-Content -Encoding UTF8 $evidence $line }
function Fail([string] $line) { Note "FAILED: $line"; $script:failed = $true }

function Keep-RunnerOffPtt {
    $site = 'ws.ptt.cc'
    $hosts = Join-Path $env:SystemRoot 'System32\drivers\etc\hosts'
    Add-Content -Encoding ASCII $hosts "`r`n127.0.0.1 $site`r`n::1 $site"
    ipconfig /flushdns | Out-Null
    $elsewhere = [System.Net.Dns]::GetHostAddresses($site) | Where-Object { -not [System.Net.IPAddress]::IsLoopback($_) }
    if ($elsewhere) { throw "$site still resolves to $elsewhere, so bbs-app.exe is not started" }
    Note "$site resolves only to this runner"
}
Keep-RunnerOffPtt

Note "Windows $([Environment]::OSVersion.Version), GPU: $((Get-CimInstance Win32_VideoController).Name -join ', ')"
$largestRunnerResolution = New-Object System.Drawing.Size 1920, 1080
$result = [Desktop]::SetResolution($largestRunnerResolution.Width, $largestRunnerResolution.Height)
if ($result -ne 0) { Fail "setting the resolution to $largestRunnerResolution returned $result" }
Start-Sleep 2
Note "Screen is $([System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Size)"

$form = New-Object System.Windows.Forms.Form -Property @{ Text = 'person at work'; Left = 1200; Top = 600; StartPosition = 'Manual' }
$typed = New-Object System.Windows.Forms.TextBox -Property @{ Multiline = $true; Dock = 'Fill' }
$form.Controls.Add($typed)
$form.Show()
if (-not [Desktop]::QueueEveryForegroundChange()) { throw 'could not watch foreground changes' }

function Focus-Typist {
    $form.TopMost = $true
    $form.Activate()
    [Desktop]::SetForegroundWindow($form.Handle) | Out-Null
    $typed.Focus() | Out-Null
    [System.Windows.Forms.Application]::DoEvents()
    $typed.Clear()
    [Desktop]::ForegroundChanges = 0
}

function Watch-ForegroundWhileTyping([System.Diagnostics.Process] $process, [int] $milliseconds) {
    $seen = @{ Sent = 0; Samples = 0; ForegroundLost = 0; VisibleWindows = 0 }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (-not $process.HasExited -and $clock.ElapsedMilliseconds -lt $milliseconds) {
        if ([Desktop]::GetForegroundWindow() -eq $form.Handle) {
            [System.Windows.Forms.SendKeys]::SendWait('a')
            $seen.Sent++
        } else {
            $seen.ForegroundLost++
        }
        $seen.VisibleWindows = [Math]::Max($seen.VisibleWindows, [Desktop]::VisibleWindows($process.Id).Count)
        $seen.Samples++
        [System.Windows.Forms.Application]::DoEvents()
    }
    [System.Windows.Forms.Application]::DoEvents()
    $seen.Arrived = $typed.Text.Length
    $seen.ForegroundChanges = [Desktop]::ForegroundChanges
    $seen
}

function Save-InBackground([string] $name, [string[]] $page, [string] $scale) {
    $percent = [int](100 * [double]$scale)
    Focus-Typist
    if ([Desktop]::GetForegroundWindow() -ne $form.Handle) { throw 'the typing form could not take the foreground' }
    $log = Join-Path $Out "$name-$percent.log"
    $arguments = $page + @('--scale', $scale, "`"$Out\$name-$percent.png`"")
    $process = Start-Process $Screenshot -ArgumentList $arguments -NoNewWindow -PassThru -RedirectStandardError $log
    $null = $process.Handle
    $seen = Watch-ForegroundWhileTyping $process 60000
    if (-not $process.HasExited) { $process.Kill(); Fail "$name ${percent}%: timed out"; return }
    Note "$name ${percent}%: exit $($process.ExitCode), $($seen.Samples) samples, foreground lost in $($seen.ForegroundLost), $($seen.ForegroundChanges) foreground changes, most visible windows $($seen.VisibleWindows), $($seen.Arrived) of $($seen.Sent) keys arrived"
    if ($process.ExitCode -ne 0) { Get-Content $log | ForEach-Object { Note "  $_" } }
    if ($process.ExitCode -ne 0 -or $seen.ForegroundLost -gt 0 -or $seen.ForegroundChanges -gt 0 -or $seen.VisibleWindows -gt 0 -or $seen.Arrived -ne $seen.Sent) { Fail "$name ${percent}% failed or disturbed the desktop" }
}

$recordedPages = @(
    @{ Name = 'login'; At = '5316' }
    @{ Name = 'main-menu'; At = '13260' }
    @{ Name = 'board-list'; At = '14493' }
    @{ Name = 'gossiping-entry-art'; At = '15336' }
    @{ Name = 'c-chat-entry-art'; At = '25788' }
)
foreach ($scale in '1', '1.25', '1.5', '2') {
    Save-InBackground 'background' @() $scale
    foreach ($page in $recordedPages) {
        Save-InBackground $page.Name @('--replay', "`"$Recording`"", '--at', $page.At) $scale
    }
}

Save-InBackground 'resized-640x400' @('--size', '640x400') '1'
Save-InBackground 'resized-1600x1000' @('--size', '1600x1000') '1.25'
Save-InBackground 'resized-240x160' @('--size', '240x160') '1'
Save-InBackground 'resized-main-menu-1001x1300' @('--replay', "`"$Recording`"", '--at', '13260', '--size', '1001x1300') '1.5'
Save-InBackground 'blinked-out-main-menu' @('--replay', "`"$Recording`"", '--at', '13260', '--blinked-out') '1.5'

function Save-AtSizeOf([System.Drawing.Bitmap] $image, [string] $scale, [string] $path) {
    $size = "$($image.Width)x$($image.Height)"
    $process = Start-Process $Screenshot -ArgumentList @('--below-title-bar', '--scale', $scale, '--size', $size, "`"$path`"") -NoNewWindow -PassThru -Wait
    if ($process.ExitCode -ne 0) { throw "ptt-screenshot could not draw $size at scale $scale" }
}

$unscaledDpi = 96
$titleBarHeight = 32
$sizeThatFitsAtEveryScale = New-Object System.Drawing.Size 900, 640
$mostRoundingDifference = 1
$mostRoundedPixels = 16
$comparableScales = @(
    @{ Percent = 100; StepsAboveLowest = 0 }
    @{ Percent = 125; StepsAboveLowest = 1 }
    @{ Percent = 150; StepsAboveLowest = 2 }
)
function Set-DisplayScale([int] $percent, [int] $stepsAboveLowest) {
    try { Note "Set display scale to ${percent}%: $([Desktop]::SetScaleToStepsAboveLowest($stepsAboveLowest))" }
    catch { Fail "setting the display scale to ${percent}%: $_"; return $false }
    Start-Sleep 3
    $true
}

function Start-OnDesktop([int] $percent) {
    $process = Start-Process $App -ArgumentList '--fake-page', '--steady-cursor' -PassThru
    $seen = Watch-ForegroundWhileTyping $process 5000
    Note "control, bbs-app.exe --fake-page on the desktop: foreground lost in $($seen.ForegroundLost) of $($seen.Samples) samples, $($seen.ForegroundChanges) foreground changes, most visible windows $($seen.VisibleWindows)"
    if ($seen.ForegroundChanges -eq 0) { Fail 'the foreground watch missed a normal start' }
    $process.Refresh()
    if ($process.MainWindowHandle -eq [IntPtr]::Zero) { Fail "bbs-app.exe has no window at ${percent}%"; return $null }
    $process
}

function Get-BelowTitleBar([System.Drawing.Bitmap] $window, [int] $percent) {
    $titleBar = $titleBarHeight * $percent / 100
    $below = New-Object System.Drawing.Rectangle 0, $titleBar, $window.Width, ($window.Height - $titleBar)
    $window.Clone($below, $window.PixelFormat)
}

function Save-Desktop([System.Diagnostics.Process] $process, [int] $percent, [string] $name) {
    $window = $process.MainWindowHandle
    $form.Hide()
    [Desktop]::PinToCorner($window)
    Start-Sleep 2
    $client = [Desktop]::CaptureClient($window)
    $client.Save("$Out\$name.png", [System.Drawing.Imaging.ImageFormat]::Png)
    $dpi = [Desktop]::GetDpiForWindow($window)
    if ($dpi -ne $unscaledDpi * $percent / 100) { Fail "bbs-app.exe is at $dpi dpi, not at ${percent}%" }
    $form.Show()
    @{ Name = $name; Percent = $percent; Image = $client }
}

$onScreen = @()
foreach ($scale in $comparableScales) {
    $percent = $scale.Percent
    if (-not (Set-DisplayScale $percent $scale.StepsAboveLowest)) { continue }
    Focus-Typist
    $process = Start-OnDesktop $percent
    if (-not $process) { continue }
    $onScreen += Save-Desktop $process $percent "desktop-$percent"
    $process.Kill()
    $process.WaitForExit()
}

if (Set-DisplayScale 100 0) {
    Focus-Typist
    $process = Start-OnDesktop 100
    if ($process) {
        [Desktop]::Resize($process.MainWindowHandle, $sizeThatFitsAtEveryScale.Width, $sizeThatFitsAtEveryScale.Height)
        foreach ($scale in $comparableScales[2], $comparableScales[0], $comparableScales[1]) {
            if (-not (Set-DisplayScale $scale.Percent $scale.StepsAboveLowest)) { continue }
            $onScreen += Save-Desktop $process $scale.Percent "desktop-changed-to-$($scale.Percent)"
        }
        $process.Kill()
        $process.WaitForExit()
    }
}

$null = Set-DisplayScale 100 0
foreach ($shown in $onScreen) {
    $percent = $shown.Percent
    $sameSize = "$Out\background-like-$($shown.Name).png"
    Save-AtSizeOf $shown.Image ([string]($percent / 100)) $sameSize
    $comparison = [Desktop]::Compare((Get-BelowTitleBar $shown.Image $percent), (Get-BelowTitleBar (New-Object System.Drawing.Bitmap $sameSize) $percent))
    Note "$($shown.Name), bbs-app.exe on screen at ${percent}% below its title bar, against a background screenshot taken at 100%: $comparison"
    if ($comparison.Left -ne $comparison.Right) { Fail "the pictures of $($shown.Name) are not the same size" }
    if ($comparison.LitPixels -eq 0) { Fail "$($shown.Name) is all black" }
    if ($comparison.LargestChannelDifference -gt $mostRoundingDifference -or $comparison.DifferentPixels -gt $mostRoundedPixels) { Fail "the background screenshot is not what bbs-app.exe shows in $($shown.Name)" }
}
Note "SKIPPED: 200% is not compared, Windows offers at most 175% on a $largestRunnerResolution screen"
if ($failed) { throw 'a check failed; see the FAILED lines in evidence.txt' }
