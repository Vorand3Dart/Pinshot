$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Push-Location $root
try {
    $exe = Join-Path $root 'target\release\pinshot.exe'
    $ver = (Get-Item -LiteralPath $exe).VersionInfo.ProductVersion
    if ($ver -notmatch '^\d+\.\d+\.\d+$') { throw 'Build the release executable first.' }
    $dist = Join-Path $root 'artifacts\dist'
    $work = Join-Path $root 'artifacts'
    $portable = Join-Path $work 'portable'
    New-Item -ItemType Directory -Path $dist,$portable -Force | Out-Null
    Copy-Item -LiteralPath $exe -Destination "$portable\Pinshot.exe" -Force
    Copy-Item -LiteralPath LICENSE -Destination "$portable\LICENSE.txt" -Force
    Copy-Item -LiteralPath THIRD-PARTY-NOTICES.txt -Destination $portable -Force
    $base = Join-Path $dist 'Pinshot-x64'
    $files = @("$portable\Pinshot.exe","$portable\LICENSE.txt","$portable\THIRD-PARTY-NOTICES.txt")
    Compress-Archive -LiteralPath $files -DestinationPath "$base.zip" -Force
    $license = (Get-Content -LiteralPath LICENSE -Raw).Trim() -replace '\r?\n\r?\n','\par\par ' -replace '\r?\n',' '
    $rtf = Join-Path $work 'license.rtf'
    Set-Content -LiteralPath $rtf -Encoding ascii -Value ('{\rtf1\ansi{\fonttbl{\f0 Segoe UI;}}\f0\fs18 '+$license+'}')
    Set-Location $work
    wix build "$root\packaging\Pinshot.wxs" -arch x64 -culture en-US -ext WixToolset.UI.wixext -ext WixToolset.Util.wixext -d "Root=$root" -d "Version=$ver" -d "LicenseRtf=$rtf" -out "$base.msi"
    if ($LASTEXITCODE) { throw 'MSI build failed.' }
    Get-FileHash -Algorithm SHA256 -LiteralPath "$base.msi","$base.zip" | ForEach-Object {
        $_.Hash.ToLowerInvariant() + '  ' + (Split-Path -Leaf $_.Path)
    } | Set-Content -LiteralPath "$dist\SHA256SUMS.txt" -Encoding ascii
    Get-Content -LiteralPath "$dist\SHA256SUMS.txt"
} finally {
    Pop-Location
}
