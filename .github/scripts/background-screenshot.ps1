# Evidence for V-01 and V-02 on a throwaway Windows desktop (the CI runner).
# It changes the display resolution and scale and sends keystrokes, so do not run it on your own PC.
# ASCII only: Windows PowerShell reads files without a BOM as ANSI.
param(
    [Parameter(Mandatory)] [string] $Screenshot,
    [Parameter(Mandatory)] [string] $App,
    [Parameter(Mandatory)] [string] $Out
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;

public static class Desktop {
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

    // Windows queues every foreground change for this thread, so none falls between two samples.
    public static bool CountForegroundChanges() {
        return SetWinEventHook(3, 3, IntPtr.Zero, OnForeground, 0, 0, 0) != IntPtr.Zero;
    }

    public static void UsePhysicalPixels() { SetThreadDpiAwarenessContext(new IntPtr(-4)); }

    // DEVMODEW: dmSize at 68, dmFields at 72, dmPelsWidth at 172, dmPelsHeight at 176.
    public static int SetResolution(int width, int height) {
        byte[] mode = new byte[220];
        BitConverter.GetBytes((ushort)220).CopyTo(mode, 68);
        if (!EnumDisplaySettingsW(null, -1, mode)) return -100;
        BitConverter.GetBytes(0x180000).CopyTo(mode, 72);
        BitConverter.GetBytes(width).CopyTo(mode, 172);
        BitConverter.GetBytes(height).CopyTo(mode, 176);
        return ChangeDisplaySettingsW(mode, 0);
    }

    // Device info types -3 (get) and -4 (set) are what the Settings app uses for the scale slider.
    // Step 0 is 100%, 1 is 125%, 2 is 150%.
    public static string SetScaleStep(int step) {
        uint paths, modes;
        int result = GetDisplayConfigBufferSizes(2, out paths, out modes);
        if (result != 0) return "GetDisplayConfigBufferSizes " + result;
        byte[] path = new byte[paths * 72], mode = new byte[modes * 64];
        result = QueryDisplayConfig(2, ref paths, path, ref modes, mode, IntPtr.Zero);
        if (result != 0) return "QueryDisplayConfig " + result;
        int low = BitConverter.ToInt32(path, 0), high = BitConverter.ToInt32(path, 4), id = BitConverter.ToInt32(path, 8);
        int[] get = { -3, 32, low, high, id, 0, 0, 0 };
        result = DisplayConfigGetDeviceInfo(get);
        if (result != 0) return "DisplayConfigGetDeviceInfo " + result;
        int[] set = { -4, 24, low, high, id, get[5] + step };
        result = DisplayConfigSetDeviceInfo(set);
        return "min " + get[5] + " current " + get[6] + " max " + get[7] + ", set result " + result;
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

    public static void PinToCorner(IntPtr window) { SetWindowPos(window, new IntPtr(-1), 0, 0, 0, 0, 0x0001 | 0x0010); }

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

    public static string Compare(Bitmap left, Bitmap right) {
        Size common = new Size(Math.Min(left.Width, right.Width), Math.Min(left.Height, right.Height));
        byte[] a = Pixels(Middle(left, common)), b = Pixels(Middle(right, common));
        int different = 0, largest = 0, lit = 0;
        for (int i = 0; i < a.Length; i += 4) {
            int most = 0;
            for (int channel = 0; channel < 3; channel++) most = Math.Max(most, Math.Abs(a[i + channel] - b[i + channel]));
            if (most > 0) different++;
            if (a[i] + a[i + 1] + a[i + 2] > 0) lit++;
            largest = Math.Max(largest, most);
        }
        return "sizes " + left.Size + " and " + right.Size + ", middle " + common + ": " + different + " of " + a.Length / 4 + " pixels differ, largest channel difference " + largest + ", " + lit + " pixels are not black";
    }
}
'@
[Desktop]::UsePhysicalPixels()
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$Screenshot = (Resolve-Path $Screenshot).Path
$App = (Resolve-Path $App).Path
$evidence = Join-Path $Out 'evidence.txt'
function Note([string] $line) { Write-Host $line; Add-Content -Encoding UTF8 $evidence $line }

Note "Windows $([Environment]::OSVersion.Version), GPU: $((Get-CimInstance Win32_VideoController).Name -join ', ')"
Note "Set resolution to 1920x1080, the largest the runner has: result $([Desktop]::SetResolution(1920, 1080)) (0 is success)"
Start-Sleep 2
Note "Screen is $([System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Size)"

$form = New-Object System.Windows.Forms.Form -Property @{ Text = 'person at work'; Left = 1200; Top = 600; StartPosition = 'Manual' }
$typed = New-Object System.Windows.Forms.TextBox -Property @{ Multiline = $true; Dock = 'Fill' }
$form.Controls.Add($typed)
$form.Show()
if (-not [Desktop]::CountForegroundChanges()) { throw 'could not watch foreground changes' }

function Focus-Typist {
    $form.TopMost = $true
    $form.Activate()
    [Desktop]::SetForegroundWindow($form.Handle) | Out-Null
    $typed.Focus() | Out-Null
    [System.Windows.Forms.Application]::DoEvents()
    $typed.Clear()
    [Desktop]::ForegroundChanges = 0
}

# Types into the form for as long as the process runs and watches who has the foreground.
function Watch-WhileTyping([System.Diagnostics.Process] $process, [int] $milliseconds) {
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

$failed = $false
foreach ($scale in '1', '1.25', '1.5', '2') {
    $percent = [int](100 * [double]$scale)
    Focus-Typist
    if ([Desktop]::GetForegroundWindow() -ne $form.Handle) { throw 'the typing form could not take the foreground' }
    $log = Join-Path $Out "background-$percent.log"
    $process = Start-Process $Screenshot -ArgumentList '--scale', $scale, "`"$Out\background-$percent.png`"" -NoNewWindow -PassThru -RedirectStandardError $log
    $null = $process.Handle
    $seen = Watch-WhileTyping $process 60000
    if (-not $process.HasExited) { $process.Kill(); Note "background ${percent}%: timed out"; $failed = $true; continue }
    Note "background ${percent}%: exit $($process.ExitCode), $($seen.Samples) samples, foreground lost in $($seen.ForegroundLost), $($seen.ForegroundChanges) foreground changes, most visible windows $($seen.VisibleWindows), $($seen.Arrived) of $($seen.Sent) keys arrived"
    if ($process.ExitCode -ne 0) { Get-Content $log | ForEach-Object { Note "  $_" } }
    if ($process.ExitCode -ne 0 -or $seen.ForegroundLost -gt 0 -or $seen.ForegroundChanges -gt 0 -or $seen.VisibleWindows -gt 0 -or $seen.Arrived -ne $seen.Sent) { $failed = $true }
}

# The 150% window is taller than the screen, so Windows shortens it; the grid in its middle still fits.
# At 200% the grid itself does not fit.
foreach ($step in 0, 1, 2) {
    $percent = 100 + 25 * $step
    Note "Set display scale to ${percent}%: $([Desktop]::SetScaleStep($step))"
    Start-Sleep 3
    Focus-Typist
    $process = Start-Process $App -PassThru
    $seen = Watch-WhileTyping $process 5000
    Note "control, bbs-app.exe started normally: foreground lost in $($seen.ForegroundLost) of $($seen.Samples) samples, $($seen.ForegroundChanges) foreground changes, most visible windows $($seen.VisibleWindows)"
    if ($seen.ForegroundChanges -eq 0) { Note 'the foreground watch missed a normal start'; $failed = $true }
    $process.Refresh()
    $window = $process.MainWindowHandle
    if ($window -eq [IntPtr]::Zero) { Note "bbs-app.exe has no window at ${percent}%"; $failed = $true; continue }
    $form.Hide()
    [Desktop]::PinToCorner($window)
    Start-Sleep 2
    $desktop = [Desktop]::CaptureClient($window)
    $desktop.Save("$Out\desktop-$percent.png", [System.Drawing.Imaging.ImageFormat]::Png)
    $background = New-Object System.Drawing.Bitmap "$Out\background-$percent.png"
    Note "bbs-app.exe on screen at $([Desktop]::GetDpiForWindow($window)) dpi against background ${percent}%: $([Desktop]::Compare($desktop, $background))"
    $process.Kill()
    $process.WaitForExit()
    $form.Show()
}
if ($failed) { throw 'a background screenshot failed or disturbed the desktop; see evidence.txt' }
