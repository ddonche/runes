# Runes Core conformance review · 20 December 2026

**Decision — retain [33b98c0](https://github.com/ddonche/runes/commit/33b98c0ab0b318b70f5037be064fc4ac46a4c783) as the candidate for the first integrated experimental baseline. Approval is pending.** The current implementation matches the corrected spatial walk, scheduling and instruction protection model. The original specification contains additional requirements for which the implementation or approval record is incomplete. No change to the cipher, defaults, packages or historical findings was made for this review.

The [candidate manifest](candidate.json) fixes the exact source, dependency lock, specification tree, desktop and CLI artifacts, dictionary and settings. The [testing plan and execution record](plan.md) distinguish completed conformance checks from future work. The Lab test addition is separate from the reviewed implementation.

## Decisions needed before designation

| Decision | What the candidate does | What remains to settle |
|---|---|---|
| D1 · Freshness | Core requests 19 random bytes per message. All 19 bytes participate in derivation. The instruction AEAD uses the first 12 bytes as its nonce under a derived key. Integrated Core has no per-key allocation ledger or public test-salt input. | Original §§7 and 19 require unique nonces. The later KIC reference describes random salts. Decide whether probabilistic freshness meets the experimental contract. The historical counter authority is a different API. |
| D2 · Independent parameters | Separate roles cover grid generation, shuffled sequences, walks, symbolic passes, placement and instruction protection. Generated ranges inside one walk consume a shared stream for that spatial position. Passes use one symbolic role with streams indexed by pass number. | Decide whether separate counters and draws suffice, or the earlier requirement for independently derived parameters mandates distinct streams per generated field and purpose. The implementation provides the former. |
| D3 · Instruction interface | V3 uses typed configuration, serialized binary instructions, reproducible grids and mandatory protection. RINS/1 text, named shared generators, independent region selectors and explicit per-grid seed lines belong to the earlier Lab notation. | Decide whether v3 configuration is sufficient for this baseline. The integrated API cannot import a RINS/1 program or bind one named generated source to two fields. |
| D4 · Scope of the baseline | The released system implements a bounded 2D profile with the passes and application interfaces below. It lacks several controls from original §§16–20 and the R4 research plan. | Accept the bounded profile with the listed exclusions or identify the requirements that must be completed first. Do not classify unimplemented controls as evaluated. |

**Recommendation.** If the aim is to document the application that exists today, approve a narrowly scoped, versioned snapshot with explicit exceptions. If full original-specification conformance is required, keep designation pending. These are scope decisions. This audit does not authorize changes.

## Review basis

The [original design](../../specifications/original-design.txt) sets the project goals. Later explicit corrections govern the current implementation. The [region brief](../architecture-brief-2026-12.md), [R4 plan](../../specifications/region-msc-plan.md), [notation](../../specifications/instruction-notation.md), [KIC reference](../../specifications/kic.md), [revision 2](../../specifications/integrated-v2.md) and [revision 3](../../specifications/integrated-v3.md) document successive decisions. Proposals and historical experiments are not presumed mandatory. An absent approval record is marked for review without inferring that the choice was prohibited.

| Superseded interpretation | Current requirement and implementation |
|---|---|
| Independent coordinate wrapping | Follow the complete finite row, column or diagonal. A one-cell diagonal stays in place. A continuous region flanks at the outer edge. |
| One walk for the entire message or one fixed starting grid by default | One reusable starting sequence per message. Advance start and hop count by spatial symbol. Advance direction, distance and optional grid selection by individual hop. |
| Visible numerical region addresses | Emit the landing label and place the ending grid inside the protected instructions. Retain revision 1 address decoding for compatibility. |
| Public configuration or a second envelope around the entire message | One KIC string. The configuration and endings enter instruction encryption. The ordered spatial payload participates in authentication. The shared key is external. |
| Earlier short distance ranges and fixed grids | The current defaults are those in the manifest. Historical settings and measurements stay attached to their original implementations. |

## Findings against the implementation

### Spatial transformations

| Finding | Evidence and disposition |
|---|---|
| **Conforms** · Cycles and numbering | [Sequence and Engine](../../crates/runes-core/src/runes/spatial.rs) support fixed, repeating, inclusive generated and shuffled list sources. All-grid shuffles apply to grid selectors. The default permutation of 1–9 is prepared once, then reused. A new symbol does not inherit the previous landing grid. Lists can have distinct lengths. Zero distance still consumes a hop. The release tests cover the two 14-symbol examples and a cycle crossing regions. |
| **Conforms** · Arrangements and flanking | The engine constructs a permutation of all numeric labels per grid and an inverse lookup table. It uses descending Fisher–Yates, a grid-specific stream address and bounded draws. [Flanking](../../crates/runes-core/src/grid.rs) computes the finite line and wraps within it. The engine reverses hop order and direction. A seam crossing reads the destination grid's label. |
| **Conforms with mode restriction** · Regions and switching | Continuous mode selects a region through the scheduled flat start and remains in that region during that walk. Switch mode relocates the symbol into the selected arrangement before each movement, including the first. It flanks within one grid. These are mutually exclusive modes. There is no combined seam traversal and explicit region jump within one walk. The first-hop convention agrees with RINS/1. |
| **Bounded** · Geometry and domains | All constituent grids share dimensions and numeric domain. Width × height must be at least two. Every label occurs once per grid and may recur across grids. Region layouts are rectangular, 2D and materialized. No within-grid duplicate labels, caller-defined alphabet mapping, heterogeneous regions, virtual or higher-dimensional grids. Earlier discussion deferred several of these. |
| **Partial** · Original §§8, 16 and 18 | Directional flanking is the sole movement primitive. The application exposes sequences for selecting existing grids, with no independently configurable arrangement generator per hop or grid-switch probability. Separate transformation rounds and cross-symbol mixing are absent. Multiple hops and multiple symbolic passes are distinct from rounds. No automatic orthogonal finish was added. |

### Symbolic processing

The [codec](../../crates/runes-core/src/runes/symbolic.rs) begins with literal byte IDs, applies passes in order and reverses them in reverse order. The built-in dictionary includes the ten requested patterns `str spr sh th ch dr ing er es ng`, 1,510 text entries in total, and seven explicit whitespace or punctuation entries. Custom bytes and prior-token sequences are supported. With four representations the default vocabulary is (256 + 1,517) × 4 = 7,092 IDs. Each takes three base-81 spatial symbols.

**The scheduling unit is a spatial symbol.** The 14-letter illustration omits separators to explain the counters. Actual input spaces are preserved. The literal text `GOBLIN SAY HELLO` is 16 ASCII bytes and does not promise exactly 14 walks. This follows the later R4 and revision 3 specifications.

| Mechanism | Implemented scope |
|---|---|
| Substitution and variable parsing | Longest match or uniform selection among a literal and matching prefixes. No separately tunable acceptance probability. |
| Representations | A uniform number of alias IDs per prior token. No custom per-token weights. |
| Ordered passes | Includes multi-layer ID dictionaries. Custom dictionary contents travel inside the protected configuration. No procedural dictionary generation, separate dictionary digest or independently versioned pass registry. |
| Dummies and padding | At most one dummy after each token per dummy pass with probability 1/n. No separate leading or empty-stream insertion control. Padding uses typed trailing tokens up to a specified multiple. No arbitrary bucket policy. Both passes are absent from the default. |

### Instruction handling and application boundaries

- **Verified path.** [Desktop transform](../../crates/runes-desktop/src/main.rs) and [CLI run](../../crates/runes-cli/src/main.rs) both call [integrated encrypt and decrypt](../../crates/runes-core/src/runes/mod.rs). The default configuration uses continuous 3×3 tiling, 9×9 cells per grid, one region, a shuffled grid cycle, 1–4 hops, directions 1–8, distances 1–4,294,967,295 and the two passes above. The CLI's optional JSON example is a different profile.
- **KIC.** [Message handling](../../crates/runes-core/src/runes/message.rs) uses 24 public salt glyphs followed by one interleaved body. Four distributed glyphs carry the authenticated record length. The length is outside instruction encryption. Key-derived slots carry the sealed instruction record including its 16-byte tag. No public separator splits instructions from payload. The public salt has a fixed location. This establishes the framing rule only.
- **Authentication.** The instruction plaintext is the versioned configuration recipe and packed ending-grid identifiers. Associated data covers the domain, salt, three-byte length and ordered spatial payload. The opening path extracts bounded framing data, verifies the tag, then parses configuration and executes inverse walks. The shared 32-byte key never travels as a message field. This modern KIC meaning differs from the legacy key-embedding language in §7.
- **Display.** A default landing label selects one character from the fixed 81-character alphabet. Grids larger than 81 cells encode each label with multiple glyphs. These are label IDs, distinct from revision 1 region coordinates. Continuous endings are local grid offsets within the scheduled region. Explicit-switch endings use flat offsets and are checked against the final hop.
- **Specification coverage.** V3 stores a protected revision and default/custom indicator. There is no application-level registry of stable custom profile IDs. A public binary frame with public version metadata was superseded by the single-string requirement. The standalone v3 document still relies on v2 and source for the codec, bincode schema, placement, role strings and sampling details. RINS/1's generated-source semantics differ from the integrated engine. Portable independent reimplementation has not been verified.
- **API separation.** Configuration validation is available on the integrated type. Key-file and file handling are application helpers. The [crate-root functions](../../crates/runes-core/src/lib.rs) for keys, file encryption, configuration validation and self-test refer to the earlier foundation. They are not equivalent high-level integrated entry points. The desktop migrates old presets. Older CLI JSON grid indices require manual conversion to one-based numbers.
- **Implementation restrictions.** Core buffers messages. Caps include 8 MiB of input bytes, 8,388,608 total cells, 8 MiB of serialized configuration, 16,777,215 sealed record bytes including the tag, 67,108,864 output glyphs and 67,108,864 total hops. Per-path allocation, token, vocabulary, dictionary and cumulative work checks can reject smaller inputs. A valid configuration does not promise every input fits. Applications cap ciphertext file reads at 128 MiB.
- **Remaining project scope.** [Jacket Cipher](../jacket-cipher/README.md) is preserved as documentation and examples. The workspace lacks standalone Classic, Node and WASM crates. Hash and Protocol remain explicitly deferred. No repository-level license file was found at the reviewed commit. Resolve licensing before presenting the source as licensed for open-source redistribution.

## What the checks establish

The tests confirm the exercised recovery and rejection contracts on Windows x64. They do not establish universal reversibility, independent implementation interoperability, parameter independence, cryptographic security or MSC classification. No prior research result is reassigned to this revision. No statistical or attack experiment ran during this audit.
