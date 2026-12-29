param(
    [string]$AndroidSdk = "$env:LOCALAPPDATA\Android\Sdk"
)
$ErrorActionPreference = "Stop"

$javac = Get-Command javac -ErrorAction SilentlyContinue
if (-not $javac) {
    throw "javac not found on PATH. Install JDK 17+ to compile the optional DEX helper."
}

$platformJar = Get-ChildItem "$AndroidSdk\platforms\android-*\android.jar" | Sort-Object FullName -Descending | Select-Object -First 1
$d8 = Get-ChildItem "$AndroidSdk\build-tools\*\d8.bat" | Sort-Object FullName -Descending | Select-Object -First 1
if (-not $platformJar -or -not $d8) {
    throw "Android SDK android.jar or d8.bat not found under $AndroidSdk"
}

$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$classes = Join-Path $root "build\classes"
$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Force -Path $classes, $dist | Out-Null

& javac --release 11 -cp $platformJar.FullName -d $classes (Join-Path $root "src\io\appdock\helper\AppDockHelper.java")
if ($LASTEXITCODE -ne 0) { throw "javac failed" }

$classFiles = Get-ChildItem -Path $classes -Filter "*.class" -Recurse | ForEach-Object { $_.FullName }
& $d8.FullName --min-api 24 --output $dist $classFiles
if ($LASTEXITCODE -ne 0) { throw "d8 failed" }

Rename-Item -Force (Join-Path $dist "classes.dex") "appdock-helper.dex"
$hash = (Get-FileHash (Join-Path $dist "appdock-helper.dex") -Algorithm SHA256).Hash.ToLower()
Set-Content -Path (Join-Path $dist "appdock-helper.dex.sha256") -Value "$hash  appdock-helper.dex" -Encoding ASCII
Write-Host "Built appdock-helper.dex (sha256=$hash)"
