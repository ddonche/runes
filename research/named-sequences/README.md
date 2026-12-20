# Named sequences · functional verification

[Specification](../../specifications/named-sequences.md) · [Raw test output](results.txt) · [Example desktop preset](../../crates/runes-desktop/Shared%20steps.json)

The release run on Windows x64 passed 59 selected tests with no ignored cases. The count includes legacy compatibility checks and a process helper. This is a fixed checklist of functional behavior. It provides no population estimate or security assessment. The desktop transformation and preset functions were exercised in tests. The interactive Windows interface was not manually operated.

| Test scope | Observed behavior |
|---|---|
| [Core scheduling](../../crates/runes-core/src/runes/spatial.rs) | Checked 14 symbol paths against independently specified per-field results from seven raw values. Both shuffled and range sources replayed matching prefixes for 100 starts when distances consumed values faster. |
| [Integrated Lab](../../crates/runes-lab/tests/named_sequences.rs) | Two bindings handled 721-entry lists, multi-digit values and generated ranges. Incomplete rules, duplicate inputs, missing sources and malformed definitions failed validation. |
| [Desktop](../../crates/runes-desktop/src/tests.rs) | Reopened named presets, checked the bundled example and opened the packaged CLI fixture with default settings and the public key bytes 00 through 1F. |
| [CLI](../../crates/runes-cli/tests/cli.rs) | Separate processes exchanged binary data with two named sources covering all five fields. Missing rules and invalid values were rejected. |
| Existing checks | Included the default 8 MiB case, archived v1–v3 messages and cross-process exchanges with the historical Windows CLI for settings without named sources. |

## Reproduction

Use this checkout, locked dependencies and PowerShell 7. Extract the [original CLI ZIP](https://github.com/ddonche/runes/raw/33b98c0ab0b318b70f5037be064fc4ac46a4c783/dist/runes-windows-x86_64.zip) into a separate directory for the historical compatibility test. The Lab target checks the executable hash. The old [audit replay](../conformance-33b98c0/replay.ps1) is specific to its [audit checkout](https://github.com/ddonche/runes/tree/97b071f295dcf4d1070bd7621a9ad3a6a9c8c270).

```powershell
$env:RUNES_AUDIT_CLI = (Resolve-Path 'target/conformance-33b98c0/cli/runes.exe').Path
cargo test --offline --locked --release -p runes-cli -p runes-desktop -p runes-core -p runes-lab --lib --bins --test integrated --test cli --test integrated_desktop --test sequence_contract --test named_sequences -- --include-ignored --test-threads=1
```

The [packaged CLI fixture](../../crates/runes-core/tests/integrated-v3-named.txt) used a synthetic 32-byte key containing the integers 0 through 31 in order. Never use this fixture key for real data. The replacements below are test inputs. New encryptions have fresh salts, so compare recovered bytes.

```powershell
.\runes.exe encrypt -k public.key --source 'steps=1..8' --hops '@steps:literal' --distances '@steps:literal' --source 'trail=17,500,2,9000,43,1' --directions '@trail:17=2,500=4,9000=1,43=7' --text 'GOBLIN SAY HELLO' -o fixture.runes
.\runes.exe decrypt -k public.key -i fixture.runes
```

## Windows package SHA-256

| File | Digest |
|---|---|
| Desktop ZIP | `B6FBD471AAF0055246361BC76EE309B9643C21D1160FF50FDE93357902FC335D` |
| Desktop executable | `C55EA9234CC84BCACDABA07377B480EF95A2DB48C6855B7F64724882CE3B59A8` |
| CLI ZIP | `4780E7A56966ABC5D9B2C5D91AEB6E22F4A3E58DF9F6055766AC6C6E2CC79D9D` |
| CLI executable | `399933A6B57F33407A46D4797EE5446B0D9EB66EE577DCB0EA4452590B74E4FE` |
