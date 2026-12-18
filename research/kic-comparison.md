# KIC Lab comparison · compact instructions and symbolic preprocessing

Candidate B reduced the generated profile's fixed overhead from **421 to 48 glyphs**. It reproduced Candidate A's ordered spatial output in all 1,920 matched comparisons. Switching to the compact format alone retained the observer's advantage on repeated input. Giving the same token several possible encodings reduced that advantage in both runs. [Full measurements](kic-comparison.csv) · [Candidate A](../specifications/kic.md) · [Candidate B](../specifications/kic-b.md)

## Transmission size

| Input | Bytes | A | B literal or aliases | B dictionary or combined |
|---|---:|---:|---:|---:|
| Empty | 0 | 421 | 48 | 48 |
| GOBLIN | 6 | 433 | 60 | 60 |
| string | 6 | 433 | 60 | 52 |
| Repeated note | 312 | 1,045 | 672 | 600 |
| Pattern-rich text | 312 | 1,045 | 672 | 460 |
| Repeated 00 or 52 hex | 312 | 1,045 | 672 | 672 |
| Synthetic binary, primary mean | 312 | 1,045 | 672 | 671.97 |

Counts are displayed glyphs. For the repeated note in the primary sample, the mean UTF-8 sizes were 1,147.04 bytes for A, 738.18 for B literal, and 658.87 for B combined. The 88.6% reduction applies to fixed overhead. The six-byte GOBLIN example still spends 48 of 60 glyphs on salt and protected instructions.

B derives the eight 32-byte seeds from the key and salt. It embeds a three-byte encrypted description plus the tag. This works because every implementation of the trial knows the exact profile definition. A can carry custom layouts and sequences. The receiver needs only the message and shared key for either format.

Dictionary matches change alignment. For example, the six bytes of `string` become two tokens and four spatial positions. The cost is observable content-dependent length. An observer choosing between the two 312-byte text fixtures can identify the dictionary-encoded input from length alone. Aliases preserve length and change which digits reach the walker. Neither technique pads a message.

## Which positions hold protected instructions?

The table reports frequency-based balanced accuracy in percent, primary / replication. Chance is 50%. Each prediction uses the number of times the visible glyph occurs in the same message body. The target includes the authentication tag in the protected class.

| Input | A | B literal | B dictionary | B aliases | B combined |
|---|---:|---:|---:|---:|---:|
| All zero | 53.50 / 53.79 | 53.51 / 53.90 | 53.16 / 53.95 | 49.96 / 49.53 | 49.72 / 50.31 |
| Repeated byte 82 decimal | 53.58 / 53.46 | 53.55 / 53.31 | 53.92 / 53.49 | 49.58 / 49.40 | 50.44 / 49.92 |
| Repeated note | 50.61 / 50.43 | 50.58 / 50.37 | 49.50 / 50.11 | 50.08 / 50.63 | 49.73 / 49.75 |
| Pattern-rich text | 50.85 / 51.03 | 51.82 / 51.64 | 50.51 / 50.27 | 49.85 / 49.64 | 50.38 / 51.02 |
| Synthetic binary | 49.98 / 50.03 | 49.51 / 50.00 | 49.43 / 49.47 | 50.09 / 49.94 | 50.43 / 50.07 |

The original A-only experiment also replayed at 53.385% and 53.527% on zeros. The A column above uses fresh fixtures matched to B. In the replication on zeros, B literal measured 53.903 ± 0.865 percentage points and B aliases measured 49.531 ± 0.884. B has only 24 protected slots per message compared with 393 for A, so each held-out message supplies fewer observations of that class. See the CSV for all margins and the second observer, which uses glyph identity alone.

### Why repeated input matters

Zero produces two ID 0 digits. Byte 82 produces two ID 1 digits. Each occurrence gets its own schedule, but one message uses the same three arrangements throughout. A repeated ID therefore begins from a small set of locations. The distribution of its ending cells can be uneven within that message even when the favored locations vary across messages.

We measured this concentration independently of placement. For n spatial digits and per-cell counts c, the fraction of distinct position pairs with equal digits is Σ c(c−1) / (n(n−1)). The independent uniform reference is 1/81, about 1.235%. On all-zero data the matched A and B literal outputs measured 1.386% and 1.397% across the two runs. Repeated byte 82 gave 1.394% and 1.395%. With aliases, zero gave 1.240% and 1.239%. This diagnostic uses the evaluator's true cell labels. The observer sees only the mixed body.

The dictionary cannot match either repeated-byte fixture. Under the same alias stream the combined and alias-only digit sequences for zeros are identical. Each tested mode uses a distinct salt, which accounts for sampling variation between equivalent treatments. The repeated nonzero control and the cell measurements support a repetition effect. This comparison leaves the contributions of individual hop counts, grid reuse and flanking geometry unresolved.

These trials measured classification of individual positions. They establish neither key recovery nor statistical indistinguishability. The pattern-rich text still produced a 51.02% replication score for combined mode. Its primary result was 50.38%. The differences warrant keeping both formats experimental.

## Method and replay

The [comparison script](../crates/runes-lab/instructions/compare-kic.mjs) runs 2 studies × 5 input families × 192 fixtures × 5 arms = 9,600 complete encryptions. Each input is 312 bytes. Both texts are repeated ASCII phrases defined in the script. The binary fixture concatenates SHA-256 outputs and takes the first 312 bytes. All synthetic keys, salts and binary draws use the script's public study, input, index and role labels. They are reproducibility fixtures.

Each fixture uses the same input and shared key with distinct salts across arms. To isolate representation, A explicitly serializes the grid and schedule seeds B literal derives. The harness checks the actual ending-cell arrays for equality. The other B modes get fresh derived grids and walks. Each study opens the first message of each input and arm, and the separate tests cover arbitrary binary input, malformed records, authentication and inverse token expansion.

Train separately on the first 64 messages of each study, input and arm. Score the remaining 128. Both observers use the [same scoring code](../crates/runes-lab/instructions/observer.mjs) as the A replay. Exclude the public salt and exclude A's length metadata from target labels. The frequency feature counts the entire body including length slots. For each feature, predict the class with the higher class-normalized training frequency, breaking ties toward cells. Average both class recalls per message. Margins are 1.96 sample standard errors across held-out messages conditional on training. They omit training variation and multiple-comparison adjustment.

Run from the repository root. These measurements used Node 24.5.0 and Cargo 1.96.0 on Windows. The two comparison commands each print 25 data rows and a header.

```sh
cargo build --locked --release -p runes-lab
node --test crates/runes-lab/instructions/notation.test.mjs crates/runes-lab/instructions/kic.test.mjs crates/runes-lab/instructions/kic-b.test.mjs
node crates/runes-lab/instructions/compare-kic.mjs primary
node crates/runes-lab/instructions/compare-kic.mjs replication
node crates/runes-lab/instructions/kic-trial.mjs KIC-A-study
node crates/runes-lab/instructions/kic-trial.mjs KIC-A-replication
```
