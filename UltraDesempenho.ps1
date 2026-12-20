# UltraDesempenho.ps1 - Modo Ultra Desempenho para Windows (reversivel)
# Requer administrador. Use o Iniciar-UltraDesempenho.bat para abrir.
param([switch]$Restaurar, [switch]$Ativar)

$ErrorActionPreference = 'SilentlyContinue'
$pasta  = Join-Path $env:ProgramData 'UltraDesempenho'
$estado = Join-Path $pasta 'estado.json'
New-Item -ItemType Directory -Force -Path $pasta | Out-Null

# Servicos nao essenciais que serao parados enquanto o modo estiver ativo
$servicos = @(
  'SysMain','WSearch','DiagTrack','dmwappushservice','MapsBroker','Fax','RetailDemo',
  'WMPNetworkSvc','XblAuthManager','XblGameSave','XboxNetApiSvc','XboxGipSvc',
  'wuauserv','UsoSvc','DoSvc','BITS','lfsvc','PhoneSvc','WalletService',
  'TabletInputService','WerSvc','Spooler',
  'DPS','WdiServiceHost','WdiSystemHost','PcaSvc','TrkWks','StiSvc','SSDPSRV','upnphost','lltdsvc',
  'CDPSvc','CDPUserSvc_*','OneSyncSvc_*','PimIndexMaintenanceSvc_*','UnistoreSvc_*','UserDataSvc_*','BcastDVRUserService_*'
)
# Processos em segundo plano que serao encerrados (nao reabrem sozinhos ao restaurar)
$processos = @('OneDrive','Teams','ms-teams','Widgets','PhoneExperienceHost','YourPhone','Skype','GameBar','GameBarFTServer','Cortana','MicrosoftEdgeUpdate','GoogleCrashHandler','GoogleCrashHandler64','OneDriveStandaloneUpdater')

# Valores de registro (HKCU) ajustados; o valor original e guardado para restaurar
$regs = @(
  @{ P='HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'; N='EnableTransparency'; V=0 },
  @{ P='HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects'; N='VisualFXSetting'; V=2 },
  @{ P='HKCU:\Control Panel\Desktop\WindowMetrics'; N='MinAnimate'; V='0'; T='String' },
  @{ P='HKCU:\System\GameConfigStore'; N='GameDVR_Enabled'; V=0 },
  @{ P='HKCU:\Software\Microsoft\GameBar'; N='AutoGameModeEnabled'; V=1 },
  @{ P='HKCU:\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications'; N='GlobalUserDisabled'; V=1 }
)

function Test-Admin {
  ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Ativar {
  if (Test-Path $estado) { Write-Host 'Ja existe um estado salvo. Restaurando antes de ativar...' -ForegroundColor Yellow; Restaurar-Tudo }

  $s = @{ plano=$null; planoCriado=$null; servicos=@(); regs=@() }

  # Plano de energia: Desempenho Maximo
  $atual = (powercfg /getactivescheme) -join ' '
  if ($atual -match '([0-9a-fA-F]{8}(-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12})') { $s.plano = $Matches[1] }
  $dup = (powercfg -duplicatescheme e9a42b02-d5df-448d-aa00-03f14749eb61) -join ' '
  if ($dup -match '([0-9a-fA-F]{8}(-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12})') {
    $s.planoCriado = $Matches[1]
    powercfg /setactive $s.planoCriado | Out-Null
    powercfg /change standby-timeout-ac 0 | Out-Null
    powercfg /change monitor-timeout-ac 0 | Out-Null
    Write-Host '[OK] Plano de energia: Desempenho Maximo' -ForegroundColor Green
  } else {
    powercfg /setactive 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c | Out-Null  # Alto desempenho
    Write-Host '[OK] Plano de energia: Alto Desempenho' -ForegroundColor Green
  }

  # Registro / efeitos visuais
  foreach ($r in $regs) {
    $antigo = (Get-ItemProperty -Path $r.P -Name $r.N).($r.N)
    $s.regs += @{ P=$r.P; N=$r.N; Antigo=$antigo }
    if (-not (Test-Path $r.P)) { New-Item -Path $r.P -Force | Out-Null }
    $tipo = if ($r.T) { $r.T } else { 'DWord' }
    New-ItemProperty -Path $r.P -Name $r.N -Value $r.V -PropertyType $tipo -Force | Out-Null
  }
  Write-Host '[OK] Animacoes, transparencia e apps em segundo plano desativados' -ForegroundColor Green

  # Servicos
  foreach ($padrao in $servicos) {
    foreach ($sv in @(Get-Service -Name $padrao)) {
      if ($sv.Status -eq 'Running') {
        $n = $sv.Name
        Stop-Service -Name $n -Force
        if ((Get-Service -Name $n).Status -eq 'Stopped') { $s.servicos += $n; Write-Host "    parado: $n" -ForegroundColor DarkGray }
      }
    }
  }
  Write-Host "[OK] $($s.servicos.Count) servicos nao essenciais parados" -ForegroundColor Green

  # Processos
  $fechados = 0
  foreach ($p in $processos) { $x = Get-Process -Name $p; if ($x) { $x | Stop-Process -Force; $fechados++ } }
  Write-Host "[OK] $fechados apps de segundo plano encerrados" -ForegroundColor Green

  # Nucleos sempre ligados e sem economia de energia (so no plano criado; e removido ao restaurar)
  if ($s.planoCriado) {
    $g = $s.planoCriado
    powercfg /setacvalueindex $g SUB_PROCESSOR PROCTHROTTLEMIN 100 | Out-Null
    powercfg /setacvalueindex $g SUB_PROCESSOR PROCTHROTTLEMAX 100 | Out-Null
    powercfg /setacvalueindex $g SUB_PROCESSOR CPMINCORES 100 | Out-Null
    powercfg /setacvalueindex $g SUB_PCIEXPRESS ASPM 0 | Out-Null
    powercfg /setacvalueindex $g SUB_DISK DISKIDLE 0 | Out-Null
    powercfg /setactive $g | Out-Null
    Write-Host '[OK] CPU: todos os nucleos ativos, sem reducao de clock' -ForegroundColor Green
  }

  # Libera RAM parada dos programas abertos (o Windows devolve so o que cada app usa)
  Add-Type -Name Mem -Namespace UD -MemberDefinition '[DllImport("psapi.dll")] public static extern bool EmptyWorkingSet(IntPtr h);'
  $antesRam = (Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory
  foreach ($p in Get-Process) { [void][UD.Mem]::EmptyWorkingSet($p.Handle) }
  $livre = [math]::Round(((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory - $antesRam) / 1024)
  Write-Host "[OK] RAM ociosa recuperada dos programas abertos: $livre MB" -ForegroundColor Green

  # Temporarios do usuario
  Get-ChildItem $env:TEMP -Force | Where-Object { $_.LastWriteTime -lt (Get-Date).AddDays(-1) } | Remove-Item -Recurse -Force
  Write-Host '[OK] Arquivos temporarios limpos' -ForegroundColor Green

  $s | ConvertTo-Json -Depth 5 | Set-Content -Path $estado -Encoding UTF8
}

function Passo($nome, [scriptblock]$acao) {
  try { & $acao; Write-Host "    ok: $nome" -ForegroundColor DarkGray }
  catch { Write-Host "    ERRO em ${nome}: $($_.Exception.Message)" -ForegroundColor Red }
}

function Restaurar-Tudo {
  if (-not (Test-Path $estado)) { Write-Host 'Nada para restaurar.'; return }
  $s = Get-Content $estado -Raw | ConvertFrom-Json

  Passo 'plano de energia original' {
    if ($s.plano) {
      powercfg /setactive $s.plano 2>&1 | Out-Null
      if ($LASTEXITCODE -ne 0) { powercfg /setactive SCHEME_BALANCED 2>&1 | Out-Null; Write-Host '    (plano original nao existe mais; usado Equilibrado)' }
    }
  }
  Passo 'remover plano criado' { if ($s.planoCriado) { powercfg /delete $s.planoCriado 2>&1 | Out-Null } }

  foreach ($r in @($s.regs)) {
    Passo "registro $($r.N)" {
      if ($null -eq $r.Antigo) { Remove-ItemProperty -Path $r.P -Name $r.N -Force -ErrorAction SilentlyContinue }
      else {
        $tipo = if ($r.Antigo -is [string]) { 'String' } else { 'DWord' }
        New-ItemProperty -Path $r.P -Name $r.N -Value $r.Antigo -PropertyType $tipo -Force -ErrorAction Stop | Out-Null
      }
    }
  }
  foreach ($n in @($s.servicos)) { Passo "servico $n" { Start-Service -Name $n -ErrorAction Stop } }

  Remove-Item $estado -Force
  Write-Host '[OK] Windows restaurado ao estado anterior.' -ForegroundColor Cyan
}
if (-not (Test-Admin)) { Write-Host 'Execute como Administrador (use o .bat).' -ForegroundColor Red; Read-Host 'Enter para sair'; exit 1 }

if ($Restaurar) { Restaurar-Tudo; exit 0 }
if ($Ativar) { Ativar; exit 0 }

Clear-Host
Write-Host '=== MODO ULTRA DESEMPENHO ===' -ForegroundColor Magenta
Ativar
Write-Host ''
Write-Host 'Modo ATIVO. Abra seus programas/jogos agora.' -ForegroundColor Magenta
Write-Host 'Pressione ENTER (ou feche com seguranca esta janela) para restaurar o Windows.'
try { [void](Read-Host) } finally { Restaurar-Tudo }




