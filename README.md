# Runes

Runes is an experimental spatial cipher implemented as an independent Rust library. Core provides the fixed 9×9 spatial engine, an authenticated binary frame, and byte and file APIs. Lab exposes the raw spatial construction for research. The confidentiality of the spatial cipher remains an open research question.

**Known limitation of the current default.** In replicated end-to-end tests, an observer given two equal-length candidate files identified which was encrypted in 237/256 text challenges and 253/256 binary-image challenges. Each encryption used fresh nonce-derived secret grids and schedules. See the [full-system results](research/system-trial.md) for settings, uncertainty and the eight-grid comparison.

## Run the foundation

```sh
cargo test --locked --workspace
cargo run --locked --release -p runes-lab -- check
cargo run --locked --release -p runes-lab -- analyze
cargo run --locked --release -p runes-lab -- bench
cargo run --locked --release -p runes-lab -- wire-bench
```

[Runes Core](crates/runes-core/src/lib.rs) includes a runnable Rust example using public fixture seeds. Use `GridBank::forward` and `inverse` for a single explicit path, or `Schedule::forward` and `inverse` for independent walks at each position. Grid construction accepts explicit rows, raw word tapes or a ChaCha20 seed. [Runes Lab](crates/runes-lab) checks flanking with a separate stepwise walker, enumerates one-hop cycles and endpoints, and times grid setup, schedule generation and each direction of transformation.

## Try a single KIC message in Lab

Build the Rust walker with `cargo build --locked --release -p runes-lab`. From the repository root, run this example in a Node ES module. Send or store only `message`. The shared key is established beforehand.

```js
import { randomBytes } from 'node:crypto';
import { encrypt, decrypt } from './crates/runes-lab/instructions/kic.mjs';

const key = randomBytes(32);
const message = encrypt(Buffer.from('GOBLIN'), key);
console.log(message);
console.log(decrypt(message, key).toString()); // GOBLIN
```

Runes performs the spatial encryption. ChaCha20-Poly1305 encrypts the instructions and authenticates the ordered spatial output. Both Lab candidates scatter the protected instructions through one string. The example uses [Candidate A](specifications/kic.md), the full-program reference. The existing Core revision 2 file API uses its own research format.

To try [Candidate B](specifications/kic-b.md), import from `./crates/runes-lab/instructions/kic-b.mjs` instead. Its optional third encryption argument selects `identity`, `dictionary`, `aliases` or `combined`. Decryption takes the same two arguments for every mode. Both wire formats remain experimental. [Size and observer comparison](research/kic-comparison.md)

## Project record

| Document | What it contains |
|---|---|
| [Instruction notation v1](specifications/instruction-notation.md) | Text and binary instructions, deterministic indexing and instruction protection fixtures. |
| [Continuous regions and MSC proposal](specifications/region-msc-plan.md) | Review plan for region geometry, reversible endpoints, bias measurements, orthogonal hops, symbolic encoding and the proposed classification. |
| [One-setting and cardinal-finish trials](research/profile-trial.md) | Paired full-file results, exact endpoint analysis, an independent vector and replay commands for the separate Lab experiment. |
| [End-to-end file trials](research/system-trial.md) | Complete byte and file API tests on secret-shuffled grids, two-document confidentiality measurements, and a fresh-key replication. |
| [First position-prediction experiments](research/position-prediction.md) | Held-out endpoint results across five profiles, a fresh-key replication, paired hop and grid controls, and full-size file checks. |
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

## Using the authenticated byte and file APIs

Create a key with `generate_key(counter_path)` in a private local directory. Save the 32 bytes returned by `key.key_bytes()` in secret storage. For later encryption, reopen that same counter with `EncryptionKey::open(secret, counter_path)`. All encrypting processes for a key must use the same live counter on a filesystem that honors exclusive locks and durable flushes. Restoring a valid old counter can repeat nonces. Generate a fresh key and counter after a restore, a copy used for writing, or uncertainty about the last reservation. Other computers can decrypt with the key alone. For independent encryption on another computer, generate a separate key there.

Use `encrypt(plaintext, &key, &Configuration::default())` and `decrypt(&frame, key.key_bytes())` for bytes. Use `encrypt_file(input, output, &key, &config)` and `decrypt_file(input, output, key.key_bytes())` for files. Each frame occupies exactly 94 bytes plus twice the plaintext length. The default configuration accepts up to 8 MiB of plaintext per frame. File operations buffer bounded inputs in memory and publish completed output by renaming a temporary file in the destination directory. Keep plaintext output directories private.

The draft wire profile is available for evaluation. The [phase plan](specifications/review-and-plan.md) records the remaining durability, performance and independent review work. Runes Hash and Runes Protocol remain deferred.
