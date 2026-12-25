param([string]$Release = "b6.1.1")
# Fetches the pinned FFmpeg binary used for video playback and thumbnails.
# It is intentionally NOT committed to Git (large binary); the MSI bundles it.
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.IO.Compression

$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$dir = Join-Path $root "vendor\ffmpeg"
$exe = Join-Path $dir "ffmpeg.exe"
$expectedHash = "04E1307997530F9CF2FE35CBA2CA7E8875CA91DA02F89D6C7243DF819C94AD00"

if ((Test-Path -LiteralPath $exe) -and ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -eq $expectedHash)) {
    return
}

New-Item -ItemType Directory -Path $dir -Force | Out-Null
$tmp = Join-Path $env:TEMP ("mph-ffmpeg-{0}.gz" -f [guid]::NewGuid().ToString("N"))
$url = "https://github.com/eugeneware/ffmpeg-static/releases/download/$Release/ffmpeg-win32-x64.gz"

try {
    Invoke-WebRequest -Uri $url -OutFile $tmp -UseBasicParsing -TimeoutSec 300
    $gzip = [System.IO.Compression.GZipStream]::new(
        [System.IO.File]::OpenRead($tmp),
        [System.IO.Compression.CompressionMode]::Decompress
    )
    $out = [System.IO.File]::Create($exe)
    try {
        $gzip.CopyTo($out)
    } finally {
        $out.Dispose()
        $gzip.Dispose()
    }
    $actual = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
    if ($actual -ne $expectedHash) {
        Remove-Item -LiteralPath $exe -Force -ErrorAction SilentlyContinue
        throw "Downloaded ffmpeg.exe hash mismatch. Expected $expectedHash, got $actual."
    }
    Write-Output "Fetched bundled ffmpeg.exe ($Release) to $exe"
} finally {
    Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue
}
