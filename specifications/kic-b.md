# KIC Candidate B · derived instructions

**Experimental Lab format for review.** The receiver needs the shared 32-byte key and the complete string. Candidate B carries a compact instruction record selecting a reproducible spatial profile and preprocessing mode. [Candidate A](kic.md) remains the full RINS reference and supports custom programs. The two Lab APIs are separate. Each accepts its own format.

## What travels in the message

| Field | A, generated profile | B, profile 1 |
|---|---:|---:|
| Public 19-byte salt | 24 glyphs | 24 glyphs |
| Embedded length | 4 | 0 |
| Encrypted instructions including 16-byte tag | 393 | 24 |
| Fixed overhead | 421 | 48 |
| Spatial output | 2 per byte | 2 per token |

The length of the compact record is fixed. Its three plaintext bytes are revision 1, spatial profile 1 and symbolic mode 0–3. The tag brings this to 19 bytes, exactly one packed block. The same channel carries the salt, protected record and Runes cells. Glyph widths vary in UTF-8.

1. Generate a fresh random 19-byte salt. Derive independent 32-byte values with HKDF-SHA256 using the shared secret, salt and ASCII info `RunesLab/KIC-B/` followed by a role. Never repeat a salt under the same key, including across symbolic modes. Controlled salts are for synthetic fixtures.
2. Use roles `grid/0`, `grid/1`, `grid/2` for Core shuffles and `start`, `count`, `select`, `direction`, `distance` for the five generated RINS sources. The profile is A's three-grid switch trial with one region, a fixed region index of zero, independently drawn starting grid, 1–4 hops, grid selection with repeats, eight directions, and distances 1 through 2³²−1. [RINS indexing and walk semantics](instruction-notation.md)
3. Apply the selected symbolic procedure below. Give each digit its own position in the resolved schedule. The Rust walker records the local ending-cell digit of each position. Its last grid follows from the final hop.
4. Use role `instructions` as the ChaCha20-Poly1305 key and the first 12 salt bytes as nonce. Encrypt just the three instruction bytes. Associated data is ASCII `RunesLab/KIC-B/`, then the 19 salt bytes and the ordered Runes cell digits as single bytes. Append the tag to the encrypted record.
5. Use [A's canonical base-81 packing and keyed placement](kic.md#candidate-a-choices-for-review) with B's `placement` role. Output the packed salt first. The first 24 draws from the body locate the packed protected record in order. Fill the remaining slots with Runes cells in ascending slot order.
6. On opening, the salt, body length and key suffice to extract the 24 digits. Collect remaining digits in order to verify the tag. Reject invalid encodings, tag failures and unknown instruction fields before resolving any walk. Canonical packing and deterministic placement bind the transmitted representation to the authenticated inputs. Derive the program, reverse the walks, decode the digit pairs, undo any alias choices, then expand dictionary tokens.

## Symbolic experiments

The trial uses a fixed versioned vocabulary. The first 256 IDs are literal bytes. IDs 256–265 encode the exact ASCII strings `str`, `spr`, `ing`, `sh`, `th`, `ch`, `dr`, `er`, `es`, `ng` in order. Scan left to right. Choose the longest matching entry with ties resolved in list order. A miss consumes one literal byte. Treat all input as bytes, preserving case, whitespace, malformed UTF-8 and NULs.

| Mode | ID | Tokenization | Representation |
|---|---:|---|---|
| identity | 0 | Literal bytes | Token ID |
| dictionary | 1 | Longest match | Token ID |
| aliases | 2 | Literal bytes | One of 24 representations |
| combined | 3 | Longest match | One of 24 representations |

For aliases, draw an index j per token. Concatenate HMAC-SHA256 blocks keyed by role `aliases` over successive u32LE counters starting at zero. Read bytes in order, discard values ≥ 240 and set j to the accepted byte modulo 24. Encode token t as v = t + 266j. For plain representations j = 0. The two digits are floor(v/81) and v mod 81. Each token fits because 266 × 24 = 6,384 ≤ 81². The inverse takes v mod 266. Reject out-of-range values, disallowed token types, malformed pairs and excessive expansion. Original and recovered bytes are capped at 524,288. A maximum of 1,048,576 digits reaches the spatial engine.

For example, `string` becomes `str` and `ing`, IDs 256 and 258, giving digits [3,13,3,15] in dictionary mode. Aliases can change those four digits while preserving both token boundaries. A zero byte has no dictionary match. Its alias can still vary across positions. The tests include all 24 representations of every literal byte. [Implementation](../crates/runes-lab/instructions/symbolic.mjs) · [Vectors and rejection tests](../crates/runes-lab/instructions/kic-b.test.mjs)

## Review limits

Profile 1 requires the fixed shared definition above. A change to that definition or dictionary requires a new identifier. Custom RINS programs still use A. B exposes the exact token count as (glyphs − 48) / 2. With literal modes this gives byte length. With dictionary modes the output length can reveal which of two equal-length inputs had more matches. Aliases preserve token count. Variable segmentation, dummy insertion and padding are separate R4 experiments. No wire format or preprocessing default has been selected for Core. [Measured tradeoffs](../research/kic-comparison.md)
