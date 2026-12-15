param(
    [Parameter(Mandatory)] [string] $Screenshot,
    [Parameter(Mandatory)] [string] $App,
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
$evidence = Join-Path $Out 'evidence.txt'
$failed = $false
function Note([string] $line) { Write-Host $line; Add-Content -Encoding UTF8 $evidence $line }
function Fail([string] $line) { Note "FAILED: $line"; $script:failed = $true }

Note "Windows $([Environment]::OSVersion.Version), GPU: $((Get-CimInstance Win32_VideoController).Name -join ', ')"
$largestRunnerResolution = New-Object System.Drawing.Size 1920, 1080
$result = [Desktop]::SetResolution($largestRunnerResolution.Width, $largestRunnerResolution.Height)
if ($result -ne 0) { Fail "setting the resolution to $largestRunnerResolution returned $result" }
$result = [Desktop]::SetResolution(1234, 567)
if ($result -ne 0) { Fail "PLANTED: setting the resolution to 1234x567 returned $result" }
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

foreach ($scale in '1', '1.25', '1.5', '2') {
    $percent = [int](100 * [double]$scale)
    Focus-Typist
    if ([Desktop]::GetForegroundWindow() -ne $form.Handle) { throw 'the typing form could not take the foreground' }
    $log = Join-Path $Out "background-$percent.log"
    $process = Start-Process $Screenshot -ArgumentList '--scale', $scale, "`"$Out\background-$percent.png`"" -NoNewWindow -PassThru -RedirectStandardError $log
    $null = $process.Handle
    $seen = Watch-ForegroundWhileTyping $process 60000
    if (-not $process.HasExited) { $process.Kill(); Fail "background ${percent}%: timed out"; continue }
    Note "background ${percent}%: exit $($process.ExitCode), $($seen.Samples) samples, foreground lost in $($seen.ForegroundLost), $($seen.ForegroundChanges) foreground changes, most visible windows $($seen.VisibleWindows), $($seen.Arrived) of $($seen.Sent) keys arrived"
    if ($process.ExitCode -ne 0) { Get-Content $log | ForEach-Object { Note "  $_" } }
    if ($process.ExitCode -ne 0 -or $seen.ForegroundLost -gt 0 -or $seen.ForegroundChanges -gt 0 -or $seen.VisibleWindows -gt 0 -or $seen.Arrived -ne $seen.Sent) { Fail "background ${percent}% failed or disturbed the desktop" }
}

$unscaledDpi = 96
$mostRoundingDifference = 1
$mostRoundedPixels = 16
$comparableScales = @(
    @{ Percent = 100; StepsAboveLowest = 0; GridWidth = 800; GridHeight = 624 }
    @{ Percent = 125; StepsAboveLowest = 0; GridWidth = 1040; GridHeight = 816 }
    @{ Percent = 125; StepsAboveLowest = 99; GridWidth = 1040; GridHeight = 816 }
    @{ Percent = 150; StepsAboveLowest = 2; GridWidth = 1200; GridHeight = 912 }
)
foreach ($scale in $comparableScales) {
    $percent = $scale.Percent
    try { Note "Set display scale to ${percent}%: $([Desktop]::SetScaleToStepsAboveLowest($scale.StepsAboveLowest))" }
    catch { Fail "setting the display scale to ${percent}%: $_"; continue }
    Start-Sleep 3
    Focus-Typist
    $process = Start-Process $App -PassThru
    $seen = Watch-ForegroundWhileTyping $process 5000
    Note "control, bbs-app.exe started normally: foreground lost in $($seen.ForegroundLost) of $($seen.Samples) samples, $($seen.ForegroundChanges) foreground changes, most visible windows $($seen.VisibleWindows)"
    if ($seen.ForegroundChanges -eq 0) { Fail 'the foreground watch missed a normal start' }
    $process.Refresh()
    $window = $process.MainWindowHandle
    if ($window -eq [IntPtr]::Zero) { Fail "bbs-app.exe has no window at ${percent}%"; continue }
    $form.Hide()
    [Desktop]::PinToCorner($window)
    Start-Sleep 2
    $onScreen = [Desktop]::CaptureClient($window)
    $onScreen.Save("$Out\desktop-$percent.png", [System.Drawing.Imaging.ImageFormat]::Png)
    $background = New-Object System.Drawing.Bitmap "$Out\background-$percent.png"
    if ($percent -eq 100) {
        $original = $background
        $background = New-Object System.Drawing.Bitmap $original.Width, $original.Height
        $graphics = [System.Drawing.Graphics]::FromImage($background)
        $graphics.Clear([System.Drawing.Color]::Black)
        $graphics.DrawImageUnscaled($original, 1, 0)
        $graphics.Dispose()
        Note 'PLANTED: the 100% background is shifted right by one pixel'
    }
    if ($percent -eq 150) {
        $env:PROBE_HEIGHT = "$($onScreen.Height)"
        & $Screenshot --scale 1.5 "$Out\probe-150.png"
        $probe = New-Object System.Drawing.Bitmap "$Out\probe-150.png"
        Note "PROBE: hidden window as tall as the one on screen: $([Desktop]::Compare($onScreen, $probe))"
    }
    $dpi = [Desktop]::GetDpiForWindow($window)
    $comparison = [Desktop]::Compare($onScreen, $background)
    Note "bbs-app.exe on screen at $dpi dpi against background ${percent}%: $comparison"
    if ($dpi -ne $unscaledDpi * $percent / 100) { Fail "bbs-app.exe is at $dpi dpi, not at ${percent}%" }
    if ($comparison.Compared.Width -lt $scale.GridWidth -or $comparison.Compared.Height -lt $scale.GridHeight) { Fail "the compared part at ${percent}% does not hold the whole grid" }
    if ($comparison.LitPixels -eq 0) { Fail "bbs-app.exe is all black on screen at ${percent}%" }
    if ($comparison.LargestChannelDifference -gt $mostRoundingDifference -or $comparison.DifferentPixels -gt $mostRoundedPixels) { Fail "the background screenshot at ${percent}% is not what bbs-app.exe shows" }
    $process.Kill()
    $process.WaitForExit()
    $form.Show()
}
Note "SKIPPED: 200% is not compared, its 1600x1224 grid does not fit the $largestRunnerResolution screen"
if ($failed) { throw 'a check failed; see the FAILED lines in evidence.txt' }
