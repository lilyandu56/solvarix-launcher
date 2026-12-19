# Regenere les jars SolvarixSync embarques dans le launcher (port de solvarix_sync.py). Necessite un JDK >= 9 (javac --release 8).
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot; $work = Join-Path $root '_build'; $src = Join-Path $root 'src'
Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $work | Out-Null
$enc = New-Object Text.UTF8Encoding $false
function Jar($out, $cls, $files) {
  Add-Type -AssemblyName System.IO.Compression.FileSystem
  Remove-Item $out -ErrorAction SilentlyContinue
  $z = [IO.Compression.ZipFile]::Open($out, 'Create')
  foreach ($kv in $files.GetEnumerator()) { $e = $z.CreateEntry($kv.Key); $w = New-Object IO.StreamWriter($e.Open(), $enc); $w.Write($kv.Value); $w.Close() }
  if ($cls) { Get-ChildItem $cls -Recurse -Filter *.class | Where-Object { $_.Name -notlike 'Mod*' } | ForEach-Object {
      $rel = $_.FullName.Substring((Resolve-Path $cls).Path.Length + 1).Replace('\', '/')
      [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($z, $_.FullName, $rel) | Out-Null } }
  $z.Dispose()
}
# --- Fabric / Quilt / Legacy Fabric (universel)
$lv = '0.16.10'; $lj = Join-Path $work "fabric-loader-$lv.jar"
Invoke-WebRequest "https://maven.fabricmc.net/net/fabricmc/fabric-loader/$lv/fabric-loader-$lv.jar" -OutFile $lj
$cls = Join-Path $work 'univ'; New-Item -ItemType Directory $cls | Out-Null
javac -encoding UTF-8 --release 8 -nowarn -cp $lj -d $cls (Join-Path $src 'SolvarixSyncUniversal.java'); if ($LASTEXITCODE) { throw 'javac universel' }
$mod = '{"schemaVersion":1,"id":"solvarixsync","version":"1.0.0","name":"SolvarixSync","description":"Liaison SolvarixLauncher <-> Minecraft.","authors":["SolvarixLauncher"],"license":"MIT","environment":"client","entrypoints":{"client":["com.solvarixmods.solvarixsync.SolvarixSyncUniversal"]},"depends":{"fabricloader":">=0.4.0"}}'
Jar (Join-Path $root 'solvarixsync-universal.jar') $cls @{ 'fabric.mod.json' = $mod }
# --- Forge / NeoForge
$toml = "modLoader=`"javafml`"`nloaderVersion=`"[1,)`"`nlicense=`"MIT`"`n`n[[mods]]`nmodId=`"solvarixsync`"`nversion=`"1.0.0`"`ndisplayName=`"SolvarixSync`"`ndescription=`"Liaison SolvarixLauncher <-> Minecraft.`"`n"
$kinds = @(
  @{ n='forge-old'; pk='net.minecraftforge.fml.common'; use='@Mod(modid = "solvarixsync", name = "SolvarixSync", version = "1.0.0", clientSideOnly = true, acceptableRemoteVersions = "*")'; at='String modid(); String name() default ""; String version() default ""; boolean clientSideOnly() default false; String acceptableRemoteVersions() default "";' },
  @{ n='forge'; pk='net.minecraftforge.fml.common'; use='@Mod("solvarixsync")'; at='String value();' },
  @{ n='neoforge'; pk='net.neoforged.fml.common'; use='@Mod("solvarixsync")'; at='String value();' })
foreach ($k in $kinds) {
  $s = Join-Path $work "f_$($k.n)"; $c = Join-Path $work "c_$($k.n)"
  $pd = Join-Path $s ($k.pk.Replace('.', '\')); New-Item -ItemType Directory $pd, (Join-Path $s 'com\solvarixmods\solvarixsync'), $c | Out-Null
  [IO.File]::WriteAllText((Join-Path $pd 'Mod.java'), "package $($k.pk);`nimport java.lang.annotation.*;`n@Retention(RetentionPolicy.RUNTIME) @Target(ElementType.TYPE)`npublic @interface Mod { $($k.at) }`n", $enc)
  $fj = Join-Path $s 'com\solvarixmods\solvarixsync\SolvarixSyncForge.java'
  [IO.File]::WriteAllText($fj, ((Get-Content (Join-Path $src 'SolvarixSyncForge.java.tpl') -Raw -Encoding UTF8).Replace('@PK@', $k.pk).Replace('@USE@', $k.use)), $enc)
  javac -encoding UTF-8 --release 8 -nowarn -d $c (Join-Path $pd 'Mod.java') $fj; if ($LASTEXITCODE) { throw "javac $($k.n)" }
  if ($k.n -eq 'forge-old') { $meta = @{ 'mcmod.info' = '[{"modid":"solvarixsync","name":"SolvarixSync","version":"1.0.0","description":"Liaison SolvarixLauncher <-> Minecraft."}]' } }
  else { $meta = @{ 'META-INF/mods.toml' = $toml }; if ($k.n -eq 'neoforge') { $meta['META-INF/neoforge.mods.toml'] = $toml } }
  Jar (Join-Path $root "solvarixsync-$($k.n).jar") $c $meta
}
Remove-Item $work -Recurse -Force
Get-ChildItem $root -Filter *.jar | ForEach-Object { '{0} {1} o' -f $_.Name, $_.Length }