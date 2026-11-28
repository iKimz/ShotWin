param(
    [string]$Publisher = 'CN=Shotwin Development',
    [string]$CertificateThumbprint,
    [string]$OutputPath
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$sdkRoot = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
$sdk = Get-ChildItem -LiteralPath $sdkRoot -Directory |
    Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'x64\makeappx.exe') } |
    Sort-Object { [version]$_.Name } -Descending |
    Select-Object -First 1
if (!$sdk) { throw 'Install the Windows SDK packaging tools.' }
Push-Location $root
try {
    cargo build --locked --release --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed.' }
    if (!$OutputPath) { $OutputPath = Join-Path $root 'target\Shotwin-x64.msix' }
    $OutputPath = [System.IO.Path]::GetFullPath($OutputPath)
    if (Test-Path -LiteralPath $OutputPath) { throw 'Choose a new output path. The existing package is preserved.' }
    $stage = Join-Path $root ('target\msix-stage-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $stage | Out-Null
    $manifest = [xml](Get-Content -LiteralPath (Join-Path $PSScriptRoot 'AppxManifest.xml') -Raw)
    $manifest.Package.Identity.Publisher = $Publisher
    $manifest.Save((Join-Path $stage 'AppxManifest.xml'))
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Assets') -Destination $stage -Recurse
    Copy-Item -LiteralPath (Join-Path $root 'target\x86_64-pc-windows-msvc\release\shotwin.exe') -Destination $stage
    & (Join-Path $sdk.FullName 'x64\makeappx.exe') pack /d $stage /p $OutputPath /no
    if ($LASTEXITCODE -ne 0) { throw 'MakeAppx failed.' }
    if ($CertificateThumbprint) {
        $signTool = Join-Path $sdk.FullName 'x64\signtool.exe'
        & $signTool sign /fd SHA256 /sha1 $CertificateThumbprint $OutputPath
        if ($LASTEXITCODE -ne 0) { throw 'Signing failed. Ensure the publisher matches the certificate subject.' }
        & $signTool verify /pa $OutputPath
        if ($LASTEXITCODE -ne 0) { throw 'Signature verification failed.' }
    }
    Write-Output $OutputPath
} finally {
    Pop-Location
}
