# Build from the locked workspace and bundle the runtime, guide and dependency notices.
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
    cargo build --locked --release --target $target -p runes-cli
    if ($LASTEXITCODE) { throw 'Windows build failed' }
    $metadata = cargo metadata --locked --format-version 1 --filter-platform $target | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cannot collect dependency metadata' }
    $licenses = foreach ($package in $metadata.packages) {
        if (!$package.source) { continue }
        $folder = Split-Path -Parent $package.manifest_path
        $files = Get-ChildItem -LiteralPath $folder -File | Where-Object Name -Match '^(LICENSE|COPYING|NOTICE)'
        if ($package.name -eq 'ring') {
            $files = @($files) + @(Get-ChildItem -LiteralPath (Join-Path $folder 'src/polyfill/once_cell') -Filter 'LICENSE*')
        }
        foreach ($file in $files) {
            "===== $($package.name) $($package.version) / $($file.Name) ====="
            Get-Content -LiteralPath $file.FullName -Raw -Encoding UTF8
        }
    }
    $notices = Join-Path $metadata.target_directory 'THIRD-PARTY.txt'
    Set-Content -LiteralPath $notices -Value $licenses -Encoding UTF8
    $archive = Join-Path $metadata.target_directory 'runes-windows-x86_64.zip'
    $files = @(
        (Join-Path $metadata.target_directory "$target/release/runes.exe"),
        (Join-Path $PSScriptRoot 'CLI.md'),
        (Join-Path $PSScriptRoot 'example.json'),
        $notices
    )
    Compress-Archive -LiteralPath $files -DestinationPath $archive -Force
    Get-FileHash -LiteralPath $archive -Algorithm SHA256
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $previousFlags
    Pop-Location
}
