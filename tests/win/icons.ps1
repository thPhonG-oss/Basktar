# Icons appear, a missing app is reported once and does not disturb the others, and the cache makes the second start fast.
. "$PSScriptRoot\common.ps1" @args
$pins = @"
hide_windows_taskbar = false
pinned = [
  { name = "File Explorer", path = 'C:\Windows\explorer.exe' },
  { name = "Terminal", path = 'shell:AppsFolder\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App' },
  { name = "Gone", path = 'C:\nowhere\gone.exe' },
  { name = "Notepad", path = 'shell:AppsFolder\Microsoft.WindowsNotepad_8wekyb3d8bbwe!App' },
  { name = "Settings", path = 'shell:AppsFolder\windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel' },
]
"@
function Get-Ms($What) { [int]((Get-Log) -match "$What=(\d+)" -replace ".*$What=(\d+).*", '$1' | Select-Object -Last 1) }
try {
  Set-Config $pins
  $p = Start-Frame
  Check 'all keys are dressed' (Wait-Until { (Get-Log) -match 'icons_ms' } 8000) "first start $(Get-Ms 'icons_ms') ms"
  Check 'the missing app is named once' (@((Get-Log) -match 'no icon for .*gone.exe').Count -eq 1)
  Check 'the four pinned icons are cached' (@(Get-ChildItem "$env:FRAME_HOME\icons\*.bgra").Count -ge 4)
  Stop-Frame; [void]$p.WaitForExit(3000)
  Remove-Item "$env:FRAME_HOME\frame.log"
  Set-Config ($pins -replace '.*gone.exe.*\r?\n', '')
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'icons_ms' } 8000)
  $after = (Get-Ms 'icons_ms') - (Get-Ms 'visible_ms')
  Check 'cached icons follow the bar at once' ($after -le 100) "$after ms after the bar"
  Stop-Frame; [void]$p.WaitForExit(3000)
} finally { Complete-Test }
