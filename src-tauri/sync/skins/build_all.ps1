# Compile SolvarixSync pour chaque (loader x version de Minecraft) de versions.json, a partir du MEME code (core + common-26).
# Sortie : dist\solvarixsync-<loader>-<version>.jar + copie dans sync\ (jars embarques par le launcher).
#   .\build_all.ps1                       tout
#   .\build_all.ps1 -Mc 26.3              une seule version
#   .\build_all.ps1 -Loader fabric        un seul loader
# Ajouter une version de Minecraft = ajouter une ligne dans versions.json, puis relancer ce script.
param([string]$Mc = '*', [string]$Loader = '*')
$root = $PSScriptRoot; $dist = Join-Path $root 'dist'; $sync = Split-Path $root; $logs = Join-Path $root '_logs'
if (Test-Path 'C:\Program Files\Eclipse Adoptium') { $env:JAVA_HOME = (Get-ChildItem 'C:\Program Files\Eclipse Adoptium' -Directory | Where-Object Name -like 'jdk-25*' | Select-Object -First 1).FullName }  # sinon JAVA_HOME doit déjà pointer sur un JDK 25 (CI Linux)
$javaExe = if ($env:OS -eq 'Windows_NT') { 'java.exe' } else { 'java' }
New-Item -ItemType Directory $dist, $logs -Force | Out-Null
$wrapper = Join-Path $root 'gradle/wrapper/gradle-wrapper.jar'
$versions = Get-Content (Join-Path $root 'versions.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$failed = @()
foreach ($v in $versions | Where-Object { $_.label -like $Mc }) {
  foreach ($l in 'fabric', 'neoforge' | Where-Object { $_ -like $Loader -and ($_ -eq 'fabric' -or $v.neo) }) {
    $name = "$l-$($v.label)"
    $a = if ($l -eq 'fabric') { @("-Pminecraft_version=$($v.mc)", "-Pmc_label=$($v.label)", "-Ppicker=$($v.picker)", "-Pgui=$($v.gui)", "-Pmc_range=$($v.fabric_range)") }
         else { @("-Pneo_version=$($v.neo)", "-Pmc_label=$($v.label)", "-Ppicker=$($v.picker)", "-Pgui=$($v.gui)", "-Pmc_range=$($v.neo_range)") }
    Push-Location (Join-Path $root $l)
    $log = Join-Path $logs "build-$name.log"
    & (Join-Path $env:JAVA_HOME "bin/$javaExe") -classpath $wrapper org.gradle.wrapper.GradleWrapperMain build --console=plain -q @a *> $log
    $ok = $LASTEXITCODE -eq 0
    Pop-Location
    if (-not $ok) { $failed += $name; Write-Host "ECHEC $name (voir $log)"; continue }
    $jar = Get-ChildItem (Join-Path $root "$l/build/mc-$($v.label)/libs/*.jar") | Where-Object Name -notmatch 'sources|dev' | Sort-Object LastWriteTime | Select-Object -Last 1
    Copy-Item $jar.FullName (Join-Path $dist "solvarixsync-$name.jar") -Force
    Copy-Item $jar.FullName (Join-Path $sync "solvarixsync-$name.jar") -Force
    Write-Host "OK $name"
  }
}
if ($failed) { exit 1 }