param(
  [string]$Exe = "C:\Users\Administrator\creator-os-work\W8-02-evidence\bundle\creator-desktop.exe",
  [string]$OutDir = "C:\Users\Administrator\creator-os-work\W8-02-evidence"
)

Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName WindowsBase
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public class Win32 {
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdcBlt, uint nFlags);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
}
"@

if (-not (Test-Path $OutDir)) { New-Item -ItemType Directory -Path $OutDir | Out-Null }
$ErrorActionPreference = "Stop"

function Get-Window {
  $proc = Get-Process -Name "creator-desktop" -ErrorAction SilentlyContinue | Select-Object -First 1
  if (-not $proc) { return $null }
  $root = [System.Windows.Automation.AutomationElement]::RootElement
  $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ProcessIdProperty, $proc.Id)
  $win = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
  return [pscustomobject]@{ Proc = $proc; Win = $win }
}

function Find-ByName($win, $name, $controlType) {
  $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $name)
  $typeCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, $controlType)
  $and = New-Object System.Windows.Automation.AndCondition($cond, $typeCond)
  return $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $and)
}

function Invoke-El($el) {
  if ($null -eq $el) { return $false }
  try {
    $pat = $el.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
    $pat.Invoke(); return $true
  } catch {
    try {
      $lp = $el.GetCurrentPattern([System.Windows.Automation.LegacyIAccessiblePattern]::Pattern)
      $lp.DoDefaultAction(); return $true
    } catch { return $false }
  }
}

function Dump-Tree($win, $file) {
  $lines = New-Object System.Collections.Generic.List[string]
  $walker = [System.Windows.Automation.TreeWalker]::ControlViewWalker
  function Walk($el, $depth) {
    if ($null -eq $el) { return }
    try {
      $ct = $el.GetCurrentPropertyValue([System.Windows.Automation.AutomationElement]::ControlTypeProperty).ProgrammaticName
      $rect = $el.Current.BoundingRectangle
      $lines.Add(("{0}{1} | Name='{2}' | AutomationId='{3}' | Class='{4}' | Rect={5},{6},{7},{8} | Offscreen={9}" -f `
        ("  " * $depth), $ct, $el.Current.Name, $el.Current.AutomationId, $el.Current.ClassName, `
        [int]$rect.X, [int]$rect.Y, [int]$rect.Width, [int]$rect.Height, $el.Current.IsOffscreen))
    } catch { $lines.Add(("  " * $depth) + "<read error>") }
    $child = $walker.GetFirstChild($el)
    while ($null -ne $child) { Walk $child ($depth + 1); $child = $walker.GetNextSibling($child) }
  }
  Walk $win 0
  $lines | Set-Content -Encoding utf8 $file
  Write-Output ("elements: " + $lines.Count + " -> " + $file)
}

function Shot($file) {
  $proc = Get-Process -Name "creator-desktop" -ErrorAction SilentlyContinue | Select-Object -First 1
  $hwnd = $proc.MainWindowHandle
  $rect = New-Object Win32+RECT
  [Win32]::GetWindowRect($hwnd, [ref]$rect) | Out-Null
  $w = $rect.Right - $rect.Left; $h = $rect.Bottom - $rect.Top
  $bmp = New-Object System.Drawing.Bitmap($w, $h)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $hdc = $g.GetHdc()
  try { $ok = [Win32]::PrintWindow($hwnd, $hdc, 2); Write-Output ("PrintWindow=" + $ok) } finally { $g.ReleaseHdc($hdc); $g.Dispose() }
  $bmp.Save($file, [System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
  Write-Output ("saved: " + $file)
}

# 1. launch
Write-Output "launching $Exe"
Start-Process -FilePath $Exe
$hit = $null
for ($i = 0; $i -lt 30; $i++) {
  Start-Sleep -Seconds 1
  $hit = Get-Window
  if ($hit -and $hit.Win) { break }
}
if (-not $hit -or -not $hit.Win) { Write-Error "main window not found"; exit 1 }
$proc = $hit.Proc
Start-Sleep -Seconds 4

# runtime facts
$rect = $hit.Win.Current.BoundingRectangle
$facts = @(
  ("pid=" + $proc.Id),
  ("threads=" + $proc.Threads.Count),
  ("workingSetMB=" + [math]::Round($proc.WorkingSet64 / 1MB, 1)),
  ("title=" + $proc.MainWindowTitle),
  ("hwnd=" + $proc.MainWindowHandle),
  ("rect=" + [int]$rect.X + "," + [int]$rect.Y + " " + [int]$rect.Width + "x" + [int]$rect.Height),
  ("startedAt=" + (Get-Date -Format "yyyy-MM-dd HH:mm:ss"))
)
$facts | Set-Content -Encoding utf8 (Join-Path $OutDir "runtime-facts.txt")
$facts | ForEach-Object { Write-Output $_ }

Dump-Tree $hit.Win (Join-Path $OutDir "ax-initial.txt")
Shot (Join-Path $OutDir "window-initial.png")

# 2. app_ping
$btn = Find-ByName $hit.Win "测试连接" ([System.Windows.Automation.ControlType]::Button)
if ($btn) {
  Write-Output "invoke app_ping button"
  Invoke-El $btn | Out-Null
  Start-Sleep -Seconds 2
  $hit = Get-Window
  Dump-Tree $hit.Win (Join-Path $OutDir "ax-after-ping.txt")
  Shot (Join-Path $OutDir "window-after-ping.png")
  $res = Find-ByName $hit.Win "" ([System.Windows.Automation.ControlType]::Text)
  $pingText = ($hit.Win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) |
    Where-Object { $_.Current.Name -match "pong|返回|未测试|错误" } | ForEach-Object { $_.Current.Name }) -join " | "
  Write-Output ("ping result: " + $pingText)
  $pingText | Set-Content -Encoding utf8 (Join-Path $OutDir "app-ping-result.txt")
} else {
  Write-Output "app_ping button not found"
}

# 3. navigate pages
$pages = @(
  @{ Key = "项目"; Name = "内容项目" },
  @{ Key = "选题"; Name = "选题中心" },
  @{ Key = "素材"; Name = "素材中心" },
  @{ Key = "研究"; Name = "研究中心" },
  @{ Key = "脚本分镜"; Name = "脚本与分镜" },
  @{ Key = "AI工作台"; Name = "AI 工作台" },
  @{ Key = "系统管理"; Name = "系统管理" }
)
foreach ($p in $pages) {
  $hit = Get-Window
  $link = Find-ByName $hit.Win $p.Name ([System.Windows.Automation.ControlType]::Hyperlink)
  if ($link) {
    Invoke-El $link | Out-Null
    Start-Sleep -Seconds 2
    Shot (Join-Path $OutDir ("page-" + $p.Key + ".png"))
    Write-Output ("navigated: " + $p.Name)
  } else {
    Write-Output ("nav link not found: " + $p.Name)
  }
}

# 4. health page under system management
$hit = Get-Window
$health = Find-ByName $hit.Win "系统健康" ([System.Windows.Automation.ControlType]::Hyperlink)
if ($health) {
  Invoke-El $health | Out-Null
  Start-Sleep -Seconds 2
  Dump-Tree (Get-Window).Win (Join-Path $OutDir "ax-health.txt")
  Shot (Join-Path $OutDir "page-系统健康.png")
  $healthText = ((Get-Window).Win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) |
    Where-Object { $_.Current.Name -match "健康|未启用|未接入|disabled|migration|206" } | ForEach-Object { $_.Current.Name }) -join " | "
  $healthText | Set-Content -Encoding utf8 (Join-Path $OutDir "health-facts.txt")
  Write-Output ("health: " + $healthText)
}

# 5. close
$proc.CloseMainWindow() | Out-Null
Start-Sleep -Seconds 2
if (-not $proc.HasExited) { $proc.Kill() }
Write-Output "done"
