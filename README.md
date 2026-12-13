# Runes

Runes is an experimental spatial cipher implemented as an independent Rust library. Phase 1 provides a fixed 9×9 spatial engine and a companion research toolkit. Its output is unauthenticated. No security level has been established.

## Run the foundation

```sh
cargo test --locked --workspace
cargo run --locked --release -p runes-lab -- check
cargo run --locked --release -p runes-lab -- analyze
cargo run --locked --release -p runes-lab -- bench
```

[Runes Core](crates/runes-core/src/lib.rs) includes a runnable Rust example using public fixture seeds. Use `GridBank::forward` and `inverse` for a single explicit path, or `Schedule::forward` and `inverse` for independent walks at each position. Grid construction accepts explicit rows, raw word tapes or a ChaCha20 seed. [Runes Lab](crates/runes-lab) checks flanking with a separate stepwise walker, enumerates one-hop cycles and endpoints, and times grid setup, schedule generation and each direction of transformation.

## Project record

| Document | What it contains |
|---|---|
| [The Jacket Cipher](research/jacket-cipher/README.md) | The original grid photograph, transcription, memorized distance key, independent grid/key rotation and two verified examples. |
| [Original design](specifications/original-design.txt) | The complete supplied design and technical addendum. |
| [Runes Core draft](specifications/core-draft.md) | The corrected spatial primitive, deterministic parameter generation, encoding, proposed authenticated byte format and resource limits. |
| [Reference vectors](specifications/reference-vectors.md) | Fixed 9×9 foundation vectors, including a seeded multi-grid frame, plus the earlier 6×6 example and reduced controls. |
| [Review and phased plan](specifications/review-and-plan.md) | Open decisions, phase gates, correctness tests, benchmarks and cryptanalysis objectives. |
| [Project conversation](research/project-conversation.md) | The design discussion, worked examples, corrections, terminology sources and project transfer history in chronological order. |
| [Visible alphabet discussion](research/visible-alphabet-discussion.txt) | Historical discussion of printable ciphertext. The foundation adds @ for a total of 81 unique grid characters. |

## The 9×9 foundation

Each seeded arrangement contains the same 81 characters exactly once. In canonical index order:

```text
ABCDEFGHIJKLMNOPQRSTUVWXYZ
abcdefghijklmnopqrstuvwxyz
0123456789
!#$%&*+-=?@
§£¥ÆØÞæø
```

Raw symbol traces use those characters directly. The byte interface encodes every byte as two base-81 digits, preserving arbitrary text, whitespace and binary files.

Locate each input symbol and follow the direction and distance assigned to that occurrence. **Flanking** wraps from the last square of the current finite row, column or diagonal to its first square. On the canonical 9×9 grid the southeast line through R contains just H and R. From R, one southeast step lands on H.

One move on one grid suffices for the fundamental operation. Keyed profiles can vary the arrangement, direction, distance and number of hops for each position. Between grids, carry the current symbol ID and find it in the next arrangement. Each position has its own schedule, including repeated occurrences of the same input. Research claims must identify the profile and account for those separate schedules.

## Where work resumes

Phase 2 requires review of the key and nonce lifecycle, authentication and the ciphertext format. Phase 1 accepts explicit research seeds for each role. F3 tests the scheduled spatial payload using independently derived fixture seeds. The authenticated frame remains a design vector. Runes Hash and Runes Protocol are outside these initial phases.
