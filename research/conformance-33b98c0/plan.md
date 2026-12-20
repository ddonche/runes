# Integrated Runes evaluation plan and conformance record

**Scope.** The [audit](README.md) precedes baseline designation. The [manifest](candidate.json) identifies the candidate at commit `33b98c0ab0b318b70f5037be064fc4ac46a4c783`. The material below records a functional preflight. Phase numbers refer to the requested evaluation order and are separate from the development phases in the original design.

## Execution record

The desktop, CLI and new [Runes Lab test target](../../crates/runes-lab/tests/integrated_desktop.rs) link the same `runes_core::runes` module. The packaged CLI was run in separate Windows processes. The desktop application tests exercised its Rust transform functions. The desktop executable was hash-checked against the extracted ZIP. The interactive UI was not operated during this review.

| Selected suite | Passed | Observed scope |
|---|---:|---|
| [Core internal tests](core-internals.txt) | 10/10 | Starting order, counter progression, seam crossing, line inversion, protected fields, dictionary inversion and rejection. Eight unrelated library tests were filtered out. One compatibility vector covers an older instruction record. |
| [Core public API](core-public.txt) | 9/9 | Default and custom messages, malformed and changed inputs, separate-process recovery, configuration rejection, arbitrary bytes and the 8 MiB default boundary. Includes a child-process helper counted once by the Rust runner. |
| [CLI and desktop](applications.txt) | 11/11 | Four CLI tests and seven desktop tests. Includes saved keys, files, pasted sequence parsing, preset migration and existing output preservation. |
| [Integrated Lab](lab.txt) | 4/4 | Locked default contract, historical fixture recovery, exact byte recovery and key rejection, two-way packaged CLI exchange. |

**Result.** All 34 selected test functions passed on the initial run and again during a separate replay. The linked logs record the initial run. The replay repeated the same checklist. These tests share code, keys and fixtures, so a population failure rate or confidence interval cannot be inferred. The logs include runner times for provenance only. None is a throughput benchmark.

The new Lab suite exercises three configurations, five inputs and one public compatibility key. The inputs are empty bytes, the ASCII phrase with spaces, multilingual text with CRLF, tabs, combining characters and trailing spaces, all 256 byte values, and a binary sequence containing NUL and invalid UTF-8. The configurations are the release default, a custom switching setup, and its continuous variant with a shuffled starting order. The custom case includes rectangular grids, two regions, multi-layer substitution, aliasing, dummies and padding. It is a coverage case, not a one-variable experiment.

The suite checks 15 recoveries and 15 wrong-key rejections, separately opens eight archived messages across revisions 1–3, and exchanges 15 additional messages with the hash-pinned packaged CLI. Five are CLI-to-Lab and ten are Lab-to-CLI. Each new encryption uses Core's normal randomness. Reproduction means matching the observed pass conditions. Newly encrypted strings need not be identical. The test key consists of the public fixture bytes 0 through 31. No user key or message is used.

## Reproduce on Windows x64

Use the checkout containing this audit and Lab addition. The original candidate commit alone predates the new test target. With PowerShell 7, the Rust MSVC toolchain and dependencies for the locked workspace cached locally, run from the repository root.

```powershell
pwsh -File research/conformance-33b98c0/replay.ps1
```

The [runner](replay.ps1) checks the pinned repository objects and distribution hashes, extracts both packages in a fresh directory, sets the CLI path for the release interoperability test and writes test logs under a unique `target/audit-*` directory. Preserve chosen runs separately before cleaning build output. It never replaces published findings. A mismatch stops the run. For a source-only check without the packaged CLI, use the following command. It leaves the release exchange test explicitly ignored.

```sh
cargo test --locked --release -p runes-lab --test integrated_desktop
```

The historical Lab commands `check`, `wire-bench`, `system-trial`, `profile-trial` and earlier notation adapters have separate purposes. They are excluded from integrated results. The earlier foundation's crate-root API is distinct from the module selected by this target.

## Five phases

### 1 · Correctness and interoperability

The preflight above provides initial evidence. Before reporting complete conformance, resolve D1–D4, repeat the release checks on another Windows installation and run the portable source suites on a second architecture. Record the exact target and toolchain. Use independent implementation verification only if an independently developed reader is available. Two applications linking the same library establish process compatibility.

For the next functional run, include empty and boundary inputs, every byte, invalid UTF-8, alternate Unicode spellings, line endings and binary files. Use the existing grid, sequence and pass fixtures. Require byte equality, matching configured counters and exact expected grid labels for hand-checked walks. Require rejected input to produce no recovered plaintext or replacement output. Archive any failing fixture before requesting a correction. A controlled-salt encryption replay remains unavailable through the current public API.

### 2 · Statistical analysis

Held outside this functional review. No new distribution or leakage study was designed or run. Statistical randomness and cryptographic security are separate claims.

### 3 · Component conformance

Check functionality through the actual integrated entry points. For each supported setting, record the configuration, expected behavior, observed behavior and exact recovery result. Use existing internal tests for intermediate values that the public API does not expose.

| Component | Functional acceptance criterion |
|---|---|
| Layout and arrangements | Checked dimensions, reproducible permutations, unique labels within each grid, correct inverse lookup and one-based controls |
| Region and switching | Correct complete-line flanking, seam crossing, starting region, label transfer and inverse order |
| Sequences | Fixed, repeated, shuffled and ranged sources follow the specified counters. A zero-distance hop is consumed. |
| Preprocessing | Each configured pass reverses to its exact input. Include overlapping entries, multi-layer token IDs, variable parsing, aliases, dummies, padding and no passes. |
| KIC and serialization | Extract and authenticate complete messages through the released decoder. Reconstruct configuration and endings from the string and key. Reject malformed records without releasing output. |

Record unavailable settings as unsupported. Do not replace the engine, disable mandatory protection or infer a component's security contribution from successful recovery.

### 4 · Cryptanalysis

Outside this review. No attack methodology, distinguishing experiment or security verdict is included.

### 5 · Performance and resource use

Proposed engineering measurements after the baseline decision. Use release builds of the integrated API. Measure the CLI separately when including startup and file I/O. Use the three documented Lab configurations and payload sizes 0, 64, 4,096, 65,536 and 1,048,576 bytes, plus the 8 MiB default boundary. Use identical versioned public test data across runs. Record rejected sizes and configurations without changing their settings.

- For each supported case use five untimed warm-ups and 30 timed repetitions across three fresh processes, ten per process. Time encryption and successful decryption separately with a monotonic clock. Validate recovery outside the timed interval. Record throughput in original MiB per second, latency, output bytes, Unicode character count and peak process working set. Report latency only for empty input. Keep file and in-memory results separate.
- For an engineering reference use the existing library implementation of ChaCha20-Poly1305 in a separate standard AEAD benchmark with unique nonces, the same byte buffers and explicit timing boundaries. Keep native binary and textual transfer costs separate. The reference is a throughput control only.
- For accounting, record the total encoded size. The public API has no instruction-size reporting interface. Report any specification-derived size as an estimate, identify its assumptions and leave actual internal costs unmeasured when unavailable. Do not instrument or alter Core without review.
- Keep individual observations. Report per-process median and range, overall median and interquartile range, failures, warm-up count and hardware details. With three processes label process-to-process uncertainty descriptive. Do not imply a precise population interval or generalize one machine to all platforms.

## Publication rules

Each accepted run gets a new directory and manifest with the implementation and Lab revisions, build flags, host, dependency lock, input identities, complete settings, sample counts, commands, raw rows, exclusions, failures and conclusions. Use public fixtures only. Record the original result before discussing any correction. A changed cipher or default needs a new review and separately identified run.

For the MSC paper, the [manual Jacket record](../jacket-cipher/README.md) documents line-preserving movement. The integrated application additionally requires computational preprocessing, derivation and authentication. The manual example alone does not demonstrate manual execution of the entire integrated format, an accepted classification, or increased security with scale.
