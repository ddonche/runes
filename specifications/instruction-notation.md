# Runes instruction notation, version 1

**Experimental Lab specification.** An instruction set describes how to reconstruct a layout and obtain an ordered walk for each spatial input symbol. Encryption locates the symbol in its starting grid, executes its walk and records the ending cell. Decryption starts at that cell, follows the inverse walk and reads the recovered symbol. The same walk can be written by hand, repeated from a list, or generated from a seed.

## The four interfaces

| Operation | Input → output |
|---|---|
| Resolve | Instruction sources and symbol count → starting location and ordered (grid if applicable, direction, distance) moves for each position |
| Serialize | Instruction description ↔ text or canonical binary |
| Seal a message | Instruction bytes and ordered endpoints, protection key and nonce → encrypted, authenticated packet. Opening recovers both private fields. |
| Walk | Layout, starting cell and moves → ending cell; layout, ending cell and inverse moves → starting cell |

A caller can supply explicit moves directly to the walker. Only the resolver interprets sequence rules. Only the codec knows the text and binary formats. The message API always seals the instructions and endpoints together. The protection adapter handles bytes. In the Rust foundation, the explicit-hop interface already accepts a caller-supplied grid bank and path. The region plan defines its continuous-coordinate counterpart. [Core movement](core-draft.md#5-motion-and-the-inter-grid-map) · [Region geometry](region-msc-plan.md#r1-a-region-that-can-be-inverted-by-hand)

## Human-readable form

```text
RINS/1
layout continuous 9 9 1 1 1
seed 000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f
seq Z fixed 0
seq K repeat 7 3 4 1 2
seq D repeat 1 2 5 4 6 3 7 8
seq L repeat 1 17 2 5 500
region Z
start Z
hops K
select -
direction D
distance L
```

* **Layout.** The five integers are grid width, grid height, grid columns per region, grid rows per region, and number of regions. All regions in a v1 description have the same shape. For the 27×27 example use `layout continuous 9 9 3 3 1` followed by nine seed lines. Seeds are 32 bytes each, in region order and then grid row-major order (A1, A2, A3, B1, …). Number all indices from zero. The region dimensions in cells are width × columns and height × rows.
* **Seeds.** Initialize each grid separately with its own line's seed. Start with numeric IDs 0 through width × height − 1 in row-major order. Apply the Core descending Fisher–Yates shuffle using that seed as the ChaCha20 key, stream address zero and the Core unbiased sampler. Identical seed lines intentionally give identical arrangements of the same dimensions. The 9×9 alphabet gives IDs their existing glyph meanings. Other dimensions describe numeric-ID research layouts and require a compatible symbol codec in the caller. [Grid generation and sampler](core-draft.md#3-keying-and-reproducible-randomness)
* **Sources.** Declare a named source with `seq NAME fixed N`, `seq NAME repeat N ...` (one or more entries), or `seq NAME gen LO HI SEED` (inclusive bounds). Names are unique ASCII letters followed by zero or more ASCII letters, digits or underscores. The first character must be a letter. Any number of fields may refer to one declared source. For example, replacing the last two bindings with `direction K` and `distance K` uses the same numbers for count, direction and distance.
* **Bindings.** In order, give one source name for each of `region start hops select direction distance`. Select the initial region and the starting grid within it once per symbol. `hops` is 1–64. Direction numbers 1–8 are N, NE, E, SE, S, SW, W, NW. Distance is a step count in 0…2³²−1; zero consumes one instruction and leaves the cell in place after any grid selection. Several complete laps are valid.
* **Movement modes.** In `continuous` mode use `select -`. A walk stays in its selected region and crosses internal grid boundaries by ordinary movement. In `switch` mode `select` supplies a flat grid number per hop, including the first. Divide it by the number of grids per region to obtain the selected region and use the remainder as the local grid. Locate the current ID in that grid and move within it. To invert, undo each move on its selected grid and carry the recovered ID back to the preceding grid, ending on the original starting grid. These rules preserve both previously defined movement modes.
* **Text grammar.** Read the header, one layout, exactly the required seed lines, one or more sequence declarations, then the six bindings. Ignore blank lines, leading/trailing whitespace and comments from `#` to end of line. Separate tokens with whitespace on the same line. Decimal integers have no sign or leading zeros except `0`. Seeds are 64 lowercase hexadecimal digits. Unknown or extra tokens, modes, types, duplicate declarations and missing references are errors. A source must fit every field to which it is bound. Out-of-range choices are errors.

## Exactly when to advance

Number spatial symbol positions i=0,1,… after any preprocessing. At position i, read `region`, `start` and `hops` once. Let hᵢ be that count and Bᵢ the sum of counts at positions before i. For each local hop j=0…hᵢ−1, read the applicable `select`, `direction` and `distance` once each.

| Source | Symbol-level lookup | Hop-level lookup |
|---|---|---|
| Fixed | Its value | Its value |
| Repeat, length m | entry i mod m | entry (Bᵢ+j) mod m |
| Generated | address (i,0) | address (i,j+1) |

Each field reads by index. Reusing a name never consumes an additional value for another field. A new message starts at position zero. The example resolves the first two symbols to `N1 NE17 S2 SE5 SW500 E1 W17` and `NW2 N5 NE500`. For decryption, resolve the forward list for the same original position first. Apply its moves backwards with opposite directions and unchanged distances. Keep the endpoints in their original symbol order.

**Generated sources.** Number declarations from zero in declaration order. For each draw use HMAC-SHA-256 keyed by the source's 32-byte seed over ASCII `RINS1/draw` followed by four little-endian u32s: declaration number, position, slot and retry number. Interpret the first four digest bytes as a little-endian unsigned x. For range size n=HI−LO+1, accept x below floor(2³²/n)×n and return LO+(x mod n). For n=1 return LO directly. Try retry numbers 0…127, then fail on exhaustion. Use sufficiently wide arithmetic for n=2³². Distinct declarations have distinct addresses. Reusing the same declaration at the same address deliberately shares the result. Experiments requiring fresh per-message schedules must supply fresh or message-derived source seeds. Encrypting a repeated instruction set with a new protection nonce alone reproduces its original walk.

## Compact binary form

`U` is the shortest unsigned LEB128 encoding of a u32, seven low bits per byte, least-significant group first, high bit set when another byte follows. Reject nonminimal encodings, truncation, overflow and trailing bytes. From the first byte to the last:

| Field | Bytes |
|---|---|
| Header | ASCII `RINS`, byte 1 |
| Layout | One mode byte (0 continuous, 1 switch), then five U values in text order |
| Seeds | Exactly 32 raw bytes per grid, in text order |
| Sources | U declaration count, followed by declarations in order |
| Fixed | Byte 0, U value |
| Repeat | Byte 1, U entry count, then U for each value |
| Generated | Byte 2, U lower bound, U upper bound, 32 raw seed bytes |
| Bindings | Six U values in text field order. Encode reference k as k+1. Zero is permitted only for the continuous-mode `select -` field. |

Names disappear on serialization. Canonical text rendering names declarations S0, S1, … in their original order. Binary → text → binary must preserve every byte. For the example above, concatenate the following hex lines:

```text
52494e5301000909010101
000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f
0400000105070304010201080102050406030708010501110205f403
010102000304
```

All dimensions are positive. Version 1 admits up to 65,536 cells per grid, 4,096 grids total, at most 2³²−1 cells total, 256 source declarations and 4,096 entries per repeating list. The binary limit is 8 MiB. Text permits up to 16 MiB to accommodate decimal rendering of the largest supported lists. Validate products before allocation, references before use and bounds for every permitted value. The Lab resolver caps a message at 2²⁶ total hops.

**Endpoint check.** Using the example seed and plaintext spatial IDs 0 and 1 (A and B), the starts are cells 65 and 50. Applying the first two resolved walks gives ending cells **69 and 42**, holding IDs 50 and 48. Reversing from those cells gives IDs 0 and 1 again. Cell numbers here are zero-based row-major indices. The text and binary codecs resolve the [same fixture](../crates/runes-lab/instructions/example.walks) consumed by the Rust spatial test.

## Encrypted notation messages

The Runes Lab notation-message API exposes `sealMessage(program, endingCells, key, nonce)` and `openMessage(packet, key)`. Store or transmit the single packet returned by the sealer. Opening returns the instruction program and ordered ending cells after authentication. The clear RINS text and binary codecs serve local authoring and controlled research.

* **Private body:** u32LE(instruction byte length) || canonical RINS binary || u32LE(endpoint count) || one u32LE cell index per position. This encrypts grid seeds, movement rules, endpoint count, order and coordinates. For cell (x,y) in region r the index is (rH+y)W+x. The instruction limit is 8 MiB and the endpoint limit is 2²⁶. The message API validates each index against its decoded layout.
* **Envelope:** ASCII `RIPA` || byte 2 || 12-byte nonce || ciphertext of the private body || 16-byte tag. Use IETF ChaCha20-Poly1305 with the first 17 bytes as associated data. A dedicated 32-byte packet key and a nonce unique across all uses of that key are required. The caller owns nonce allocation. The format, nonce, tag and overall packet length are visible. The exact endpoint count can be inferred from packet length if the instruction length is already known.
* **Version handling:** The protected opener accepts version 2 only. The version 1 experiment authenticated an external endpoint list in cleartext. Its specification is archived with its original commit. [Version 1 record](https://github.com/ddonche/runes/blob/d12490f/specifications/instruction-notation.md#optional-instruction-protection) · [RFC 8439 §2.8](https://www.rfc-editor.org/rfc/rfc8439#section-2.8)

## Conformance checks

The dependency-free Node Lab reference provides a codec, a resolver and a sealed-message API. Tests cover the notation vector, generated draws, reused sources, cross-symbol list advancement, switching across regions, invalid encodings, a v2 packet vector, endpoint recovery, and rejection of tampering, truncation and wrong keys. It can drive explicit-move experiments without adding parsing or key handling to the spatial engine. [Lab reference and example](../crates/runes-lab/instructions)

```sh
node --test crates/runes-lab/instructions/notation.test.mjs
```
