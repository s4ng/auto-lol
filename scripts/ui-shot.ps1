# 실행 중인 auto-lol 창을 UI 자동화로 조작하고 캡처한다 (GUI 확인용).
#   -Tab    누를 탭 버튼 이름 (예: "픽·밴", "설정")
#   -Search 검색창에 넣을 텍스트
#   -Out    저장할 PNG 경로
# 예: powershell -File scripts/ui-shot.ps1 -Tab "픽·밴" -Search "ㄹㅂ" -Out $env:TEMP\shot.png
param([string]$Tab = "", [string]$Out = "shot.png", [string]$Search = "")
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public class W { [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint f);
 public struct RECT { public int L, T, R, B; } }
"@
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty, "auto-lol")
$win = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
if (-not $win) { "창 없음"; exit 1 }
$h = [IntPtr]$win.Current.NativeWindowHandle
if ($Tab) {
  $bc = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty, $Tab)
  $btn = $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $bc)
  if ($btn) { $btn.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Start-Sleep -Milliseconds 800 } else { "탭 버튼 못 찾음: $Tab" }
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
