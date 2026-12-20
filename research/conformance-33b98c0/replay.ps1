# Run from the audit checkout with PowerShell 7 and the locked dependencies cached.
$ErrorActionPreference = 'Stop'
$candidate = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'candidate.json') -Raw | ConvertFrom-Json
$previousCli = $env:RUNES_AUDIT_CLI
Push-Location (Join-Path $PSScriptRoot '../..')
try {
    foreach ($entry in $candidate.git_objects.PSObject.Properties) {
        $object = git rev-parse "HEAD:$($entry.Name)"
        if ($LASTEXITCODE -or $object -ne $entry.Value) { throw "Unexpected source for $($entry.Name)" }
        git diff --quiet HEAD -- $entry.Name
        if ($LASTEXITCODE) { throw "Local edits in $($entry.Name)" }
    }
    $run = Join-Path $PWD.Path ("target/audit-" + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $run | Out-Null
    Write-Output "New run directory $run"
    $artifacts = @(
        @('dist/runes-windows-x86_64.zip', 'cli', 'runes.exe'),
        @('dist/Runes-Desktop-windows-x86_64.zip', 'desktop', 'Runes.exe')
    )
    foreach ($artifact in $artifacts) {
        $archive, $app, $name = $artifact
        if ((Get-FileHash -LiteralPath $archive).Hash -ne $candidate.sha256.$archive) { throw "Wrong archive $archive" }
        $folder = Join-Path $run $app
        Expand-Archive -LiteralPath $archive -DestinationPath $folder
        $binary = Join-Path $folder $name
        $field = "${app}_exe"
        if ((Get-FileHash -LiteralPath $binary).Hash -ne $candidate.sha256.$field) { throw "Wrong binary $app" }
        if ($app -eq 'cli') { $env:RUNES_AUDIT_CLI = $binary }
    }
    $envInfo = @(
        (Get-Date -AsUTC -Format 'o')
        (git rev-parse HEAD)
        (Get-FileHash -LiteralPath crates/runes-lab/tests/integrated_desktop.rs).Hash
        (rustc -Vv)
        (cargo --version)
    )
    Set-Content -LiteralPath (Join-Path $run 'environment.txt') -Value $envInfo
    function Invoke-RunesConformanceTest([string]$logName, [string[]]$options) {
        $log = Join-Path $run "$logName.txt"
        cargo test --offline --locked --release @options 2>&1 | Tee-Object -FilePath $log
        if ($LASTEXITCODE) { throw "Failed suite $logName" }
    }
    Invoke-RunesConformanceTest 'core-internals' @('-p','runes-core','--lib','runes::','--','--test-threads=1')
    Invoke-RunesConformanceTest 'core-public' @('-p','runes-core','--test','integrated','--','--test-threads=1','--include-ignored')
    Invoke-RunesConformanceTest 'applications' @('-p','runes-desktop','-p','runes-cli','--','--test-threads=1')
    Invoke-RunesConformanceTest 'lab' @('-p','runes-lab','--test','integrated_desktop','--','--include-ignored','--test-threads=1')
} finally {
    $env:RUNES_AUDIT_CLI = $previousCli
    Pop-Location
}
