param([string]$Version = "1.0.7")
$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Push-Location $root
try {
    & (Join-Path $PSScriptRoot "fetch-ffmpeg.ps1")
    if ($LASTEXITCODE -ne 0) { throw "FFmpeg download failed." }
    cargo build --release --locked --bin mph-media-display-package
    if ($LASTEXITCODE -ne 0) { throw "Rust build failed." }
    $payload = Join-Path $root "target\installer-payload"
    New-Item -ItemType Directory -Path $payload -Force | Out-Null
    Copy-Item -LiteralPath "target\release\mph-media-display-package.exe" -Destination (Join-Path $payload "mph-media-display.exe") -Force
    $tools = Join-Path $root "target\tools\wix"
    $wix = Join-Path $tools "wix.exe"
    if (!(Test-Path -LiteralPath $wix)) {
        dotnet tool install wix --version 5.0.2 --tool-path $tools
        if ($LASTEXITCODE -ne 0) { throw "WiX installation failed." }
    }
    $extension = Join-Path $tools ".wix\extensions\WixToolset.UI.wixext\5.0.2\wixext5\WixToolset.UI.wixext.dll"
    if (!(Test-Path -LiteralPath $extension)) {
        Push-Location $tools
        try {
            & $wix extension add WixToolset.UI.wixext/5.0.2
            if ($LASTEXITCODE -ne 0) { throw "WiX UI extension installation failed." }
        } finally { Pop-Location }
    }
    $rtf = Join-Path $tools "license.rtf"
    $license = (Get-Content -LiteralPath "LICENSE" -Raw).Replace("\", "\\").Replace("{", "\{").Replace("}", "\}")
    $license = $license -replace "\r?\n", "\par "
    [IO.File]::WriteAllText($rtf, "{\rtf1\ansi\deff0 $license}", [Text.Encoding]::ASCII)
    $output = Join-Path $root "target\release\mph-media-display-$Version-x64.msi"
    & $wix build -arch x64 -ext $extension -pdbtype none -d "SourceRoot=$root" -d "ProductVersion=$Version" -d "LicenseRtf=$rtf" installer/MPHMediaDisplay.wxs -out $output
    if ($LASTEXITCODE -ne 0) { throw "MSI build failed." }
    Write-Output $output
} finally { Pop-Location }
