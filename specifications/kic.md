# Runes Key-in-Cipher

**Candidate A, approved as the Lab research reference.** One encryption returns one continuous string. Decryption takes that string and a shared 32-byte secret key. The message carries every grid seed, sequence definition and binding needed to reconstruct the spatial walks. The key itself stays with the participants. The placement algorithm and serialization below are experimental choices awaiting approval. [Candidate B](kic-b.md) studies compact instructions alongside this reference. [Comparison](../research/kic-comparison.md)

## How the message works

1. Generate fresh [RINS v1](instruction-notation.md) instructions. For this trial the layout has three independently shuffled 9×9 grids in one region. Separate generated sources select the starting grid, 1–4 hops per position, the grid and direction for each hop, and distances from 1 through 4,294,967,295. Every grid selection can repeat. These ranges identify this experiment.
2. Apply the configured reversible preprocessing, then encode and walk each position. This trial uses the identity pass and Core's two base-81 digits per byte, including for arbitrary binary input. A future approved [R4 pass](region-msc-plan.md#r4-reversible-pre-encryption-symbolic-transformation-passes) must carry the information needed to invert it inside the encrypted instructions. Undo passes in reverse order after the inverse walks.
3. Record each ending cell in its final grid as a single digit `9y+x`. In switch mode the final grid is already specified by the last hop. Each grid change carries the current symbol ID, including when the distance is zero. A single-grid continuous walk uses its selected region. A tiled continuous walk can cross seams depending on its starting cell, so this trial rejects that case pending an explicit full endpoint representation.
4. Serialize the program once. Encrypt only those bytes with ChaCha20-Poly1305. Authenticate the public bootstrap, hidden length and ordered spatial digits with the same tag. Embed the protected instructions and tag at keyed positions, then fill unused positions in order with the ending-cell digits. Render every digit using the [Core alphabet](../README.md#the-99-foundation).
5. On opening, recover placement from the message and key. Extract the protected instructions and collect the remaining digits in order as associated data. Verify the tag before parsing any instruction or running the walker. Reconstruct each final grid, read the symbol at its recorded cell, undo the hops last to first with opposite directions and decode the original bytes.

For example, byte `01` encodes to IDs 0 and 1. The [example instructions](../crates/runes-lab/instructions/example.rins) give local ending cells 69 and 42. Removing the embedded material from the test message leaves those exact two digits in that order. The [test vector](../crates/runes-lab/instructions/kic.test.mjs) fixes the entire string and checks the AEAD plaintext separately.

## Candidate A choices for review

**Bootstrap and keys.** A fresh 19-byte random salt occupies the first 24 glyphs. The body contains no public instruction marker. Derive two 32-byte keys via HKDF-SHA256 with the shared secret as input key material, that salt, and the ASCII info strings `RunesLab/KIC-A/placement` and `RunesLab/KIC-A/instructions`. The first 12 salt bytes are the AEAD nonce under the per-message instruction key. A repeated salt under one secret repeats both the key and nonce. Only synthetic tests supply controlled salts. Candidate selection is implicit in the Lab API.

**Serialization.** Number the 81 glyphs from zero. For arbitrary byte fields use consecutive blocks of up to 19 bytes. Treat each block of b bytes as a big-endian unsigned integer, writing exactly the smallest d base-81 digits with 81ᵈ ≥ 256ᵇ, most significant first with leading zeros. Reject decoded values ≥ 256ᵇ. Full blocks use 24 digits. Cell digits use the alphabet directly. Preserve the exact UTF-8 string without whitespace or normalization.

**Placement.** Let N be the body length in glyphs. Start with a pool of indices 0 through N−1. Read successive little-endian u32 words from HMAC-SHA256 under the placement key over `u32LE(N) || u32LE(counter)`, starting at counter zero, using eight words per digest. For m positions remaining, discard words ≥ 2³² − (2³² mod m). Select pool entry `word mod m`, replace it with the last entry, and shrink the pool. Each position is selected at most once.

The first four draws carry the encoded three-byte little-endian length L of the encrypted program including its 16-byte tag. This length is placement metadata. It can be extracted before any instruction is known. The next draws carry the packed L bytes. All remaining positions carry the ordered Runes ciphertext. Empty input has zero spatial positions. The salt, total length and the algorithm are public. The fixed trial profile exposes the exact byte count through `(glyphs − 421) / 2`.

**Authentication.** AEAD associated data is ASCII `RunesLab/KIC-A/` followed by the salt, the three length bytes, and all ordered spatial digits as single bytes. The encrypted bytes are canonical RINS. The tag covers these inputs. Fixed widths, canonical packing and deterministic placement uniquely reconstruct the transmitted string from the authenticated fields and key. Any change must either fail decoding or change the authenticated inputs or tag. The tests exercise every single-glyph position, truncation, appended data, changed key and reordered cells. The Lab parser has data-dependent timing and performs bounded extraction before verification.

**Scope.** The Node adapter passes resolved instructions and data over local pipes to Rust Core through `runes-lab kic-walk`. It supports up to 32 grids, 2²⁰ spatial digits, 2²³ hops and 2²¹ total glyphs. The generated profile adds 421 glyphs to twice the input byte count. For example, six bytes of `GOBLIN` produce 433 glyphs. The older RIPA component fixture and Core revision 2 frame have their own test vectors.

## Can an observer tell the symbols apart?

The within-message frequency test found a repeatable difference on all-zero data. An observer given only the visible message achieved **53.39% and 53.53% balanced accuracy** at classifying individual positions as protected instructions or spatial ciphertext. Chance is 50%. This measures individual guesses, without reconstructing the instruction set or recovering plaintext.

| 312-byte input | Glyph identity | Frequency in message | Replicated identity | Replicated frequency |
|---|---:|---:|---:|---:|
| Repeated note | 50.039 ± 0.294 | 50.261 ± 0.285 | 50.120 ± 0.269 | 50.312 ± 0.284 |
| Synthetic binary | 49.971 ± 0.281 | 50.321 ± 0.289 | 50.050 ± 0.294 | 50.101 ± 0.302 |
| All zeros | 49.997 ± 0.352 | 53.385 ± 0.348 | 50.074 ± 0.318 | 53.527 ± 0.302 |

Each column reports percentage points with approximate 95% margins across 128 held-out messages, conditional on 64 training messages per input type per run. Each message has its own fixture key, salt, grid seeds and source seeds. The replication uses a different seed namespace. Both feature sets use only the public body. The evaluator computes labels separately, uses them for training and scoring, and excludes the four length slots from scoring. The frequency feature counts every occurrence of that glyph in the body, including metadata. For each feature value choose the class with the larger training frequency normalized by class size. Ties predict a cell. Average the two class recalls per message, then report the mean ± 1.96 sample standard errors across messages. Multiple comparisons and training variability limit interpretation of small differences.

Each trial string had 1,045 glyphs including 24 salt, 4 length, 393 protected-program and 624 spatial positions. Mean UTF-8 sizes in table order were 1,148.5, 1,146.9 and 1,145.1 bytes in the first run and 1,148.9, 1,148.0 and 1,145.1 in the second. The experiment tests two observers and three synthetic input distributions. Statistical indistinguishability and spatial confidentiality remain open questions.

## Reproduce

Run from the repository root using Cargo and Node (tested with Node 24.5.0). The [trial script](../crates/runes-lab/instructions/kic-trial.mjs) derives all synthetic fixture bytes from the printed study names, input type, message index and draw index. The [message API](../crates/runes-lab/instructions/kic.mjs) uses fresh operating-system randomness for ordinary calls.

```sh
cargo build --locked --release -p runes-lab
node --test crates/runes-lab/instructions/notation.test.mjs crates/runes-lab/instructions/kic.test.mjs
node crates/runes-lab/instructions/kic-trial.mjs KIC-A-study
node crates/runes-lab/instructions/kic-trial.mjs KIC-A-replication
```

**Approval requested before adoption.** Review the keyed sampling method and hidden length separately from the salt prefix, radix packing, endpoint encoding and authentication layout. The measured repetition signal and fixed overhead are reasons to keep this candidate experimental.
