# UltraMode - reversible Windows "ultra performance" mode.
#
#   ultramode.ps1 -Activate   apply the tweaks and save the previous state
#   ultramode.ps1 -Restore    undo everything from the saved state
#
# Environment switches (used by the end-to-end tests, never needed in normal use):
#   ULTRAMODE_DATA    folder for the state file (default: %ProgramData%\UltraDesempenho)
#   ULTRAMODE_DRYRUN  simulate: no admin needed, nothing on the system is touched
#   ULTRAMODE_FAIL    activate | restore | activate-once | restore-once -> inject a failure
#
# Exit codes: 0 ok, 1 failure, 2 bad usage.

param([switch]$Activate, [switch]$Restore)

$ErrorActionPreference = 'SilentlyContinue'

# ---------------------------------------------------------------------------------------------
# Configuration
# ---------------------------------------------------------------------------------------------

$DryRun    = [bool]$env:ULTRAMODE_DRYRUN
$DataDir   = if ($env:ULTRAMODE_DATA) { $env:ULTRAMODE_DATA } else { Join-Path $env:ProgramData 'UltraDesempenho' }
$StateFile = Join-Path $DataDir 'estado.json'

# Non-essential services stopped while the mode is on. A trailing * matches per-user service instances.
$Services = @(
  'SysMain', 'WSearch', 'DiagTrack', 'dmwappushservice', 'MapsBroker', 'Fax', 'RetailDemo',
  'WMPNetworkSvc', 'XblAuthManager', 'XblGameSave', 'XboxNetApiSvc', 'XboxGipSvc',
  'wuauserv', 'UsoSvc', 'DoSvc', 'BITS', 'lfsvc', 'PhoneSvc', 'WalletService',
  'TabletInputService', 'WerSvc', 'Spooler',
  'DPS', 'WdiServiceHost', 'WdiSystemHost', 'PcaSvc', 'TrkWks', 'StiSvc', 'SSDPSRV', 'upnphost', 'lltdsvc',
  'CDPSvc', 'CDPUserSvc_*', 'OneSyncSvc_*', 'PimIndexMaintenanceSvc_*', 'UnistoreSvc_*', 'UserDataSvc_*',
  'BcastDVRUserService_*'
)

# Background apps that get closed (they are not relaunched on restore).
$BackgroundApps = @(
  'OneDrive', 'Teams', 'ms-teams', 'Widgets', 'PhoneExperienceHost', 'YourPhone', 'Skype',
  'GameBar', 'GameBarFTServer', 'Cortana', 'MicrosoftEdgeUpdate',
  'GoogleCrashHandler', 'GoogleCrashHandler64', 'OneDriveStandaloneUpdater'
)

# Per-user registry values changed by the mode; the original value is saved so it can be put back.
$RegistryTweaks = @(
  @{ Path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'; Name = 'EnableTransparency'; Value = 0 },
  @{ Path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects'; Name = 'VisualFXSetting'; Value = 2 },
  @{ Path = 'HKCU:\Control Panel\Desktop\WindowMetrics'; Name = 'MinAnimate'; Value = '0'; Type = 'String' },
  @{ Path = 'HKCU:\System\GameConfigStore'; Name = 'GameDVR_Enabled'; Value = 0 },
  @{ Path = 'HKCU:\Software\Microsoft\GameBar'; Name = 'AutoGameModeEnabled'; Value = 1 },
  @{ Path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications'; Name = 'GlobalUserDisabled'; Value = 1 }
)

$ULTIMATE_PERFORMANCE_SCHEME = 'e9a42b02-d5df-448d-aa00-03f14749eb61'
$HIGH_PERFORMANCE_SCHEME     = '8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c'
$GuidPattern = '([0-9a-fA-F]{8}(-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12})'

# ---------------------------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------------------------

function Test-Admin {
  ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
}

# Runs one restore step; a failing step is reported but never stops the others.
function Invoke-Step([string]$Name, [scriptblock]$Action) {
  try { & $Action; Write-Host "    ok: $Name" -ForegroundColor DarkGray }
  catch { Write-Host "    ERRO em ${Name}: $($_.Exception.Message)" -ForegroundColor Red }
}

# True when the test harness asked this action to fail (always, or only on the first attempt).
function Test-InjectedFailure([string]$Action) {
  $mode = $env:ULTRAMODE_FAIL
  if (-not $mode) { return $false }
  if ($mode -eq $Action) { return $true }
  if ($mode -eq "$Action-once") {
    $marker = Join-Path $DataDir "fail-$Action.done"
    if (-not (Test-Path $marker)) { New-Item -ItemType File -Path $marker | Out-Null; return $true }
  }
  return $false
}

function Save-State($State) {
  $State | ConvertTo-Json -Depth 5 | Set-Content -Path $StateFile -Encoding UTF8
}

# ---------------------------------------------------------------------------------------------
# Activation
# ---------------------------------------------------------------------------------------------

function Enable-PerformancePowerPlan($State) {
  $current = (powercfg /getactivescheme) -join ' '
  if ($current -match $GuidPattern) { $State.plano = $Matches[1] }

  $duplicate = (powercfg -duplicatescheme $ULTIMATE_PERFORMANCE_SCHEME) -join ' '
  if ($duplicate -match $GuidPattern) {
    $State.planoCriado = $Matches[1]
    powercfg /setactive $State.planoCriado | Out-Null
    powercfg /change standby-timeout-ac 0 | Out-Null
    powercfg /change monitor-timeout-ac 0 | Out-Null
    Write-Host '[OK] Plano de energia: Desempenho Maximo' -ForegroundColor Green
  } else {
    powercfg /setactive $HIGH_PERFORMANCE_SCHEME | Out-Null
    Write-Host '[OK] Plano de energia: Alto Desempenho' -ForegroundColor Green
  }
}

# Cores always on and no throttling. Only touches the plan created above, which is deleted on restore.
function Set-CpuAlwaysOn($State) {
  if (-not $State.planoCriado) { return }
  $scheme = $State.planoCriado
  powercfg /setacvalueindex $scheme SUB_PROCESSOR PROCTHROTTLEMIN 100 | Out-Null
  powercfg /setacvalueindex $scheme SUB_PROCESSOR PROCTHROTTLEMAX 100 | Out-Null
  powercfg /setacvalueindex $scheme SUB_PROCESSOR CPMINCORES 100 | Out-Null
  powercfg /setacvalueindex $scheme SUB_PCIEXPRESS ASPM 0 | Out-Null
  powercfg /setacvalueindex $scheme SUB_DISK DISKIDLE 0 | Out-Null
  powercfg /setactive $scheme | Out-Null
  Write-Host '[OK] CPU: todos os nucleos ativos, sem reducao de clock' -ForegroundColor Green
}

function Set-VisualTweaks($State) {
  foreach ($tweak in $RegistryTweaks) {
    $previous = (Get-ItemProperty -Path $tweak.Path -Name $tweak.Name).($tweak.Name)
    $State.regs += @{ P = $tweak.Path; N = $tweak.Name; Antigo = $previous }
    if (-not (Test-Path $tweak.Path)) { New-Item -Path $tweak.Path -Force | Out-Null }
    $type = if ($tweak.Type) { $tweak.Type } else { 'DWord' }
    New-ItemProperty -Path $tweak.Path -Name $tweak.Name -Value $tweak.Value -PropertyType $type -Force | Out-Null
  }
  Write-Host '[OK] Animacoes, transparencia e apps em segundo plano desativados' -ForegroundColor Green
}

function Stop-NonEssentialServices($State) {
  foreach ($pattern in $Services) {
    foreach ($service in @(Get-Service -Name $pattern)) {
      if ($service.Status -ne 'Running') { continue }
      $name = $service.Name
      Stop-Service -Name $name -Force
      if ((Get-Service -Name $name).Status -eq 'Stopped') {
        $State.servicos += $name
        Write-Host "    parado: $name" -ForegroundColor DarkGray
      }
    }
  }
  Write-Host "[OK] $($State.servicos.Count) servicos nao essenciais parados" -ForegroundColor Green
}

function Stop-BackgroundApps {
  $closed = 0
  foreach ($name in $BackgroundApps) {
    $processes = Get-Process -Name $name
    if ($processes) { $processes | Stop-Process -Force; $closed++ }
  }
  Write-Host "[OK] $closed apps de segundo plano encerrados" -ForegroundColor Green
}

# Gives idle RAM held by open programs back to Windows; each app pages back only what it really uses.
function Release-IdleMemory {
  Add-Type -Name Mem -Namespace UD -MemberDefinition '[DllImport("psapi.dll")] public static extern bool EmptyWorkingSet(IntPtr h);'
  $freeBefore = (Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory
  foreach ($process in Get-Process) { [void][UD.Mem]::EmptyWorkingSet($process.Handle) }
  $gainedMb = [math]::Round(((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory - $freeBefore) / 1024)
  Write-Host "[OK] RAM ociosa recuperada dos programas abertos: $gainedMb MB" -ForegroundColor Green
}

# Only files older than a day: newer ones may belong to programs that are open right now.
function Clear-OldTempFiles {
  Get-ChildItem $env:TEMP -Force |
    Where-Object { $_.LastWriteTime -lt (Get-Date).AddDays(-1) } |
    Remove-Item -Recurse -Force
  Write-Host '[OK] Arquivos temporarios limpos' -ForegroundColor Green
}

function Invoke-Activate {
  if (Test-Path $StateFile) {
    Write-Host 'Ja existe um estado salvo. Restaurando antes de ativar...' -ForegroundColor Yellow
    Invoke-Restore
  }

  $state = @{ plano = $null; planoCriado = $null; servicos = @(); regs = @() }

  if ($DryRun) {
    $state.plano = 'dry-run'
    $state.servicos = @('FakeService')
    Write-Host '[OK] (simulacao) Plano de energia, servicos e apps nao foram alterados' -ForegroundColor Green
    Write-Host '[OK] (simulacao) 1 servicos nao essenciais parados' -ForegroundColor Green
    Save-State $state
    return
  }

  Enable-PerformancePowerPlan $state
  Set-VisualTweaks $state
  Stop-NonEssentialServices $state
  Stop-BackgroundApps
  Set-CpuAlwaysOn $state
  Release-IdleMemory
  Clear-OldTempFiles
  Save-State $state
}

# ---------------------------------------------------------------------------------------------
# Restore
# ---------------------------------------------------------------------------------------------

function Invoke-Restore {
  if (-not (Test-Path $StateFile)) { Write-Host 'Nada para restaurar.'; return }

  if ($DryRun) {
    Remove-Item $StateFile -Force
    Write-Host '[OK] (simulacao) Windows restaurado ao estado anterior.' -ForegroundColor Cyan
    return
  }

  $state = Get-Content $StateFile -Raw | ConvertFrom-Json

  Invoke-Step 'plano de energia original' {
    if ($state.plano) {
      powercfg /setactive $state.plano 2>&1 | Out-Null
      if ($LASTEXITCODE -ne 0) {
        powercfg /setactive SCHEME_BALANCED 2>&1 | Out-Null
        Write-Host '    (plano original nao existe mais; usado Equilibrado)'
      }
    }
  }
  Invoke-Step 'remover plano criado' { if ($state.planoCriado) { powercfg /delete $state.planoCriado 2>&1 | Out-Null } }

  foreach ($entry in @($state.regs)) {
    Invoke-Step "registro $($entry.N)" {
      if ($null -eq $entry.Antigo) {
        Remove-ItemProperty -Path $entry.P -Name $entry.N -Force -ErrorAction SilentlyContinue
      } else {
        $type = if ($entry.Antigo -is [string]) { 'String' } else { 'DWord' }
        New-ItemProperty -Path $entry.P -Name $entry.N -Value $entry.Antigo -PropertyType $type -Force -ErrorAction Stop | Out-Null
      }
    }
  }
  foreach ($name in @($state.servicos)) { Invoke-Step "servico $name" { Start-Service -Name $name -ErrorAction Stop } }

  Remove-Item $StateFile -Force
  Write-Host '[OK] Windows restaurado ao estado anterior.' -ForegroundColor Cyan
}

# ---------------------------------------------------------------------------------------------
# Entry point
# ---------------------------------------------------------------------------------------------

New-Item -ItemType Directory -Force -Path $DataDir | Out-Null

if (-not ($Activate -or $Restore)) { Write-Host 'Uso: ultramode.ps1 -Activate | -Restore'; exit 2 }

if (-not $DryRun -and -not (Test-Admin)) { Write-Host 'Execute como Administrador.' -ForegroundColor Red; exit 1 }

$action = if ($Restore) { 'restore' } else { 'activate' }
if (Test-InjectedFailure $action) { Write-Host "Falha simulada ($action)." -ForegroundColor Red; exit 1 }

if ($Restore) { Invoke-Restore } else { Invoke-Activate }
exit 0
