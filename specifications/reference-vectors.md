# Runes Core · review vectors

The active foundation fixtures F1–F4 below use the fixed 9×9 profile in [Core draft](core-draft.md). V0–V8 preserve the earlier design history and mathematical controls. The foundation wire decoder rejects older profile revisions and non-9×9 dimensions.

## F1 · 9×9 symbol walks

This canonical arrangement is for hand calculation. Each printed line is one row of nine characters.

```text
ABCDEFGHI
JKLMNOPQR
STUVWXYZa
bcdefghij
klmnopqrs
tuvwxyz01
23456789!
#$%&*+-=?
@§£¥ÆØÞæø
```

Direct input GOBLIN with unit steps N, NE, E, SE, S, SW gives **ÞGCVRV**. Reverse with S, SW, W, NW, N, NE in the corresponding positions. For a diagonal boundary check, the entire southeast line through R is H,R. SE:1 from R gives H; NW:1 from H recovers R. The NE/SW line through A has length one, so all NE or SW distances leave A in place.

## F2 · 9×9 arbitrary-byte codec

Before motion, bytes 00 09 0a 20 40 50 51 ff encode as ID pairs (0,0), (0,9), (0,10), (0,32), (0,64), (0,80), (1,0), (3,12). Empty input gives no IDs. Reject a lone digit, ID 81 and the pair (3,13), which reconstructs 256. Text and binary tests should cover all 256 single-byte values and preserve leading zeros.

## F3 · seeded 9×9 multi-grid frame

Phase 2 candidate. Use public fixture key bytes 00 through 1f and nonce bytes 00 through 0f in ascending order. Use the Core §2 research preset and revision 2. Input bytes 00 ff yield four encoded positions [0,0,3,12]. Each hop below lists grid index, motion and resulting ID.

| Position | Ordered hops |
|---:|---|
| 0 | (2, SE:1, 60), (0, N:2, 79), (1, W:8, 77) |
| 1 | (0, W:1, 41), (1, N:1, 21), (2, SE:8, 44) |
| 2 | (0, S:6, 35), (0, SW:4, 45), (1, NE:5, 35), (0, NW:5, 12) |
| 3 | (1, S:1, 76), (0, E:4, 8), (2, NE:6, 59) |

| Frame part | Hex |
|---|---|
| Header | `52554e53010101000200090000000900000003000000010000000800000001010403ff000000000102030405060708090a0b0c0d0e0f0400000000000000` |
| Payload | `4d2c0c3b` |
| Tag | `e9b7997434989d0b3c41addc67dba64f14c6ffebe3408951ea7c872651396bc2` |

Concatenate the three fields. Positions 0 and 1 start with the same ID and use different schedules. Rust and a separate Python/OpenSSL implementation agree on this frame.

## F4 · single grid, single hop

Use the F3 key and nonce. Set G=1, distance=1, hop count=1, cadence=3 and cardinal direction mask 0x55. The input byte 41 hex (A) gives IDs 0 and 65. The first moves west to ID 11 and the second moves north to ID 50 on the same shuffled grid.

| Frame part | Hex |
|---|---|
| Header | `52554e5301010100020009000000090000000100000001000000010000000101010355000000000102030405060708090a0b0c0d0e0f0200000000000000` |
| Payload | `0b32` |
| Tag | `f75b5bc0041b27790a1f7bf2983e7d83955bfc9025487aa16a4d697a34533b52` |

Run `python crates/runes-lab/reference_frames.py` with OpenSSL on PATH, or supply its executable with `--openssl`. The script regenerates both vectors and prints each position's ordered (grid, direction bit index, distance, destination ID) trace using only the public fixture inputs.

## Historical vectors and reduced Lab controls

## V0 · GOBLIN on the 6×6 grid

Use these literal grid symbols and one instruction per input character. This fixture exercises the direct symbol operation.

```text
A B C D E F
G H I J K L
M N O P Q R
S T U V W X
Y Z 0 1 2 3
4 5 6 7 8 9
```

| Plaintext | G | O | B | L | I | N |
|---|---|---|---|---|---|---|
| North one at every position | A | I | 5 | F | C | H |
| Clockwise direction, one step | N | NE | E | SE | S | SW |
| Clockwise output | A | J | C | E | O | S |
| Inverse direction, one step | S | SW | W | NW | N | NE |
| Recovered plaintext | G | O | B | L | I | N |

North-only gives **AI5FCH**. Clockwise gives **AJCEOS**. The complete southeast line through L is E, L. One southeast step from L wraps to E. A second returns to L. At A, a northeast step stays at A because its NE/SW diagonal contains one cell.

## V1 · sampling and shuffle

* U(6) has threshold 4,294,967,292. On words fffffffc, fffffffb (shown as unsigned hexadecimal values), reject the first and return 5 from the second. Reading raw bytes fc ff ff ff must yield the first word. U(1) returns zero without reading. For U(2³²), ffffffff is accepted unchanged. A supplied tape of 128 successive ffffffff words for U(6) must fail.
* For Shuffle(4) with accepted swap indices 1,0,1, the arrays after j=3,2,1 are [0,3,2,1], [2,3,0,1], [2,3,0,1]. The inverse is [2,3,0,1]. V8 exercises a non-self-inverse result as well.
* To check seeded word order independently of Runes key derivation, use the RFC 8439 §2.3.2 key, nonce and counter 1. The first three little-endian words are e4e7f110, 15593bd1, 1fdd0f50. With n=4,3,2 their accepted indices are 0,0,0 and the resulting array is [1,2,3,0]. The counter of 1 is specific to this RFC fixture. [RFC 8439 block-function test vector](https://www.rfc-editor.org/rfc/rfc8439#section-2.3.2)

## V2 · wrapping, reachability and order of moves

On W=3,H=2 start at (2,0). E:1 gives (0,0), then NW:5 gives (1,1) on the two-cell diagonal. Reverse the order from the same start. NW:5 fixes (2,0) on its singleton diagonal, then E:1 gives (0,0). This demonstrates order dependence on one unchanged arrangement. For a same-line check, start at (0,0). SE:5 followed by NW:3 returns to (0,0) on that two-cell line. E:3 fixes every cell in this grid. On 6×6, diagonal-only moves preserve the parity of x+y, so they cannot connect all cells. Unit east and south moves do connect them.

## V3 · inter-grid identity transfer

Use W=3,H=2. Arrays are cell-to-ID in row-major order. A=[0,1,2,3,4,5], B=[4,0,3,2,5,1]. Start with ID 2, hop E:1 on A and SE:1 on B.

| Step | Locate ID | Move to | Resulting ID |
|---|---|---|---:|
| A forward | 2 at (2,0) | (0,0) | 0 |
| B forward | 0 at (1,0) | (2,1) | 1 |
| B inverse | 1 at (2,1) | (1,0) | 0 |
| A inverse | 0 at (0,0) | (2,0) | 2 |

Incorrectly carrying coordinate (0,0) across the grid boundary would give final ID 5. This distinguishes two reversible conventions even if their respective round trips both succeed.

## V4 · raw bytes and ID serialization

| N | Input | Expected encoded IDs or error |
|---:|---|---|
| 36 | Bytes 00 23 24 ff | [0,0, 0,35, 1,0, 7,3] |
| 36 | Decode [7,4] | Reject because 7×36+4=256 |
| 36 | Decode [0] | Reject incomplete group |
| 256 | Bytes 00 80 ff | [0,128,255] |
| 300 | Cipher ID 299 | Serialize as 2b 01. Reject 2c 01 as outside S. A recovered plaintext ID of 299 must fail byte decoding. |
| 2 | Byte a5 | [1,0,1,0,0,1,0,1] |
| Any admitted N | Empty bytes | Empty ID sequence |

## V5 · schedule and layer order

Use explicit Lab tapes. With G=3 in forced-change mode, a first grid draw of 1 followed by draws 1,0 on U(2) produces grids [1,2,0]. Independent per-hop draws [1,1,0] in cadence 3 use grids [1,1,0]. With directions mask 0x24 the enabled list is [E,SW]. Direction draws [1,0,1] give [SW,E,SW]. Distance range [2,5] and draws [0,3,1] give [2,5,3]. Hop range [1,4] and draw 2 gives three hops.

For layer order use a 3×2 identity grid, input ID 0 and substitution σ=[2,0,1,3,4,5]. Substitution gives 2. Round 0 E:1 gives 0. Round 1 S:1 gives 3. Reverse rounds give 0 then 2 and σ⁻¹ gives 0. Record each boundary even when two erroneous implementations agree on a round trip.

## V6 · complete authenticated frame and failure fixtures

Use key hex 000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f and nonce hex 000102030405060708090a0b0c0d0e0f. C in field order is (2,1,1,1,1,1,1,1,0,4,0,0,0). Input is the one byte a5. On a two-cell strip, E:1 must swap the two IDs for either possible grid arrangement. The eight on-wire IDs therefore spell the bits of 5a, each in a separate byte.

| Value | Expected hex |
|---|---|
| C | `02000000010000000100000001000000010000000101010004000000` |
| PRK | `1341af864f792990bbee1f036c20ff7224b44ff6863eb646049409dfae70d650` |
| K_mac | `66aaa8a91d8e0049be6769b77b41f4103758766ee6056279611681cb1aa26c6d` |
| 62-byte header | `52554e5301010100010002000000010000000100000001000000010000000101010004000000000102030405060708090a0b0c0d0e0f0800000000000000` |
| Payload | `0001000101000100` |
| Tag | `901c73400fc79f200c48baf16c29ca123284d72a012785e4582b2b3f30ea506e` |

Concatenate header, payload and tag. The frame has 102 bytes. Opening yields exactly a5.

* **Authentication failure.** Flip the low bit of the first payload byte, preserving the tag. Reject. Flip the low bit of the nonce, preserving the tag. Reject. Append one byte, truncate one byte, or supply the all-zero key for the original frame. Each must reject with no output.
* **Authenticated invalid ID.** Keep the original header. Use payload 0201000101000100 and tag 65676683cd137991c0ec3964855e8986385287bd6a48f49cc214fb1f187235f6. The MAC verifies. ID 2 is outside the domain and no output may be published.
* **Empty frame.** Replace the eight B bytes at offset 54 with zeros and use an empty payload. Tag 7e25d2a7840ab8df2a89f5820f60c21d07a92331aa12f6c3a10c94d6581345d0. Opening this 94-byte frame yields empty bytes.

These related fixtures deliberately reuse a synthetic nonce for ease of checking. The ordinary encryption API must never allocate it twice under one key.

Independently test the supporting implementations against the HKDF-SHA-256 extract/expand example, the ChaCha block vector and the HMAC-SHA-256 tag vector before attributing discrepancies to spatial logic. [RFC 5869 Appendix A.1](https://www.rfc-editor.org/rfc/rfc5869#appendix-A.1) · [RFC 8439 §2.3.2](https://www.rfc-editor.org/rfc/rfc8439#section-2.3.2) · [RFC 4231 §4.2](https://www.rfc-editor.org/rfc/rfc4231#section-4.2)

## V7 · later mixer candidate

At N=6, forward sweep of [5,2,4,1] gives [5,1,5,0]. Modular differencing recovers [5,2,4,1]. The reverse sweep of the original input gives [0,1,5,1]. Empty and singleton inputs are fixed. This fixture is for research on the proposed Phase 4 mixer and has no baseline wire assignment.

## V8 · seeded multi-grid frame

Use the V6 public key, nonce and input a5 with C=(3,2,2,1,3,1,1,3,4,255,0,0,0). The base-6 digits are [0,4,3,3]. In descending cell index order, the sampled shuffle indices are [1,1,2,2,1] for grid 0 and [5,4,3,0,1] for grid 1. The resulting arrays are [0,4,3,2,5,1] and [2,1,0,3,4,5].

| Position | Input ID | Grid indices | Direction and distance in order | ID after each hop |
|---:|---:|---|---|---|
| 0 | 0 | 0,1,0 | SE:3, SE:2, NW:2 | 5,5,5 |
| 1 | 4 | 1,0,1 | SW:3, N:2, NW:2 | 0,0,0 |
| 2 | 3 | 1,0 | N:3, NE:2 | 2,2 |
| 3 | 3 | 0,1,0 | E:3, E:2, NW:3 | 3,5,0 |

Positions 2 and 3 both start at ID 3. Position 2 takes two hops and ends at 2. Position 3 takes three hops and ends at 0. Assert each position's ordered trace and final ID. Caching schedules by input ID would fail this check. Coincident schedules or endpoints are valid in other fixtures.

| Frame part | Expected hex |
|---|---|
| Header | `52554e53010101000100030000000200000002000000010000000300000001010304ff000000000102030405060708090a0b0c0d0e0f0400000000000000` |
| Payload | `05000200` |
| Tag | `62241e9d22c9507399a2cd0bd0426ead6e4f70cf09d6b5edf77234080a13b4a6` |

The full frame concatenates these fields (98 bytes). Draft 0.2 corrects V8’s diagonal destinations, payload and tag. The format identifiers are still provisional, with no released implementation. The seed inputs and scheduling transcript use the same provisional assignment. V6 uses only horizontal movement and its frame is unaffected.

## Corpus acceptance

At implementation time, store fixture records with a schema version, stable case ID, profile bytes, public test key and nonce where relevant, input bytes or IDs, expected intermediate states, full output bytes or rejection stage and provenance. For invalid frames distinguish the internal expected failure stage in Lab while keeping the public failure opaque. A generator cannot approve its own output. Freeze a fixture only after comparing against independent arithmetic or an independently authored reference implementation. Any wire-affecting correction must name the impacted vectors and revisit the profile revision.
