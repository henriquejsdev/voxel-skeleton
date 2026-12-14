# Task 3 smoke driver: launch exe (own pid only), optional env/cwd/steps, PrintWindow shots.
param(
  [Parameter(Mandatory=$true)][string]$Exe,
  [string]$Cwd = "",
  [string]$WorldsDir = "",
  [string]$WorldSlug = "",
  [Parameter(Mandatory=$true)][string]$ShotDir,
  [Parameter(Mandatory=$true)][string]$Steps,  # semicolon list: wait:N | shot:name.png | clickrel:x,y | hoverrel:x,y | key:NAME | moveWin
  [int]$WaitResponsiveSec = 40
)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class Win32 {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetActiveWindow();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, IntPtr pid);
  [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool attach);
  [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
  [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  [StructLayout(LayoutKind.Sequential)] public struct MOUSEINPUT { public int dx, dy; public uint mouseData, dwFlags, time; public UIntPtr dwExtraInfo; }
  [StructLayout(LayoutKind.Sequential)] public struct INP_UNION { public MOUSEINPUT mi; }
  [StructLayout(LayoutKind.Sequential)] public struct INPUT { public uint type; public INP_UNION U; }
  [DllImport("user32.dll", SetLastError=true)] public static extern uint SendInput(uint n, INPUT[] inp, int size);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int idx);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint data, UIntPtr extra);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern IntPtr SetFocus(IntPtr h);
}
"@
$LDOWN=0x0002; $LUP=0x0004; $KEYUP=0x0002
$vkMap = @{ Escape=0x1B; Enter=0x0D; Space=0x20; Tab=0x09; E=0x45; W=0x57; A=0x41; S=0x53; D=0x44; F=0x46 }

New-Item -ItemType Directory -Force -Path $ShotDir | Out-Null
$savedWorlds = $env:VOXEL_WORLDS_DIR; $savedWorld = $env:VOXEL_WORLD
if ($WorldsDir) { $env:VOXEL_WORLDS_DIR = $WorldsDir } else { Remove-Item Env:VOXEL_WORLDS_DIR -ErrorAction SilentlyContinue }
if ($WorldSlug) { $env:VOXEL_WORLD = $WorldSlug } else { Remove-Item Env:VOXEL_WORLD -ErrorAction SilentlyContinue }
$psiCwd = if ($Cwd) { $Cwd } else { Split-Path $Exe }
$p = Start-Process -FilePath $Exe -WorkingDirectory $psiCwd -PassThru
Write-Output "STARTED pid=$($p.Id) exe=$Exe cwd=$psiCwd worlds=$env:VOXEL_WORLDS_DIR world=$env:VOXEL_WORLD"
try {
  $deadline = (Get-Date).AddSeconds($WaitResponsiveSec)
  $hwnd = [IntPtr]::Zero
  while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 500
    $p.Refresh()
    if ($p.HasExited) { Write-Output "EXITED_EARLY code=$($p.ExitCode)"; break }
    if ($p.MainWindowHandle -ne [IntPtr]::Zero) { $hwnd = $p.MainWindowHandle; if ($p.Responding) { break } }
  }
  Write-Output "HWND=$hwnd responding=$($p.Responding) exited=$($p.HasExited)"
  if ($hwnd -eq [IntPtr]::Zero) { throw "no window" }
  [void][Win32]::ShowWindow($hwnd, 9)  # SW_RESTORE
  [void][Win32]::SetWindowPos($hwnd, [IntPtr]::Zero, 40, 8, 1280, 740, 0x0040)  # SWP_SHOWWINDOW (fit 1366x768 screen)
  Start-Sleep -Milliseconds 800
  [Win32]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80; [Win32]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
  [void][Win32]::SetForegroundWindow($hwnd)
  [void][Win32]::SetFocus($hwnd)
  Start-Sleep -Milliseconds 500

  function Get-Rect {
    $r = New-Object Win32+RECT
    [void][Win32]::GetWindowRect($hwnd, [ref]$r)
    return $r
  }
  function Do-Shot([string]$name) {
    $r = Get-Rect
    $w = $r.Right - $r.Left; $h = $r.Bottom - $r.Top
    $bmp = New-Object System.Drawing.Bitmap($w, $h)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $hdc = $g.GetHdc()
    $ok = [Win32]::PrintWindow($hwnd, $hdc, 2)
    $g.ReleaseHdc($hdc); $g.Dispose()
    if (-not $ok) {
      $g2 = [System.Drawing.Graphics]::FromImage($bmp)
      $g2.CopyFromScreen($r.Left, $r.Top, 0, 0, (New-Object System.Drawing.Size($w,$h)))
      $g2.Dispose(); Write-Output "SHOT_FALLBACK_COPYFROMscreen $name"
    }
    $path = Join-Path $ShotDir $name
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    Write-Output "SHOT $path ${w}x${h} printwindow_ok=$ok"
  }
  function Move-Rel([double]$fx, [double]$fy) {
    $r = Get-Rect
    $x = [int]($r.Left + $fx * ($r.Right - $r.Left)); $y = [int]($r.Top + $fy * ($r.Bottom - $r.Top))
    $sw = [Win32]::GetSystemMetrics(0); $sh = [int][Win32]::GetSystemMetrics(1)
    $sent = 0
    [void][Win32]::SetCursorPos($x, $y)
    Start-Sleep -Milliseconds 250
    $pt = New-Object Win32+POINT; [void][Win32]::GetCursorPos([ref]$pt)
    Write-Output "HOVER rel=$fx,$fy abs=$x,$y sent=$sent screen=${sw}x${sh} cursor=$($pt.X),$($pt.Y) rect=$($r.Left),$($r.Top),$($r.Right),$($r.Bottom)"
  }
  function Focus-Win {
    $fg0 = [Win32]::GetForegroundWindow()
    $myTid = [Win32]::GetCurrentThreadId()
    $fgTid = [Win32]::GetWindowThreadProcessId($fg0, [IntPtr]::Zero)
    $attached = $false
    if ($fgTid -ne 0 -and $fgTid -ne $myTid) { $attached = [Win32]::AttachThreadInput($myTid, $fgTid, $true) }
    [void][Win32]::BringWindowToTop($hwnd)
    [void][Win32]::SetForegroundWindow($hwnd); [void][Win32]::SetFocus($hwnd)
    if ($attached) { [void][Win32]::AttachThreadInput($myTid, $fgTid, $false) }
    Start-Sleep -Milliseconds 250
    Write-Output "FOCUS fg=$([Win32]::GetForegroundWindow()) want=$hwnd active=$([Win32]::GetActiveWindow()) visible=$([Win32]::IsWindowVisible($hwnd)) attached=$attached"
  }
  function Click-Rel([double]$fx, [double]$fy) {
    Focus-Win
    Move-Rel $fx $fy
    [Win32]::mouse_event($LDOWN, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 120
    [Win32]::mouse_event($LUP, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 300
    Write-Output "CLICK rel=$fx,$fy"
  }
  function Pm-Point([double]$fx, [double]$fy, [double]$scale) {
    $r = Get-Rect
    $cr = New-Object Win32+RECT; [void][Win32]::GetClientRect($hwnd, [ref]$cr)
    $org = New-Object Win32+POINT; $org.X = 0; $org.Y = 0; [void][Win32]::ClientToScreen($hwnd, [ref]$org)
    $sx = $r.Left + $fx * ($r.Right - $r.Left); $sy = $r.Top + $fy * ($r.Bottom - $r.Top)
    $cx = [int](($sx - $org.X) * $scale); $cy = [int](($sy - $org.Y) * $scale)
    $lp = [IntPtr](($cy -shl 16) -bor ($cx -band 0xFFFF))
    Write-Host "PM-POINT rel=$fx,$fy scale=$scale client=$cx,$cy org=$($org.X),$($org.Y) clientrect=$($cr.Right)x$($cr.Bottom) rect=$($r.Left),$($r.Top),$($r.Right),$($r.Bottom)"
    return $lp
  }
  function Pm-Hover([double]$fx, [double]$fy, [double]$scale) {
    $lp = Pm-Point $fx $fy $scale
    [void][Win32]::PostMessage($hwnd, 0x0200, [IntPtr]::Zero, $lp)
    Start-Sleep -Milliseconds 400
    Write-Output "PM-HOVER rel=$fx,$fy scale=$scale"
  }
  function Pm-Click([double]$fx, [double]$fy, [double]$scale) {
    $lp = Pm-Point $fx $fy $scale
    [void][Win32]::PostMessage($hwnd, 0x0200, [IntPtr]::Zero, $lp); Start-Sleep -Milliseconds 200
    [void][Win32]::PostMessage($hwnd, 0x0201, [IntPtr]1, $lp); Start-Sleep -Milliseconds 150
    [void][Win32]::PostMessage($hwnd, 0x0202, [IntPtr]::Zero, $lp); Start-Sleep -Milliseconds 400
    Write-Output "PM-CLICK rel=$fx,$fy scale=$scale"
  }
  function Press-Key([string]$name) {
    $vk = $vkMap[$name]; if (-not $vk) { throw "unknown key $name" }
    [Win32]::keybd_event([byte]$vk, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 120
    [Win32]::keybd_event([byte]$vk, 0, $KEYUP, [UIntPtr]::Zero); Start-Sleep -Milliseconds 300
    Write-Output "KEY $name vk=$vk"
  }

  foreach ($step in ($Steps -split ';')) {
    if (-not $step) { continue }
    $parts = $step -split ':', 2
    switch ($parts[0]) {
      'wait'    { Start-Sleep -Seconds ([double]$parts[1]); Write-Output "WAIT $($parts[1])" }
      'shot'    { Do-Shot $parts[1] }
      'hoverrel'{ $xy = $parts[1] -split ','; Move-Rel ([double]$xy[0]) ([double]$xy[1]) }
      'clickrel'{ $xy = $parts[1] -split ','; Click-Rel ([double]$xy[0]) ([double]$xy[1]) }
      'pmhoverrel' { $xy = $parts[1] -split ','; $sc = 1.0; if ($xy.Count -gt 2) { $sc = [double]$xy[2] }; Pm-Hover ([double]$xy[0]) ([double]$xy[1]) $sc }
      'pmclickrel' { $xy = $parts[1] -split ','; $sc = 1.0; if ($xy.Count -gt 2) { $sc = [double]$xy[2] }; Pm-Click ([double]$xy[0]) ([double]$xy[1]) $sc }
      'pmkey'   { $vk = $vkMap[$parts[1]]; [void][Win32]::PostMessage($hwnd, 0x0100, [IntPtr]$vk, [IntPtr]::Zero); Start-Sleep -Milliseconds 150; [void][Win32]::PostMessage($hwnd, 0x0101, [IntPtr]$vk, [IntPtr]::Zero); Start-Sleep -Milliseconds 400; Write-Output "PM-KEY $($parts[1]) vk=$vk" }
      'key'     { Press-Key $parts[1] }
      'fg'      { Focus-Win }
      default   { Write-Output "UNKNOWN_STEP $step" }
    }
    $p.Refresh(); Write-Output "STATE exited=$($p.HasExited) responding=$($p.Responding)"
    if ($p.HasExited) { break }
  }
} finally {
  if ($p -and -not $p.HasExited) {
    [void]$p.CloseMainWindow()
    if (-not $p.WaitForExit(8000)) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; $p.WaitForExit(5000) | Out-Null }
  }
  $p.Refresh()
  Write-Output "STOPPED pid=$($p.Id) exited=$($p.HasExited)"
  $env:VOXEL_WORLDS_DIR = $savedWorlds; $env:VOXEL_WORLD = $savedWorld
}
