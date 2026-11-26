# 还原：删掉守护进程，把灯光控制交回 ASUS LightingService
#
# 需要管理员权限。

$ErrorActionPreference = 'Stop'

if (-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
        ).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw '这个脚本需要管理员权限运行。'
}

Write-Host '停止 aura-rs 守护进程 ...'
schtasks /Delete /TN 'aura-rs' /F 2>$null | Out-Null
Get-Process aura-rs -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 1

Write-Host '恢复 LightingService ...'
Set-Service LightingService -StartupType Automatic
Start-Service LightingService
Start-Sleep -Seconds 5

Get-Service LightingService | Select-Object Name, Status, StartType | Format-Table -AutoSize
Write-Host '已还原。灯光重新由 ASUS 服务管理，其 profile 会在启动时重新应用。'