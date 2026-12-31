$ErrorActionPreference = 'Stop'

$Version = '0.1.0'
$AppDir = Split-Path -Parent $PSScriptRoot
$DistDir = Join-Path $AppDir 'dist'
$StageDir = Join-Path $DistDir "CrimsonTree-$Version-win64"
$PortableZip = Join-Path $DistDir "CrimsonTree-$Version-Portable-win64.zip"
$SetupExe = Join-Path $DistDir "CrimsonTree-$Version-Setup.exe"
$StubDir = Join-Path $PSScriptRoot 'setup_stub'

Write-Host "==> Building CrimsonTree v$Version Release..." -ForegroundColor Red

Push-Location $AppDir
try {
    & blood check --all-errors
    if ($LASTEXITCODE -ne 0) { throw "blood check failed ($LASTEXITCODE)" }

    & blood test
    if ($LASTEXITCODE -ne 0) { throw "blood test failed ($LASTEXITCODE)" }

    if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
    New-Item -ItemType Directory -Path $StageDir -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $StageDir 'assets') -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $StageDir 'locales\en') -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $StageDir 'locales\de') -Force | Out-Null

    $ReleaseExe = Join-Path $StageDir 'crimson-tree.exe'
    Write-Host "==> Compiling optimized Blood release binary (--release --lto=thin)..."
    & blood build crimson_tree.main --release --lto=thin -o $ReleaseExe
    if ($LASTEXITCODE -ne 0) { throw "blood build --release failed ($LASTEXITCODE)" }

    Copy-Item (Join-Path $AppDir 'assets\icon.ico') (Join-Path $StageDir 'assets\icon.ico') -Force
    Copy-Item (Join-Path $AppDir 'assets\icon.png') (Join-Path $StageDir 'assets\icon.png') -Force
    Copy-Item (Join-Path $AppDir 'assets\logo.svg') (Join-Path $StageDir 'assets\logo.svg') -Force
    Copy-Item (Join-Path $AppDir 'locales\en\translation.json') (Join-Path $StageDir 'locales\en\translation.json') -Force
    Copy-Item (Join-Path $AppDir 'locales\de\translation.json') (Join-Path $StageDir 'locales\de\translation.json') -Force
    Copy-Item (Join-Path $AppDir 'README.md') (Join-Path $StageDir 'README.md') -Force

    # Write clean self-contained Uninstaller script
    $UninstallPs = @'
$ErrorActionPreference = 'SilentlyContinue'
$installDir = Split-Path -Parent $MyInvocation.MyCommand.Path
Stop-Process -Name 'crimson-tree' -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

$smLink = Join-Path ([Environment]::GetFolderPath('Programs')) 'CrimsonTree.lnk'
$dkLink = Join-Path ([Environment]::GetFolderPath('Desktop')) 'CrimsonTree.lnk'
Remove-Item -Force $smLink, $dkLink -ErrorAction SilentlyContinue
Remove-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\CrimsonTree' -Recurse -Force -ErrorAction SilentlyContinue

# Remove install folder asynchronously after script exits
$cmd = "ping 127.0.0.1 -n 2 >nul & rmdir /s /q `"$installDir`""
Start-Process -FilePath 'cmd.exe' -ArgumentList '/c', $cmd -WindowStyle Hidden
'@
    Set-Content -Path (Join-Path $StageDir 'Uninstall.ps1') -Value $UninstallPs -Encoding UTF8

    # Build Portable ZIP
    if (Test-Path $PortableZip) { Remove-Item -Force $PortableZip }
    Write-Host "==> Packaging portable archive: $PortableZip"
    Compress-Archive -Path (Join-Path $StageDir '*') -DestinationPath $PortableZip -CompressionLevel Optimal

    # Build branded self-contained Windows Setup EXE with embedded icon + ZIP payload
    Write-Host "==> Building Windows GUI Setup executable: $SetupExe"
    Push-Location $StubDir
    try {
        & cargo build --release
        if ($LASTEXITCODE -ne 0) { throw "setup_stub cargo build --release failed ($LASTEXITCODE)" }
        $BuiltStub = Join-Path $StubDir 'target\release\crimsontree-setup.exe'
        Copy-Item $BuiltStub $SetupExe -Force
    } finally {
        Pop-Location
    }

    # Generate SHA-256 checksums for release artifacts
    $sums = @()
    foreach ($f in @($SetupExe, $PortableZip)) {
        $h = (Get-FileHash -Path $f -Algorithm SHA256).Hash.ToLowerInvariant()
        $sums += "$h  $(Split-Path -Leaf $f)"
    }
    Set-Content -Path (Join-Path $DistDir 'SHA256SUMS.txt') -Value ($sums -join "`n") -Encoding ASCII

    Write-Host "==> Release v$Version ready in $DistDir" -ForegroundColor Green
    Get-ChildItem $DistDir -File | Select-Object Name, @{N='MB';E={[math]::Round($_.Length/1MB,2)}} | Format-Table -AutoSize
} finally {
    Pop-Location
}
