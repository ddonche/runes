# Build from the locked workspace and bundle the runtime, guide and dependency notices.
param([switch]$Desktop)
$ErrorActionPreference = 'Stop'
$previousFlags = $env:CARGO_ENCODED_RUSTFLAGS
$target = 'x86_64-pc-windows-msvc'
Push-Location (Join-Path $PSScriptRoot '../..')
try {
    $env:CARGO_ENCODED_RUSTFLAGS = @(
        '-C', 'target-feature=+crt-static',
        "--remap-path-prefix=$env:USERPROFILE=/user",
        "--remap-path-prefix=$($PWD.Path)=/runes"
    ) -join [char]31
    $app = if ($Desktop) { 'runes-desktop' } else { 'runes-cli' }
    cargo build --locked --release --target $target -p $app
    if ($LASTEXITCODE) { throw 'Windows build failed' }
    $metadata = cargo metadata --locked --format-version 1 --filter-platform $target | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cannot collect dependency metadata' }
    $nodes = @{}
    foreach ($node in $metadata.resolve.nodes) { $nodes[$node.id] = $node.dependencies }
    $needed = @{}
    function Add-RunesDependency([string]$id) {
        if ($needed.ContainsKey($id)) { return }
        $needed[$id] = $true
        foreach ($child in $nodes[$id]) { Add-RunesDependency $child }
    }
    Add-RunesDependency ($metadata.packages | Where-Object name -EQ $app).id
    $licenses = foreach ($package in $metadata.packages) {
        if (!$package.source -or !$needed.ContainsKey($package.id)) { continue }
        $folder = Split-Path -Parent $package.manifest_path
        $files = Get-ChildItem -LiteralPath $folder -File | Where-Object Name -Match '^(LICENSE|COPYING|NOTICE)'
        if ($package.name -eq 'ring') {
            $files = @($files) + @(Get-ChildItem -LiteralPath (Join-Path $folder 'src/polyfill/once_cell') -Filter 'LICENSE*')
        }
        if ($package.name -eq 'epaint_default_fonts') {
            $files = @($files) + @(Get-ChildItem -LiteralPath (Join-Path $folder 'fonts') -Filter '*.txt')
        }
        if (!$files) { "===== $($package.name) $($package.version) / $($package.license) =====" }
        foreach ($file in $files) {
            "===== $($package.name) $($package.version) / $($file.Name) ====="
            Get-Content -LiteralPath $file.FullName -Raw -Encoding UTF8
        }
    }
    $staging = Join-Path $metadata.target_directory "package/$app"
    New-Item -ItemType Directory -Force -Path $staging | Out-Null
    $notices = Join-Path $staging 'THIRD-PARTY.txt'
    Set-Content -LiteralPath $notices -Value $licenses -Encoding UTF8
    if ($Desktop) {
        $archive = Join-Path $metadata.target_directory 'Runes-Desktop-windows-x86_64.zip'
        $exe = Join-Path $staging 'Runes.exe'
        Copy-Item -LiteralPath (Join-Path $metadata.target_directory "$target/release/runes-desktop.exe") -Destination $exe
        $files = @($exe, (Join-Path $PSScriptRoot '../runes-desktop/Quick Start.txt'),
            (Join-Path $PSScriptRoot '../runes-desktop/Shared steps.json'), $notices)
    } else {
        $archive = Join-Path $metadata.target_directory 'runes-windows-x86_64.zip'
        $files = @(
            (Join-Path $metadata.target_directory "$target/release/runes.exe"),
            (Join-Path $PSScriptRoot 'CLI.md'),
            (Join-Path $PSScriptRoot 'example.json'),
            $notices
        )
    }
    Compress-Archive -LiteralPath $files -DestinationPath $archive -Force
    Get-FileHash -LiteralPath $archive -Algorithm SHA256
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $previousFlags
    Pop-Location
}
