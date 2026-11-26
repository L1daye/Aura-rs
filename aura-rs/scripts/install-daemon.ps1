# 让 aura-rs 接管灯光：开机自启的守护进程取代 LightingService
#
# 需要管理员权限。可随时用 uninstall-daemon.ps1 还原。

$ErrorActionPreference = 'Stop'

$exe = Join-Path $PSScriptRoot '..\target\release\aura-rs.exe'
$exe = (Resolve-Path $exe).Path

if (-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
        ).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw '这个脚本需要管理员权限运行。'
}
if (-not (Test-Path $exe)) {
    throw "找不到 $exe，先跑 cargo build --release"
}

Write-Host "可执行文件: $exe"

# 1) 停用并禁用厂商服务（它只服务这一个控制器，本机没有别的 Aura 设备）
Write-Host '停用 LightingService ...'
Stop-Service LightingService -Force -ErrorAction SilentlyContinue
Get-Process Aac3572MbHal_x86, Aac3572MbHal_x64 -ErrorAction SilentlyContinue | Stop-Process -Force
Set-Service LightingService -StartupType Disabled

# 2) 注册登录自启任务
Write-Host '注册登录自启任务 aura-rs ...'
schtasks /Delete /TN 'aura-rs' /F 2>$null | Out-Null
$action = "`"$exe`" daemon"
schtasks /Create /TN 'aura-rs' /TR $action /SC ONLOGON /RL HIGHEST /F | Out-Null
if ($LASTEXITCODE -ne 0) { throw '创建计划任务失败' }

# 3) 立刻启动一份，不用等重新登录
Get-Process aura-rs -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Process -FilePath $exe -ArgumentList 'daemon' -WindowStyle Hidden

Write-Host ''
Write-Host '完成。当前动画:' -NoNewline
& $exe anim
Write-Host '切换动画（立即生效，无需重启）:'
Write-Host "  & '$exe' anim bounce"
Write-Host "  & '$exe' anim collide --color ff3300"
Write-Host '还原厂商服务: .\uninstall-daemon.ps1'