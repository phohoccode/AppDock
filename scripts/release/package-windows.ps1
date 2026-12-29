param(
    [string]$Version = "v2.0.0-preview",
    [switch]$SkipBuild
)
$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
Push-Location $repoRoot
try {
    if (-not $SkipBuild) {
        Write-Host "Building UI assets..."
        npm --prefix ui run build
        if ($LASTEXITCODE -ne 0) { throw "UI build failed" }

        Write-Host "Building release binaries (appdock-desktop + appdock-cli)..."
        cargo build-desktop-rel
        if ($LASTEXITCODE -ne 0) { throw "Release Rust build failed" }
    }

    $relDir = Join-Path $repoRoot "target\release"
    $stageRoot = Join-Path $repoRoot "dist\$Version"
    $pkgName = "AppDock-$Version-windows-x86_64"
    $pkgDir = Join-Path $stageRoot $pkgName
    $zipPath = Join-Path $stageRoot "$pkgName.zip"
    $shaPath = Join-Path $stageRoot "SHA256SUMS.txt"

    if (Test-Path $pkgDir) { Remove-Item $pkgDir -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $pkgDir | Out-Null

    Copy-Item (Join-Path $relDir "appdock-desktop.exe") $pkgDir -Force
    Copy-Item (Join-Path $relDir "appdock-cli.exe") $pkgDir -Force
    $wv2 = Join-Path $relDir "WebView2Loader.dll"
    if (Test-Path $wv2) { Copy-Item $wv2 $pkgDir -Force }

    foreach ($doc in @("LICENSE-MIT", "LICENSE-APACHE", "THIRD-PARTY-NOTICES.md", "README.md", "README.vi.md")) {
        $src = Join-Path $repoRoot $doc
        if (Test-Path $src) { Copy-Item $src $pkgDir -Force }
    }

    if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
    Compress-Archive -Path $pkgDir -DestinationPath $zipPath -CompressionLevel Optimal

    $files = @(
        (Join-Path $pkgDir "appdock-desktop.exe"),
        (Join-Path $pkgDir "appdock-cli.exe"),
        $zipPath
    )
    $lines = foreach ($f in $files) {
        $h = (Get-FileHash $f -Algorithm SHA256).Hash.ToLower()
        "$h  $(Split-Path $f -Leaf)"
    }
    Set-Content -Path $shaPath -Value $lines -Encoding ASCII

    Write-Host "Packaged $pkgName successfully:"
    Write-Host "  Notice: Binaries are UNSIGNED until Authenticode certificate is configured."
    Get-Item $files | Select-Object Name, @{N='MB';E={[math]::Round($_.Length/1MB,2)}} | Format-Table -AutoSize
} finally {
    Pop-Location
}
