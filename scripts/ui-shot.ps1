# 실행 중인 auto-lol 창을 UI 자동화로 조작하고 캡처한다 (GUI 확인용).
#   -Tab    누를 탭 버튼 이름 (예: "픽·밴", "설정")
#   -Search 검색창에 넣을 텍스트
#   -Click  탭을 누르기 전에 누를 버튼/스위치 이름 (쉼표로 여러 개, 예: "자동 밴")
#   -Out    저장할 PNG 경로
# 예: powershell -File scripts/ui-shot.ps1 -Tab "픽·밴" -Search "ㄹㅂ" -Out $env:TEMP\shot.png
param([string]$Tab = "", [string]$Out = "shot.png", [string]$Search = "", [string]$Click = "")
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public class W { [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint f);
 public struct RECT { public int L, T, R, B; } }
"@
$root = [System.Windows.Automation.AutomationElement]::RootElement
$win = $null
foreach ($title in @("Auto LoL", "auto-lol")) {
  $cond = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty, $title)
  $win = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
  if ($win) { break }
}
if (-not $win) { "창 없음"; exit 1 }
$h = [IntPtr]$win.Current.NativeWindowHandle
# 이름이 같은 요소 중 누를 수 있는 것(Invoke 또는 Toggle 패턴)을 누른다.
function Invoke-ByName($name) {
  $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty, $name)
  foreach ($e in $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, $c)) {
    $p = $null
    if ($e.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$p)) { $p.Invoke(); return $true }
    if ($e.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$p)) { $p.Toggle(); return $true }
    if ($e.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$p)) { $p.Select(); return $true }
  }
  return $false
}
foreach ($name in ($Click -split ",") | Where-Object { $_ }) {
  if (Invoke-ByName $name.Trim()) { Start-Sleep -Milliseconds 600 } else { "누를 요소 못 찾음: $name" }
}
if ($Tab) {
  if (Invoke-ByName $Tab) { Start-Sleep -Milliseconds 800 } else { "탭 버튼 못 찾음: $Tab" }
}
if ($Search) {
  $ec = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Edit)
  $edit = $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $ec)
  if ($edit) { $edit.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($Search); Start-Sleep -Milliseconds 1500 } else { "검색창 못 찾음" }
}
Start-Sleep -Milliseconds 1500
$r = New-Object W+RECT; [W]::GetWindowRect($h, [ref]$r) | Out-Null
$bmp = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T)
$g = [System.Drawing.Graphics]::FromImage($bmp); $hdc = $g.GetHdc()
[W]::PrintWindow($h, $hdc, 2) | Out-Null
$g.ReleaseHdc($hdc); $bmp.Save($Out); "saved $Out"
