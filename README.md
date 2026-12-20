# Runes

**[Download Runes Desktop for Windows x64](https://github.com/ddonche/runes/raw/refs/heads/main/dist/Runes-Desktop-windows-x86_64.zip)** · [Quick Start](crates/runes-desktop/Quick%20Start.txt)

Extract the ZIP and double-click **Runes.exe**. No installer, terminal or development tools are required.

1. Select **New key** to generate and save a key, or **Import key** to open an existing one.
2. In **Text**, type a message and select **Encrypt text**, then **Copy**. To try decryption, select **Use as input** and **Decrypt text**.
3. For a file, drag it into the window or use **Files → Browse files**. Choose the action and a new destination.

The default settings are ready to use. **Advanced settings** lets you save and load presets, change grids and movement, and arrange dictionary and preprocessing passes. The recipient needs only the complete ciphertext and the matching key. Keep the key file private and backed up. The current plaintext limit is 8 MiB, with additional Core work limits for expensive configurations.

**[Runes Experimental Baseline 1](research/baseline-1/README.md)** freezes the integrated cipher at [`b40974f`](https://github.com/ddonche/runes/tree/runes-experimental-baseline-1). The record includes the exact settings, verification logs and outstanding security evaluation. The designation identifies the implementation under review and makes no security claim.

The earlier [integrated Core audit](research/conformance-33b98c0/README.md), [candidate configuration](research/conformance-33b98c0/candidate.json) and [test plan and logs](research/conformance-33b98c0/plan.md) cover desktop revision `33b98c0`. The [scope clarification and sequence checks](research/sequence-scope/README.md) update the requirements following that audit.

**Named sequences** are available in Advanced settings → Grids & movement. Define a list or generator once, then select it for any combination of fields. Each field has its own interpretation and timing. See [how named sequences work](specifications/named-sequences.md). Messages using this option require an updated reader. The default settings are unchanged.

**Upgrading** — Keep your keys. The desktop and CLI open both earlier integrated message formats. Use the update on both computers for new messages. Desktop presets convert their grid numbering automatically. For older CLI configurations and Rust code, add one to each explicit starting or switching grid number. Lists now repeat in order.

Runes is an experimental spatial cipher. Its confidentiality remains an open research question. The desktop and command-line programs both call the [integrated Rust Core](crates/runes-core/src/runes/mod.rs) directly and share the same 32-byte key files and authenticated message format.

## For developers

Build the Windows desktop application with `cargo build --locked --release -p runes-desktop`. For the standalone ZIP, run `pwsh -File crates/runes-cli/package-windows.ps1 -Desktop` from the repository root on Windows with the MSVC toolchain. The script links the C runtime statically and writes the archive to `target/`. The desktop and CLI packages both use the filename `Runes.exe` on Windows. Extract them into separate folders.

### Command line and automation

[Download Runes for Windows x64](dist/runes-windows-x86_64.zip) · [CLI guide and configuration examples](crates/runes-cli/CLI.md)

Extract the ZIP and open PowerShell in the extracted folder. The executable contains the integrated Rust Core and English dictionary. Keep the generated key to open future messages.

```powershell
.\runes.exe keygen -o shared.key
.\runes.exe encrypt -k shared.key --text 'GOBLIN' -o note.runes
.\runes.exe decrypt -k shared.key -i note.runes
```

Build from source with `cargo build --locked --release -p runes-cli`. On Windows, `pwsh -File crates/runes-cli/package-windows.ps1` builds the standalone x64 executable with the static C runtime and writes the ZIP to `target/`. Run the separate-process checks with `cargo test --locked -p runes-cli`.

## Use Runes Core

Run the [example](crates/runes-core/examples/runes.rs) from the repository root. It generates a temporary key, prints one ciphertext, opens it and checks the original bytes.

```sh
cargo run --locked --release -p runes-core --example runes -- GOBLIN
```

In an application, use the same shared secret at both ends.

```rust
use runes_core::runes::{decrypt, encrypt, Configuration};

fn round_trip(bytes: &[u8], key: &[u8; 32]) -> Result<Vec<u8>, runes_core::Error> {
    let message = encrypt(bytes, key, &Configuration::default())?;
    decrypt(&message, key)
}
```

The default uses a continuous 27×27 region of nine independently seeded 9×9 grids. Runes shuffles grids 1–9 once per message and repeats that starting order. Each spatial symbol advances the starting sequence one place and gets 1–4 hops, eight possible directions and distances from 1 through 2³²−1. A walk crosses internal seams and flanks at the ends of the full row, column or finite diagonal. The spatial ciphertext contains the symbols occupying the landing cells. The [integrated message format](specifications/integrated-v3.md) keeps the starting sequence instructions and ending grids inside the encrypted record.

Runes encrypts the data spatially. A fresh 19-byte salt and the shared key reproduce the grid shuffles, starting order, walks, preprocessing choices and instruction placement using separate HKDF-SHA256 roles. ChaCha20-Poly1305 encrypts the configuration and packed ending-grid identifiers. Its associated data binds the format context, salt, embedded length and ordered spatial ciphertext. The receiver authenticates the record before interpreting it or reversing any walk. Preserve the exact UTF-8 string.

### Configuring the cipher

The configuration is needed only at encryption. This example selects two regions of six rectangular grids each and uses repeating directions and distances. Grid numbers run from 1 to 12 across both regions. The example also shows a custom UTF-8 and binary dictionary and a second pass matching the first two new token IDs.

```rust
use runes_core::runes::{Configuration, Dictionary, Layout, Movement, Pass, Sequence, Tokenization};

let config = Configuration {
    layout: Layout { width: 9, height: 12, columns: 3, rows: 2, regions: 2 },
    movement: Movement::Continuous,
    start: Sequence::ShuffledGrids,
    hops: Sequence::Repeat(vec![7, 3, 4, 1, 2]),
    directions: Sequence::Repeat(vec![1, 2, 5, 4, 6, 3, 7, 8]),
    distances: Sequence::Repeat(vec![1, 17, 2, 5, 500]),
    passes: vec![
        Pass::Substitute {
            dictionary: Dictionary::Bytes(vec![
                b"str".to_vec(), b"ing".to_vec(), "こんにちは".as_bytes().to_vec(), vec![0, 255],
            ]),
            selection: Tokenization::Longest,
        },
        Pass::Substitute {
            dictionary: Dictionary::Tokens(vec![vec![256, 257]]),
            selection: Tokenization::Longest,
        },
        Pass::Representations(128),
        Pass::Dummies { one_in: 8 },
        Pass::PadTo(32),
    ],
};
```

- Starting grid and hop count advance per spatial symbol. Direction, distance and optional `Movement::Switch` grid selections advance per hop across symbol boundaries. Each can be fixed, generated from a range, repeated or shuffled once and repeated. Directions 1–8 are clockwise from north. Zero distance consumes the hop. Switching carries the current ID into the selected arrangement before moving.
- The default [English vocabulary](crates/runes-core/src/runes/english-v1.txt) has 1,510 ordered entries plus seven whitespace and punctuation patterns. Variable tokenization chooses among all matching prefixes and the literal. Longest-match mode takes the longest available sequence. Literals preserve all 256 byte values. New IDs start at the preceding vocabulary size. Passes reverse in last-to-first order.
- Each representation adds a multiple of the preceding vocabulary size to a token ID. The default offers four choices. Dummy and padding passes each reserve their own removable ID. The number of grid digits adapts to the vocabulary and grid area. The visible alphabet always has 81 glyphs.
- The default emits three landing symbols per token and packs two ending-grid numbers per protected byte. Custom settings and dictionary contents travel inside the protected instructions. Tokenization and padding affect the visible message length.
- Core uses checked 64-bit vocabulary arithmetic and resource budgets. A single call permits up to 8 MiB of input, 8,388,608 total grid cells, 8 MiB of serialized configuration, 16,777,215 bytes of protected instructions including the tag, 67,108,864 output glyphs and 67,108,864 hops. Intermediate token, dictionary, path and work budgets can reduce the effective input limit. Invalid configurations and over-budget encryption return an error. Opening rejects malformed or unauthenticated messages.

Run `cargo test --locked -p runes-core --test integrated` for [end-to-end checks](crates/runes-core/tests/integrated.rs), including recovery in a new process. The separate revision 2 frame and Lab research formats retain their own APIs and fixtures.

**Known limitation of the revision 2 default.** In replicated end-to-end tests, an observer given two equal-length candidate files identified which was encrypted in 237/256 text challenges and 253/256 binary-image challenges. Each encryption used fresh nonce-derived secret grids and schedules. See the [full-system results](research/system-trial.md) for settings, uncertainty and the eight-grid comparison.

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

## Using the revision 2 byte and file APIs

Create a key with `generate_key(counter_path)` in a private local directory. Save the 32 bytes returned by `key.key_bytes()` in secret storage. For later encryption, reopen that same counter with `EncryptionKey::open(secret, counter_path)`. All encrypting processes for a key must use the same live counter on a filesystem that honors exclusive locks and durable flushes. Restoring a valid old counter can repeat nonces. Generate a fresh key and counter after a restore, a copy used for writing, or uncertainty about the last reservation. Other computers can decrypt with the key alone. For independent encryption on another computer, generate a separate key there.

Use `encrypt(plaintext, &key, &Configuration::default())` and `decrypt(&frame, key.key_bytes())` for bytes. Use `encrypt_file(input, output, &key, &config)` and `decrypt_file(input, output, key.key_bytes())` for files. Each frame occupies exactly 94 bytes plus twice the plaintext length. The default configuration accepts up to 8 MiB of plaintext per frame. File operations buffer bounded inputs in memory and publish completed output by renaming a temporary file in the destination directory. Keep plaintext output directories private.

The draft wire profile is available for evaluation. The [phase plan](specifications/review-and-plan.md) records the remaining durability, performance and independent review work. Runes Hash and Runes Protocol remain deferred.
