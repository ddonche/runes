# Runes Experimental Baseline 1

**Frozen on 20 December 2026 at [`b40974f5f5e6d7e1b918cf3f23c6fc012003b40b`](https://github.com/ddonche/runes/commit/b40974f5f5e6d7e1b918cf3f23c6fc012003b40b)** under the [annotated Git tag `runes-experimental-baseline-1`](https://github.com/ddonche/runes/tree/runes-experimental-baseline-1). This is the named-sequence release. It supersedes the proposed designation of `33b98c0`. Earlier observations and corrections remain associated with their original revisions.

**Security evaluation remains open.** The results here verify authentication and integrity behavior on a fixed set of inputs. No statistical security evaluation was performed. No claim about confidentiality, forgery probability or distinguishability follows from this run.

## What is frozen

The [manifest](baseline.json) pins the commit, tree, paths, Windows package hashes, public fixture keys and configurations. The [integrated Rust API](../../crates/runes-core/src/runes/mod.rs) is the same one called by the desktop application. The applicable specification is [integrated v3](../../specifications/integrated-v3.md) with [v2 landing labels and protected endings](../../specifications/integrated-v2.md) and the [named-sequence extension](../../specifications/named-sequences.md).

The tag identifies the exact source and Windows binaries. The evaluation checkout adds only documentation, public fixtures, verification records and a Lab integration test. No cipher code, product features, existing Lab commands, package contents or dependencies changed. Any subsequent cipher correction requires review and a separate revision. Keep this tag fixed.

The default uses one region of 3 × 3 grids with 9 × 9 cells each, continuous movement, a shuffled starting-grid cycle, 1–4 hops per spatial symbol, directions 1–8 and distances 1–4,294,967,295. The passes use EnglishV1 variable substitution and four representations. There are no named sources in the default. For the second **integrity check** only, the movement setting changes to `Switch(ShuffledGrids)`. No other field changes.

## Run 001 · authentication and integrity verification

The [Lab test](../../crates/runes-lab/tests/baseline_1_integrity.rs) calls `runes_core::runes::{encrypt, decrypt}`. Core supplies fresh randomness through its normal API. Six public synthetic fixtures were checked once per configuration. They comprise an English sentence, multilingual UTF-8, repeated text, [256 fixed random bytes](fixtures/random.bin), 256 zero bytes and a [16 × 16 binary grayscale image](fixtures/gradient.pgm). The random byte fixture was sampled once using the system random generator and archived. It serves as an input file only.

Each accepted result required exact byte equality. Each negative case required `Err(Error::InvalidCiphertext)` from the public API. Separate checks used the wrong key, replaced the last glyph with a different alphabet glyph, removed that glyph, or appended one glyph. An error alone does not identify which internal check rejected a message.

| Lab result | Exact recovery | Wrong key rejected | Change rejected | Truncation rejected | Append rejected |
|---|---:|---:|---:|---:|---:|
| [Default, first](run-001/02-default.txt) | 6/6 | 6/6 | 6/6 | 6/6 | 6/6 |
| [Switching, second](run-001/04-switching.txt) | 6/6 | 6/6 | 6/6 | 6/6 | 6/6 |

All 12 recoveries and 48 rejection assertions passed. These are related checks on six fixed inputs. They are insufficient for population estimates or statistical uncertainty intervals. Raw records contain input hashes and every Boolean outcome. The test does not output ciphertext samples or collect distribution measurements.

The [default settings check](run-001/01-settings.txt) passed before encryption. The existing [Core integrity test](run-001/03-core.txt) also passed its replacement and truncation assertions across a complete short message. The [CLI](run-001/05-cli.txt) and [desktop](run-001/06-desktop.txt) tests passed their file preservation checks. The desktop test exercised its Rust functions without operating the Windows interface. These supporting checks are separate from the Lab counts.

## Outstanding security research requirements

All items below remain **unperformed** for this baseline. No earlier candidate results are imported.

- Overall and positional character distributions, Shannon entropy and chi-squared measurements.
- Serial correlation, periodicity and repeated ciphertext sequences.
- Repeated encryption of identical plaintext under a reused key with fresh salts, and comparisons across different keys.
- Ciphertext length distributions and length leakage.
- Large populations for all six requested data categories, uniform random controls and statistical uncertainty.
- Default-profile security evaluation followed by controlled comparisons of alternative profiles and individual mechanisms.

The functional checks do not satisfy these outstanding requirements. No statistical conclusions or proposed cipher corrections are recorded.

## Reproduce the integrity checks

Use a checkout containing this record and the baseline tag, PowerShell 7, Rust and cached locked dependencies. The tag itself predates the verification files. The [run environment](run-001/environment.txt) records the baseline checkout, compiler, host and hashes of the added test and script. The original run used those files in the working tree at the tagged commit.

```powershell
pwsh -File ./research/baseline-1/verify.ps1
```

The [runner](verify.ps1) verifies the tag target, frozen paths and file hashes before invoking six exact test names in release mode. Each invocation must run exactly one test. It writes to a fresh directory under `target` and leaves the archived [run logs](run-001/) intact. Compare the pass conditions and fixture digests. Redistributed checkouts may differ in source line endings, and run times can change.
