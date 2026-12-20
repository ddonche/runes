# PowerShell 7. Run from the evaluation checkout, which contains the added Lab tests.
$ErrorActionPreference = 'Stop'
$baseline = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'baseline.json') -Raw | ConvertFrom-Json
Push-Location (Join-Path $PSScriptRoot '../..')
try {
    $commit = git rev-parse "refs/tags/$($baseline.tag)^{commit}"
    if ($LASTEXITCODE -or $commit -ne $baseline.commit) { throw 'Unexpected or missing baseline tag' }
    $tree = git rev-parse "$commit^{tree}"
    if ($LASTEXITCODE -or $tree -ne $baseline.tree) { throw 'Unexpected baseline tree' }
    $paths = $baseline.frozen_paths
    git diff --quiet $commit -- @paths
    if ($LASTEXITCODE) { throw 'The implementation differs from the frozen baseline' }
    $extra = git ls-files --others --exclude-standard -- @paths
    if ($LASTEXITCODE -or $extra) { throw 'Check for untracked files in frozen paths' }
    foreach ($entry in $baseline.sha256.PSObject.Properties) {
        if ((Get-FileHash -LiteralPath $entry.Name).Hash -ne $entry.Value) { throw "Wrong file $($entry.Name)" }
    }
    $out = Join-Path $PWD.Path ("target/baseline-1-" + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $out | Out-Null
    Write-Output "Recording verification in $out"
    @(
        "baseline=$commit"
        "tree=$tree"
        "checkout=$(git rev-parse HEAD)"
        "lab_test_sha256=$((Get-FileHash -LiteralPath crates/runes-lab/tests/baseline_1_integrity.rs).Hash)"
        "runner_sha256=$((Get-FileHash -LiteralPath $PSCommandPath).Hash)"
        "powershell=$($PSVersionTable.PSVersion)"
        "utc=$((Get-Date).ToUniversalTime().ToString('o'))"
        (rustc -Vv)
        (cargo -V)
    ) | Set-Content -LiteralPath (Join-Path $out 'environment.txt')
    function Invoke-RunesIntegritySuite([string]$name, [string[]]$options) {
        $log = Join-Path $out "$name.txt"
        cargo test --locked --offline --release @options -- --exact --nocapture --test-threads=1 |
            Tee-Object -FilePath $log
        if ($LASTEXITCODE -or !(Select-String -LiteralPath $log -Pattern 'test result: ok. 1 passed; 0 failed;' -SimpleMatch -Quiet)) {
            throw "Expected one passing test for $name"
        }
    }
    $lab = @('-p','runes-lab','--test','baseline_1_integrity')
    Invoke-RunesIntegritySuite '01-settings' @('-p','runes-lab','--test','integrated_desktop','revision_three_desktop_defaults_are_pinned')
    Invoke-RunesIntegritySuite '02-default' ($lab + 'default_integrity')
    Invoke-RunesIntegritySuite '03-core' @('-p','runes-core','--test','integrated','authenticate_every_glyph_and_reject_malformed_messages')
    Invoke-RunesIntegritySuite '04-switching' ($lab + 'switching_integrity')
    Invoke-RunesIntegritySuite '05-cli' @('-p','runes-cli','--test','cli','failures_preserve_files_and_emit_no_plaintext')
    Invoke-RunesIntegritySuite '06-desktop' @('-p','runes-desktop','--bin','runes-desktop','tests::binary_file_round_trip_and_failed_decryption_do_not_overwrite_data')
} finally {
    Pop-Location
}
