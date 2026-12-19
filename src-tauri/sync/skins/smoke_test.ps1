# Test en jeu (fenetre Minecraft de developpement) : lance le client, verifie que SolvarixSync se charge et que les mixins s'appliquent
# sans erreur, puis ferme le jeu. Exemple : .\smoke_test.ps1 -Loader fabric -Mc 26.3
param([Parameter(Mandatory)][ValidateSet('fabric','neoforge')][string]$Loader, [Parameter(Mandatory)][string]$Mc, [int]$Wait = 150, [int]$Settle = 30)
$root = $PSScriptRoot
$v = (Get-Content (Join-Path $root 'versions.json') -Raw -Encoding UTF8 | ConvertFrom-Json) | Where-Object { $_.label -eq $Mc }
if (-not $v) { throw "version $Mc absente de versions.json" }
$env:JAVA_HOME = (Get-ChildItem 'C:\Program Files\Eclipse Adoptium' -Directory | Where-Object Name -like 'jdk-25*' | Select-Object -First 1).FullName
$a = if ($Loader -eq 'fabric') { @("-Pminecraft_version=$($v.mc)", "-Pmc_label=$($v.label)", "-Ppicker=$($v.picker)", "-Pgui=$($v.gui)", "-Pmc_range=$($v.fabric_range)") }
     else { @("-Pneo_version=$($v.neo)", "-Pmc_label=$($v.label)", "-Ppicker=$($v.picker)", "-Pgui=$($v.gui)", "-Pmc_range=$($v.neo_range)") }
$a = $a | ForEach-Object { '"' + $_ + '"' }   # les valeurs contiennent des espaces (ex. >=26.3 <26.4)
$log = Join-Path $root "_logs\run-$Loader-$Mc.log"; New-Item -ItemType Directory (Split-Path $log) -Force | Out-Null; Remove-Item $log -ErrorAction SilentlyContinue
$p = Start-Process "$env:JAVA_HOME\bin\java.exe" -ArgumentList (@('-classpath', (Join-Path $root 'gradle\wrapper\gradle-wrapper.jar'), 'org.gradle.wrapper.GradleWrapperMain', 'runClient', '--console=plain') + $a) -WorkingDirectory (Join-Path $root $Loader) -RedirectStandardOutput $log -RedirectStandardError "$log.err" -PassThru -WindowStyle Hidden
$ok = $false
for ($i = 0; $i -lt $Wait; $i++) { Start-Sleep 1; if ((Test-Path $log) -and (Select-String $log -Pattern 'Setting user' -Quiet)) { $ok = $true; break }; if ($p.HasExited) { break } }
if ($ok) { Start-Sleep $Settle }
$bad = Select-String $log, "$log.err" -Pattern 'Mixin apply failed|InvalidInjection|MixinApplyError|Crash report|Exception in thread|solvarixsync.*(ERROR|FATAL)' -ErrorAction SilentlyContinue
# fermer le jeu et gradle
Get-CimInstance Win32_Process -Filter "Name='java.exe'" | Where-Object { $_.CommandLine -match 'KnotClient|devlaunch|net\.minecraft\.client\.main|GradleWrapperMain|GradleDaemon' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
if ($ok -and -not $bad) { Write-Host "OK $Loader-$Mc : le jeu demarre, SolvarixSync charge, aucune erreur de mixin"; exit 0 }
Write-Host "ECHEC $Loader-$Mc (demarre=$ok)"; $bad | Select-Object -First 5 | ForEach-Object { Write-Host $_.Line.Substring(0, [Math]::Min(200, $_.Line.Length)) }; Write-Host "log : $log"; exit 1