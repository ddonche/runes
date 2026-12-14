# Runes Core · candidate specification 0.3

**Experimental revision.** The Rust library implements the fixed 9×9 spatial construction and the authenticated byte profile below. Wire assignments are provisional. The companion review records outstanding decisions and evaluation work.

## 1. Objects and scope

**Fundamental cipher.** For each plaintext symbol, take the next (direction, distance) instruction. Locate that symbol in the grid, travel the assigned distance along its row, column or diagonal, and output the symbol at the destination. At the end of that line, the next step lands at its opposite end. Start the next character at its own location. One grid and one move per character suffice. The four inputs to this operation are grid dimensions, arrangement and symbols, direction sequence, and distance sequence. They can be supplied explicitly or generated from secret key material. Multiple hops, grid changes, extra rounds and cross-symbol mixing are extensions.

The proposed authenticated byte profile uses a 32-byte secret key and a unique 16-byte public nonce per encryption under that key. It accepts arbitrary bytes, including empty, and emits one authenticated binary frame. The raw symbol interface also supports explicit arrangements of the fixed alphabet and explicit instructions. See the [9×9 foundation vectors](reference-vectors.md).

The foundation fixes W=H=9. Every arrangement contains each of the 81 characters listed in §4 exactly once. The five spatial choices are seeded arrangement, direction per hop, distance per hop, count per encoded position, and grid selection per hop when enabled. Use one spatial round with the full hop list for that position. Defer variable dimensions, duplicate labels, occurrence identifiers, virtual grids, additional rounds, linguistic substitution, decoys and cross-symbol mixing until the foundation has been evaluated. §9 records future research only.

## 2. Canonical public configuration

All integers in the wire format and context strings are unsigned little-endian, except that a one-byte field has no endianness. ASCII literals have no terminator. `||` means byte concatenation. Indices start at zero. Use exact integer arithmetic with checked bounds. In mathematical expressions, mod returns the least nonnegative residue.

The fixed 28-byte configuration C comprises the following fields in order. Each row lists consecutive fields.

| Offset | Fields | Meaning and validity |
|---|---|---|
| 0 | W, H, G, d_min, d_max, each u32 | Width, height, number of grids and inclusive distance range. W and H must both equal 9, N=81, 1 ≤ G ≤ 32, 1 ≤ d_min ≤ d_max ≤ 2³²−1. |
| 20 | R, h_min, h_max, each u8 | Number of rounds, inclusive hop bounds. R=1 and 1 ≤ h_min ≤ h_max ≤ 64. Equal endpoints mean fixed. |
| 23 | cadence, u8 | 0 message, 1 round, 2 position within round, 3 independent draw per hop, 4 change grid at every successive hop within a symbol and round. Mode 4 requires G ≥ 2. |
| 24 | directions, u8 | Nonzero bit mask in the order in §5. A singleton is a fixed direction. |
| 25 | substitution, u8 | Must be 0 (identity). The grid arrangement supplies the keyed permutation. |
| 26 | epoch, u8 | Must be 0. Generate one message bank with independently shuffled grids. |
| 27 | codec, u8 | 0 fixed-width base-N byte digits. All other values are unassigned. |

Fixed context P = u8(format=1) || u8(algorithm=1) || u16(profile family=1) || u16(revision=2) || C. The complete parameterized profile identity is (family, revision, C). A preset name abbreviates exactly one such tuple. The revision pins the shuffle, symbol codec, generator, direction table and mutually compatible switches. There is no runtime lookup or executable profile supplied by a sender. Unknown values fail closed.

Proposed research preset in field order is (9,9,3,1,8,1,1,4,3,255,0,0,0). G=1 gives the one-grid control. G>1 permits switching among separately shuffled copies of the same alphabet. These counts and distance bounds are test settings, with no assigned security strength.

**Reachability.** The direct symbol operation accepts restricted schedules, including north-only. For the research wire family, check whether its allowed moves on one arrangement connect all cells over arbitrarily many hops. Visit the orbit of one cell using the line rotations in §5, once per enabled direction with distance d_min for a singleton distance range, or distance 1 for a range containing successive distances. The latter generates the same orbit because successive powers of the same permutation generate its unit step, and every permutation on a finite grid has its inverse among its powers. Accept full connectivity if the visit reaches N cells. East or west unit movement plus north or south unit movement suffices immediately. A bounded walk can have much smaller support. Run any grid-sized validation under local quotas and only after authentication on open.

**Resource contract.** One bank with G pairs of u32 forward/inverse arrays uses 648G table bytes, at most 20,736 bytes for G=32. Limit payload B to 2²⁶ bytes and encoded symbol count m to m·R·h_max ≤ 2²⁶ scheduled hops. These are separate caps, not a peak-RSS guarantee. A receiver may impose tighter local memory, storage or CPU quotas and report a local limit to its own caller. Check limits before proportional allocation, use fallible allocations and bound scratch, file spools and concurrent requests. Treat counter exhaustion and sampling-budget exhaustion as errors.

## 3. Keying and reproducible randomness

Use OS cryptographic randomness for key generation. For controlled vectors, supply the listed public test key and nonce. For ordinary encryption use a key handle with a durable allocator. A proposed single-authority allocator persists the next unsigned 128-bit counter for each new key, initially zero, and emits its 16-byte little-endian value. Reserve and durably advance under an exclusive transaction before exposing a nonce or encrypting. Burn failed reservations, mark exhaustion after reserving the last value, and fail closed on rollback uncertainty. Writers sharing key bytes must share one authority or use distinct keys. Cloning key and allocator state, importing an old key with a reset counter and restoring an old backup break uniqueness. Require rotation or access to the original authoritative state on recovery. Decrypt needs only key bytes. Process-local counters and random draws alone do not satisfy strict uniqueness.

The Rust file authority creates a new file exclusively for each newly generated key. Its 49-byte record contains a 16-byte little-endian next counter, a one-byte exhaustion flag, and HMAC-SHA-256 under the root key over ASCII(`RunesCore nonce authority v1`) followed by the first 17 record bytes. An exhausted record retains the maximum counter. Reservation locks the file, verifies its exact length, tag and state, writes the successor, and flushes it to storage before returning the reserved value. A file publication failure burns that reservation. This agreement covers cooperating writers in a trusted local directory. Restoring an older valid record passes authentication. Rotate the key if the storage history is uncertain.

PRK = HKDF-Extract(salt=message nonce, IKM=key) with SHA-256. For an ASCII label L define K_L = HKDF-Expand(PRK, ASCII("RunesCore") || P || u8(byte length of L) || ASCII(L), 32). Exact case-sensitive labels for this revision are `grid`, `count`, `select`, `dir`, `dist`, `mac`. These are domain-separated pseudorandom keys. The construction assumes the supporting primitive properties and does not assert information-theoretic independence. [RFC 5869 §§2–3](https://www.rfc-editor.org/rfc/rfc5869#section-2)

Stream(L,a,b) is the RFC 8439 ChaCha20 keystream under K_L with 96-bit internal nonce u32(a) || u64(b), starting at block counter zero. Concatenate standard 64-byte blocks in increasing counter order, using the RFC serialization. Never wrap the 32-bit block counter. Read consecutive aligned u32 little-endian words. Each named stream starts at word zero. Reusing a named stream means reproducing the same choices. Different roles never share a cursor. These streams generate parameters. The 16-byte public nonce enters at Extract and is never truncated into a ChaCha nonce. [RFC 8439 §§2.3–2.4](https://www.rfc-editor.org/rfc/rfc8439#section-2.3)

U(n) on a given stream samples [0,n) for 1 ≤ n ≤ 2³². For n=1 return 0 and consume no word. Otherwise set T=floor(2³²/n)·n using at least 64 bits. Read a word x. Accept x mod n if x<T, otherwise draw again. Fail the operation after 128 consecutive rejections for one draw. No biased fallback is permitted. Uniform accepted words give a uniform choice over the requested range. Structured movements may still give unequal endpoint probabilities.

## 4. Symbols, encoding and grid generation

The alphabet in index order is shown below. Each entry is one Unicode scalar value. Concatenate the four lines with no separators. Indices 0 through 80 identify the characters in every arrangement.

```text
ABCDEFGHIJKLMNOPQRSTUVWXYZ
abcdefghijklmnopqrstuvwxyz
0123456789
!#$%&*+-=?@
§£¥ÆØÞæø
```

The direct symbol interface accepts exactly these characters and assigns a schedule per input position. Reject a supplied literal grid unless it is 9×9 and is a permutation of this alphabet. Each character has one unambiguous lookup per grid.

The byte interface accepts every byte b. Emit two base-81 symbol IDs in order: floor(b/81), then b mod 81. Preserve leading zeros. For text passed through this interface, use its exact UTF-8 bytes without normalization. At decode, reject odd symbol counts, IDs outside 0…80, and pairs (q,t) with 81q+t>255. Empty input gives zero symbols. Each encrypted ID fits in one byte, so k=2 and w=1 in the frame rules. This codec preserves whitespace, unsupported punctuation, arbitrary Unicode and binary files. The two interfaces are explicit: a direct alphabet symbol is one position; a byte is two positions.

For each g in 0…G−1 start with A=[0,…,80]. For j=80 down to 1, draw t=U(j+1) on Stream(grid,0,g) and swap A[j] with A[t]. Build inv[A[j]]=j. A maps row-major cell to character ID. Separate seeds can occasionally yield the same permutation.

## 5. Motion and the inter-grid map

**A schedule belongs to one occurrence of an encoded symbol in one round.** For a fixed key, nonce and profile, write S(r,i) for the ordered hop list derived for round r and position i. Its length is h(r,i). Hop j selects a movement primitive, direction, distance and grid arrangement under the profile's rules. Only the ID at i traverses S(r,i). The next position gets its own derivation even if its input ID is identical. Position streams have separate addresses, so consuming more draws at i cannot shift the stream at i+1. Distinct addresses can legitimately produce equal choices.

For example, when each letter encodes as one ID, a round on ABCD could assign 2 hops to A, 5 to B, 1 to C and 7 to D under a profile admitting those counts. Those are four separate paths. In family 1, a hop selects a cardinal or diagonal step through its direction draw and can select a different seeded arrangement from the grid bank. Profiles that admit additional primitives must specify their per-hop selection rule and inverse. The grid cadences below govern only grid choice.

Cells have integer coordinates 0 ≤ x < W and 0 ≤ y < H. Positive x is east and positive y is south. Cell index is yW+x. For grid g write π_g(x,y)=A[yW+x]. Bits 0 through 7 select N=(0,−1), NE=(1,−1), E=(1,0), SE=(1,1), S=(0,1), SW=(−1,1), W=(−1,0), NW=(−1,−1). East/west preserve y, north/south preserve x, NE/SW preserve x+y and NW/SE preserve x−y as exact integers.

**Line rotation.** For a starting cell p and unit direction v, let a and b be the greatest nonnegative integers for which p−av and p+bv respectively lie inside the rectangle. The ordered line starts at q=p−av, has length ℓ=a+b+1, and p is at index a. For distance d the destination is T_v,d(p)=q+((a+d) mod ℓ)v. The endpoint-to-opposite-end wrap consumes one step. A singleton line fixes its cell at every distance. Use widened integer arithmetic. This formula also covers rows, columns, unequal sides and distances longer than the line.

A hop on ID z is F_g,v,d(z)=π_g(T_v,d(π_g⁻¹(z))). Its inverse uses the opposite direction and the same distance on the same grid. In coordinates, switching from g to g′ is J_g→g′=π_g′⁻¹ ∘ π_g. Carry the ID unchanged and locate it in the destination grid before moving.

For each round r and current position i, compute h=h_min+U(h_max−h_min+1) on Stream(count,r,i). The grid schedule uses label select with the following addresses and rules. Here a fresh draw means the next draw on the indicated cursor, and the index of the first hop is zero.

| cadence | Grid selected for hop j |
|---|---|
| 0 | First U(G) on (0,0), reused for all r,i,j. |
| 1 | First U(G) on (r,0), reused within r. |
| 2 | First U(G) on (r,i), reused within that symbol and round. |
| 3 | Successive U(G) on (r,i), one per hop. Consecutive equal grids are valid. |
| 4 | First U(G) on (r,i). Subsequently draw t=U(G−1) and choose t if t<previous grid, else t+1. |

On Stream(dir,r,i) draw U(popcount(directions)) for every hop in forward order and index the list of enabled vectors sorted by ascending bit. Independently on Stream(dist,r,i) draw d=d_min+U(d_max−d_min+1) in the same order. The schedule depends on key, nonce, configuration, round and position, with no dependence on the current symbol. Generate the forward list even during decryption and traverse it backwards. This requires at most h_max entries for a single position.

Cadence selects a grid index within the one message bank. The round address r is zero for the foundation.

For symbol i apply F for j=0,…,h−1 in that order, with rounds r=0,…,R−1. The baseline round preserves positions. Decrypt by reversing round and hop order and inverting each hop. For a given direction the lines partition the rectangle. A cyclic rotation is bijective on each line, hence on their union. Relabeling cells by π_g, composing hops all preserve bijectivity. The byte codec is injective on byte strings, so decoding the inverse on the image recovers the original bytes.

## 6. Algebra and observables

* On one unchanged grid, consecutive hops along the same line combine by adding signed distances modulo that line’s length. For distance d on a line of length ℓ, each cycle has length ℓ/gcd(ℓ,d). If ℓ divides d, every cell on that line is fixed. Different diagonals can have different lengths. A turn onto another line can make order matter even on one grid, as V2 demonstrates. General mixed-direction runs must be composed in order.
* Each position still has a composition of permutations of S. Across an arrangement change the current ID can land on a line of a different length. For G=2, forced switching fixes the grid-index sequence after its first choice. Different instruction lists and arrangements can produce the same hop maps. Counting such lists overcounts distinguishable transformations.
* With fixed schedule context and no cross-symbol mixer, changing one encoded ID changes exactly one output ID, regardless of R. In the byte interface one changed byte can change one or both base-81 digits. Frequency preservation over the *whole* message follows only when the same substitution is shared across positions. Nonce and position dependent schedules invalidate that shortcut. Repeated-nonce experiments expose this separability but have a different adversary model from fresh-nonce encryption.
* An explicitly restricted profile can have a visible invariant. For example, on the 9×9 grid with one cardinal hop of distance 1, no substitution and one round, every direct symbol must encrypt to a different ID. An independent uniform ID equals its input with probability 1/81. With diagonal hops the fixed-point count depends on line lengths, including singleton diagonals. Evaluate the actual profile and observer model for any distinguishing claim.
* The header, exact payload length, codec expansion and profile are public. For this baseline, plaintext byte length is B/(wk). HMAC authenticates these observables and the payload. It provides no evidence of spatial confidentiality. Data-dependent table lookups, variable loop counts and rejection sampling warrant timing and cache analysis. Secret-indexed table access is intrinsic to this materialized design.

## 7. Authenticated ciphertext and rejection

| Offset | Bytes | Value |
|---|---:|---|
| 0 | 4 | ASCII RUNS, hex 52 55 4e 53 |
| 4 | 34 | P from §2, including the codec |
| 38 | 16 | Public message nonce |
| 54 | 8 | B as u64, exact payload byte count |
| 62 | B | Concatenated fixed-width encrypted IDs |
| 62+B | 32 | Full HMAC-SHA-256(K_mac, header ∥ payload), with header equal to the first 62 frame bytes |

This is encrypt-then-MAC over the original serialized bytes. Frame length is exactly 94+B. Encrypt by validating, reserving a nonce, constructing P, encoding, applying spatial hops, serializing and tagging. A given key, nonce, C and message have exactly one output, assuming the operation succeeds. The public encrypt entry point allocates a fresh nonce. Deterministic explicit-nonce encryption belongs in test/Lab interfaces. [HMAC definition, RFC 2104 §2](https://www.rfc-editor.org/rfc/rfc2104#section-2)

Different public nonces guarantee different complete frames. Spatial payloads alone can coincide, especially for short inputs, constant transforms or the empty message. Lab measures the payload separately.

Open by checking minimum size, magic, supported version/fields, checked arithmetic, exact total length, B mod w=0, m=B/w, m mod k=0 and limits. These bounded public checks may precede tag verification. Derive only K_mac and verify the full tag in constant time over original header and payload. Only then construct secret tables, parse individual IDs, invert the spatial hops and decode bytes. Any failure releases zero plaintext. Treat invalid input, wrong key and bad tag uniformly at the untrusted interface. Reject trailing frames, truncation, reserved values and authenticated but impossible decoded values. Empty input still requires authentication. Base64/hex, if later offered, wrap exactly one binary frame.

File APIs must authenticate the same bytes they subsequently transform. Use an immutable bounded ciphertext snapshot, including a private spool for mutable inputs. Decrypt into a private temporary destination and publish atomically only after all decoding checks pass. Clean up on failure and preserve the prior output. Apply equivalent transactional publication to file encryption. Large-file chunking, replay tracking, associated application metadata and session semantics need separate formats or protocol decisions. Replaying a valid frame to this stateless opener succeeds.

## 8. Research and caller interfaces

### Visible symbols and the binary frame

For displaying the raw spatial result, map each ID back to its §4 character. This shows what the spatial transform produces, without adding the header or authentication tag. The complete authenticated message uses §7. A text transport for that full frame can be evaluated later. The [earlier 80-character discussion](../research/visible-alphabet-discussion.txt) records the visual design leading to the addition of @.

### Library interfaces

Expose a small Rust spatial API to Core tests and Lab that accepts a validated grid bank, ID and explicit hop list, and returns the transformed ID or inverse. A second layer expands a seeded schedule. A third composes the codec and authentication. The high-level Rust API takes a key handle for encryption and key material for decryption, with generate_key, validate_configuration, encrypt, decrypt, encrypt_file, decrypt_file and selftest entry points. Explicit schedules, deterministic nonces, reduced domains and internal traces belong to research/test interfaces with no automatic fallback from authenticated opening. Log neither keys nor plaintext. Internal trace fixtures are permitted only with published synthetic keys/data. Classic has its own parser and API.

## 9. Deferred extensions after foundation evaluation

* A geometry extension must specify a finite indexed cell set, a total bijection between IDs and cells, a canonical indexing and reversible primitives. Different shapes of equal cardinality can transfer by ID after specifying each shape. Unequal cardinalities cannot support a total bijection on all IDs. A proposed restricted common alphabet, block encoding or augmented state must specify its image and inverse. Higher dimensions, virtual permutations, non-compass strides and fresh per-hop arrangements need named algorithms, budgets and vectors before wire use.
* A language profile can assign multiple distinct IDs to the same nonempty literal byte string. Propose a versioned table with a byte escape/fallback for every value, a reproducible order for overlapping matches, and separately keyed streams for table arrangement, segmentation and alias selection. Decode the actual IDs to their literal bytes. This inverse need not guess the encoder's segmentation. Include dictionary identity/digest in authenticated configuration. Specify token framing for small N, exact generation rules and limits before registration. No Unicode normalization, case folding or phonemic approximation unless original bytes are recoverable.
* Dummies must occupy reserved typed IDs or an unambiguous escaped frame. Decoding deletes only tokens explicitly marked as dummies. Padding needs authenticated unpadded length or a prefix-free length code, deterministic keyed generation and a bound on expansion. The byte 00 remains ordinary user data. Each feature gets its own toggle and domain label in a new revision.
* A candidate mixer for Lab is a sweep over the symbol array modulo N after each round. For a forward sweep copy the first element, then set y[i]=(x[i]+y[i−1]) mod N. Recover x[i]=(y[i]−y[i−1]) mod N from the intact output. Empty and singleton arrays are identities. For a reverse sweep reflect indices before and after the same operation. Alternate forward on even rounds and reverse on odd rounds. Undo the sweep before that round's inverse hops. This linear, unkeyed candidate permits measurement of diffusion and structured differences. Block boundaries, tails, streaming behavior and a decision to retain or replace it belong to Phase 4.
