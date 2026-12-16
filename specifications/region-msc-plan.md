# Continuous regions and Manually Scalable Cryptography

**Plan for review, December 2026.** The first proposed implementation is a Runes Lab reference model for continuous regions. A decision to promote a Lab profile to a Core format comes after evaluation. The author's [architecture brief](../research/architecture-brief-2026-12.md) records the requirements.

## What the repository already establishes

| Baseline | What it establishes | How it enters the study |
|---|---|---|
| Jacket Cipher | The photographed 6×6 grid, shared distance sequence and directional finite-line flanking. `GOBLIN` gives `BODWLN` under the documented cardinal convention and `BPIGLN` under the eight-direction convention. Long-message digit alignment remains an open historical detail. | Hand-executable reference, historical attribution and timed manual tasks. [Jacket Cipher record](../research/jacket-cipher/README.md) |
| Runes Core revision 2 | One unique instance of each of 81 IDs per grid, independent position schedules, seeded arrangements and authenticated byte/file operations. On a grid change Core locates the current ID in the chosen arrangement. | Regression fixtures F1–F4 and an executable control for the region geometry. [Core specification](core-draft.md) · [Vectors](reference-vectors.md) |
| Known bias | On the earlier two-candidate test the default identified 237/256 notes and 253/256 images. Positions can return to their starting ID under fresh nonces. | Retain original datasets, observer rule and eight-grid comparison. [File trials](../research/system-trial.md) · [Position measurements](../research/position-prediction.md) |
| One-setting trials and orthogonal finish | A separate Lab experiment measured each setting on full files. Four fixed hops and the same-grid cardinal finish each brought this particular observer close to chance. Extending distance alone increased the return rate. | Controls for isolating effects. These results apply to revision 2 spatial prefixes on individual grids. Region results are prospective. [Paired trials, proof and fixture](../research/profile-trial.md) |
| Symbolic design | The original design proposes linguistic transformations. Core §9 defers them and outlines losslessness. The present byte codec uses two base-81 digits per byte. | Preserve that byte path as the codec control. Attribute the early computerized Jacket connection to the designer's account and seek original artifacts for historical details. [Original design](original-design.txt) · [Visible alphabet discussion](../research/visible-alphabet-discussion.txt) |

This adds research branches to Phases 3 and 4 of the [existing roadmap](review-and-plan.md). The historical, grid-switching, continuous-region, and orthogonal variants each need a distinct experiment identity. Runes Hash and Runes Protocol stay outside this investigation.

## R1. A region that can be inverted by hand

A **cell** is a physical position. A **grid** is one seeded permutation of the alphabet. A **region** joins adjacent grids in one coordinate system. Start with 9×9 constituent grids. For a layout with C grid columns and R grid rows, W=9C and H=9R. Use zero-based x to the right and y downward. Number grids left to right, top to bottom. At (x,y) the grid index is floor(y/9)·C + floor(x/9), and the local cell is (x mod 9, y mod 9). A 3×3 layout has 729 cells and nine occurrences of every ID. A rectangle such as 2×1 is an essential test case.

Propose one independent shuffle per grid address using the existing unbiased shuffle under region-specific key derivation. Include layout, profile version and switches in the public context. Use separate role labels for grid, position's starting grid, hop count, directions, distances and optional finishing offsets. Use the existing nonce authority for a future authenticated profile. A fixed starting grid and a uniform secret-derived starting grid per position are separate controls. Generate instructions from the key, nonce, profile and encoded position, including hop index where applicable. Two occurrences of the same input have separate schedules.

1. Locate the input ID in its starting grid and convert its local cell to global coordinates.
2. For direction vector v, enumerate the maximal in-bounds line through that cell in direction v, from its first to last region cell. For current index j on a line of length L and distance d, take index (j+d) mod L. Internal grid seams are ordinary adjacent cells. A singleton diagonal stays fixed. Turns select a new line through the current global cell. Keep the exact cell between hops even if a matching label occurs elsewhere.
3. For the endpoint, record either (ending grid index, ending symbol ID) or an exact region cell index yW+x. The pair resolves uniquely because that ID occurs once in the ending grid. Decode to that exact cell, traverse the original hops backwards with opposite directions, verify the recovered starting grid against the chosen start rule where applicable, then read its ID. The starting-grid rule for an authenticated baseline must be reproducible before decoding the plaintext.
4. Initially expose these operations only to Lab with explicit layouts, seeds and hop lists. Compare a step-by-step boundary walker with the indexed-line formula across all starts, all eight directions, full laps, large distances and short diagonals. Check dimension products, grid counts, allocation and per-message work before allocation. Select numeric limits from measured resource budgets before wire design.

**Proposed hand fixtures.** Build an 18×9 region. The left grid's local cell (u,v) holds ID 9v+u. The right grid's holds 9v+((u+1) mod 9). These fixtures define expected traces for an independent region implementation.

| Start and movement | Expected trace or endpoint | What it checks |
|---|---|---|
| (8,0), SE 1 then N 2 | (9,1) ID 10, then (9,8) ID 73. Reverse with S 2 and NW 1 to (8,0) ID 8. | Diagonal seam crossing, vertical region wrap, reverse order |
| (17,1), SE 1 | (16,0) ID 8 | The full finite diagonal contains (16,0) and (17,1) |
| (0,0), W 1 | (17,0), right grid, ID 0 | Different cell, same symbol |
| (1,0), W 1 | (0,0), left grid, ID 0 | Same starting grid, instruction and ending glyph as the preceding example. The ending grid distinguishes the inputs. |

**Display and endpoint decision.** A single glyph from the 81-character repertoire carries 81 possible values. Arbitrary endpoints in a 729-cell region require 729. A simple Lab representation is a fixed-width cell index or the grid/ID pair. For display, two such cell indices can be packed into three base-81 glyphs since 729²=81³. Specify grouping, authenticated count, canonical remainder for odd lengths, invalid values and header/tag transport before adopting a text format. Report final glyphs and UTF-8 bytes per input byte, including metadata. Exact coordinates expose public spatial information. A grid/ID pair exposes the grid index and glyph directly. Record what the observer actually receives for each representation.

### Proposed walk notation

The versioned [instruction notation](instruction-notation.md) gives the text and binary grammars, sequence indexing, and optional protection envelope. The shorthand below illustrates the original design discussion.

To encrypt one symbol, locate it in the specified starting grid, follow its instructions and write its ending cell. To decrypt it, rebuild the layout, start at that ending cell and undo the hops last to first. Read the symbol at the cell you reach. The endpoint already identifies the ending grid. The starting-grid setting selects an occurrence during encryption and can serve as a check after reversal.

Here is one proposed spelling of the designer's repeating schedule. `demo` names a shared layout definition containing the shuffle version and the seed for each grid. An instruction packet can supply that definition inline or refer to an agreed copy.

```text
layout = demo
grids = [A1 A2 A3 / B1 B2 B3 / C1 C2 C3]    # each grid is 9x9
movement = continuous
start = A1
hops = repeat(7,3,4,1,2)
direction = repeat(1,2,5,4,6,3,7,8)
distance = repeat(1,17,2,5,500)
```

For this notation, 1 through 8 mean N, NE, E, SE, S, SW, W, NW. Start each list at its first entry for a new message. Read one hop count and starting grid per spatial input symbol. Read one direction and distance per hop, carrying those two cursors across symbol boundaries. A constant repeats indefinitely. A named sequence such as `K = repeat(7,3,4,1,2)` can supply several fields, each indexed at that field's cadence. A profile can also name a deterministic generator and its parameters. The layout definition specifies the movement mode: continuous movement crosses seams as it walks; in the existing grid-switching mode a per-hop `grid` sequence selects the arrangement and the current symbol is located in it before moving. The inverse uses those same grid selections in reverse order.

The first symbol gets `N1 NE17 S2 SE5 SW500 E1 W17`. The next gets `NW2 N5 NE500`. For a coordinate check, suppose the first input symbol occupies `A1(8,4)`, using zero-based local (column,row). Its seven hops on the continuous region end at `B3(3,4)`, global (21,13). Record that one cell. Starting there, `E17 W1 NE500 NW5 N2 SW17 S1` returns to `A1(8,4)`. Grid seeds determine which symbol is read there.

For a future protected packet, serialize the shared instructions once, followed by one endpoint per position or an authenticated reference to the endpoint list. A candidate is ChaCha20-Poly1305 with a dedicated key and a unique nonce per packet. Encrypt the instruction bytes and bind the version, layout reference and ordered endpoints to the same authentication tag, either as encrypted fields or associated data for fields intended to be public. This is a proposed transport for the shorthand. The historical spatial-only experiments retain their own profile identities. [RFC 8439 §2.8](https://www.rfc-editor.org/rfc/rfc8439#section-2.8)

## R2. Separate four measurements

For each position let S and T be the start and end cells and let a(c) give the symbol in cell c. Save evaluator-only traces alongside public challenge records using synthetic fixtures. Score:

| Observable | Statistic | Ideal control for nine 9×9 grids |
|---|---|---|
| Cell return | fraction T=S | 1/729 |
| Symbol return | fraction a(T)=a(S), also count same symbol in a different cell | 1/81 total, 8/729 in a different cell |
| Cell distribution | histogram of T by start, including starting grid, row, column, seam, corner and line length | each endpoint 1/729 |
| Symbol distribution | histogram of a(T) conditional on input ID and starting-grid policy | each ID 1/81 |

The ideal control assumes a uniform endpoint conditional on each start and a fixed layout with equal multiplicities. Observed returns can deviate in either direction. A pooled histogram can hide a strong conditional effect. Report effect sizes, uncertainty by independent key, and both sparse-bin counts and support. Enumerate toy cases exactly. Keep hidden cell observations out of an observer's inputs unless the chosen format reveals them.

Run 1×1 first. With matching layout and explicit schedules its paths must agree with the single-grid engine. Then compare 3×3 continuous movement with a nine-grid Core bank under the same alphabet, messages, resource budget and specified draw distributions. Include 1×3 and 3×1 rectangles to isolate shape at fixed cell count. Start with the same distance range, then test distances scaled to region size as a separate factor. Record actual seam-crossing frequency and the number of distinct grids visited. A short walk may never exercise much of a large region. Test starting-grid choice, hop count, direction mask, and distance range individually.

Replay the published equal-length notes and image challenge with fresh keys and unique nonces. Give the observer only the public endpoint representation and the same candidate documents. For (grid,ID), run the earlier ID-match score first and a separate full-representation evaluation. For public coordinates, a secret arrangement can hide the ending ID. Label any evaluator-assisted ID score separately and evaluate a coordinate-only observer using public information. Add held-out document pairs after the historical reproduction. Compare known-position prediction in the same exposure model. Identify results for each geometry and public format, including failures and null results.

## R3. Orthogonal movement as a separate factor

On one fixed W×H region choose independent, uniform offsets U in 0…W−1 and V in 0…H−1 per encoded position, independently of the preceding endpoint. Perform an east move then a south move on that same region. W or H steps can represent zero net displacement. Keep the entire region fixed between the two axes. Undo south then east. No diagonal rule changes.

For any preceding cell (x,y) and target (s,t), exactly one pair satisfies U=(s−x) mod W and V=(t−y) mod H. This proves conditional uniformity of the endpoint under ideal draws. Every symbol then has probability equal to its multiplicity divided by WH. The argument uses cardinal row and column cycles. The keyed implementation uses reproducible pseudorandom draws, and the theorem alone establishes neither message confidentiality nor authentication.

Enumerate all WH starts and WH offset pairs on toy layouts, rectangles and the 27×27 example, including full wraps and inverse checks. Compare four arms on matched prefixes: ordinary single-grid hops, the same hops plus finish, region-only hops, and region hops plus finish. Include a finish-only control to measure how much endpoint uniformity the finish supplies by itself. Run the file observer and measure extra bytes, processing time and peak memory. An independently shuffled layout between the two axes can reduce destination support, as the existing transpose counterexample shows.

## R4. Reversible pre-encryption symbolic transformation passes

Runes Lab will study an optional sequence of reversible passes between the original input bytes and spatial encryption. The objective is to disrupt predictable alignment between source characters or byte spans and the positions that receive spatial movement schedules. A pass can merge a sequence, vary its representation, or insert positions with no corresponding source byte. A length-preserving or expanding transformation can serve this objective. Compression ratio and resistance to a particular observer are separate measurements.

### Processing order and reversibility

1. Begin with literal tokens representing the exact input bytes. Apply the configured passes in order. Each pass consumes the previous pass's token stream. Its inverse must recover that precise stream for every permitted encoding choice.
2. Serialize the final internal token IDs into a uniquely decodable sequence of spatial symbols. A token may require several radix-81 digits. The token vocabulary, the spatial alphabet and the glyphs used to display a complete frame have separately specified mappings. Assign each resulting spatial position its own movement schedule.
3. On opening, verify the authenticated frame, reverse the spatial movements, parse the internal token stream, and undo the passes in reverse order. Only then emit the recovered bytes. For every input byte string and every allowed set of pass choices, the output must equal the original byte for byte.

Use configurable, versioned dictionaries. Initial entries may include `str`, `spr`, `sh`, `th`, `ch`, `dr`, `ing`, `er`, `es` and `ng`. First-pass entries match exact byte sequences. Later-pass entries can match sequences of earlier token IDs. Each replacement carries an unambiguous expansion in its own pass's vocabulary. Preserve a literal path for all 256 byte values, including NUL and invalid UTF-8. Case, whitespace and normalization-sensitive text retain their original bytes.

### Experiments

| Mechanism | Forward choice | Inverse and first check |
|---|---|---|
| Fixed sequence substitution | Scan left to right, choose the longest eligible entry, and use a declared tie order. Emit an unmatched byte literally. | Expand each replacement to its exact input sequence. Test overlapping entries and incomplete matches at end of input. |
| Pseudorandom substitution selection | At each eligible match under the fixed scan policy, use a keyed draw to accept it or emit the next literal and advance one byte. Record the acceptance probability in the profile. | The emitted token identifies the decision. Test acceptance probabilities zero and one as controls. |
| Variable tokenization | At each boundary, choose among eligible segment lengths, including a literal. The same plaintext can then follow different valid parses across fresh nonces. | Expand the parse actually encoded. Freeze two fixtures with identical source bytes and different boundaries. |
| Multiple representations | With boundaries fixed, choose among distinct alias IDs for one sequence. Specify their selection weights. | Every alias expands to the same prior-pass sequence. Exercise each alias and count its frequency. |
| Multiple passes | Compose ordered, versioned transformations with distinct pass IDs. A later pass can replace a sequence containing earlier replacements. | Invert the last pass first. Verify intermediate token streams as well as the final bytes. |
| Dummy insertion | Insert typed dummy tokens at selected positions, including boundaries. A literal and a dummy have distinct codes. | Remove only the inserting pass's dummy tokens. Test adjacent dummies, empty input and genuine literal data resembling a control code. |
| Padding | Pad to a declared bucket in a specified unit. Encode the exact removable extent unambiguously inside the authenticated format. | Remove exactly that extent. Test exact boundaries, one unit over, malformed counts and resulting public lengths. |

**Worked pass-order fixture.** The six ASCII bytes `string` can become `[STR, ING]` in pass 1. Pass 2 can replace that exact pair with `[T]`. On opening, `T` expands first to `[STR, ING]` and then to the six bytes. An alternate pass-1 parse is `[literal(s), literal(t), literal(r), ING]`; the same pass-2 rule leaves that sequence intact. These names denote internal IDs. The number of spatial positions follows from their serialization.

Bind the dictionary digest, pass order, grammars and choice policies to the authenticated profile. Derive separate pseudorandom streams by pass index and purpose for eligibility, segmentation, aliases, dummies and padding. Pin keys and nonces only in synthetic fixtures. Bound pass count and expansion at each inverse stage. Reject unknown IDs, ambiguous framing, truncated escapes and expansion beyond those bounds before releasing any plaintext.

### Evaluation and approval

Use the existing two-base-81-digits-per-byte codec as the control. Test each mechanism alone where possible, then named combinations such as variable segmentation plus aliases, two ordered substitutions, and dummies plus padding. For comparisons, hold the input corpus, spatial profile and observation budget fixed. Use fresh nonces for ordinary encryption trials. Keep paired synthetic traces for isolating individual effects.

* **Alignment.** Trace each source byte span through pass boundaries to the spatial positions it supplies. Record positions per span, spans merged, positions introduced by dummies or padding, and how often repeated plaintext retains the same boundaries across encodings.
* **Frequencies and distinguishability.** Measure internal token frequencies and visible ciphertext-symbol frequencies separately. Repeat the published two-document test using only information available to the observer. Compare length-only guessing with full-frame guessing and report accuracy on equal-observed-length pairs where available. Keep the alignment traces private to the evaluator.
* **Length and cost.** Record token counts, spatial positions, full-frame bytes and rendered glyphs per input byte. Report length distributions for repeated messages, expansion on binary data, encode/decode throughput, latency and peak memory. A favorable frequency histogram or compression ratio alone supplies no confidentiality finding.

Approve dictionary provenance, token serialization, pass limits, expansion bounds and the first experimental profile before implementation. Require independent byte-level vectors, malformed-stream tests and exact round trips on arbitrary binary input before evaluating combinations.

## R5. Manually Scalable Cryptography as a proposed classification

Use **Manually Scalable Cryptography (MSC)** for the proposed class of parameterizable constructions having a practically hand-executable configuration whose fundamental transformation mechanisms remain invariant under computational expansion. For Jacket → Runes the proposed invariant is locating a symbol, traversing assigned directed finite lines, and reading the destination. Document explicit schedule choices and their inverses. Record HKDF, nonce handling, authentication, optional tokenization and the finish separately so properties supplied by those layers receive the appropriate attribution.

Evaluate **computational scalability** by varying capacity and cost: grids, region size, hops, setup time, human time per symbol, error rate, correction effort, CPU latency, memory and expansion. Evaluate **cryptographic scalability** by measuring changes in observer success and resource costs under a declared threat model. More cells, larger keys, or slower execution alone supply no evidence of that improvement. The case study asks which expansions produce reproducible security gains, what those gains cost, and what limitations persist.

For the manual witness, publish the Jacket worksheet, starting alignment and key-rotation convention for the test, record allowed memory aids, and have independent readers encrypt and decrypt short and longer messages by hand. Record practice, errors and recovery. Agree ahead of time on what counts as practical for that task. Trials can establish feasibility without making claims about historical deployment or secrecy.

**Literature leads for the paper.** These are candidates to examine. For each, reconstruct one manual trace, identify the proposed invariant and scaling parameter, distinguish software automation from parameter expansion, and collect original analyses and independent critiques. Record inconclusive classifications.

| Candidate | Primary starting point | Question for the review |
|---|---|---|
| Hill | [Hill, 1929](https://doi.org/10.1080/00029890.1929.11986963) | Which matrix dimensions admit practical hand computation, and how does scaling affect known-plaintext behavior? |
| Solitaire | [Schneier's algorithm](https://www.schneier.com/academic/solitaire/) | Which expansions preserve the deck operations, and which require a new algorithm? |
| ElsieFour | [Kaminsky's specification](https://eprint.iacr.org/2017/339) | Which parameters can scale while retaining its hand-operated state updates? |
| LS47 | [Author's project](https://github.com/exaexa/ls47) | Which properties carry over from LC4 and which depend on the 7×7 design? |
| Sniph | [Designer’s description](https://snerx.com/sniph.pdf) | Can the stated manual and multidimensional procedures be reproduced, and what independent analysis exists? |

The eventual paper should identify the proposed definition, criteria and counterexamples, the historical evidence, formal models, matched comparisons, failed hypotheses, limitations and open questions. A claim of modern security requires a separate argument for a specific configuration and threat model.

## Delivery order and decisions for review

| Stage | Deliverable after approval | Acceptance gate |
|---|---|---|
| 1. Geometry | Lab region layout, exact cell and grid/ID endpoint types, independent stepwise oracle, hand fixtures | All explicit walks invert; region seam, diagonal endpoint, repeated ID and 1×1 equivalence tests pass |
| 2. Region baseline | Deterministic schedules, re-creatable starting grids, a bounded Lab record, matched raw and public observations | Independent reproduction of a seeded multi-grid-region vector, exact byte recovery, authenticated malformed records release zero output |
| 3. Bias and finish | Four metrics, prior file challenge, paired region/finish controls, performance and public-observer report | Record every arm, including negative results and uncertainty, before selecting a candidate |
| 4. Codec | One reversible feature per experiment, transport and expansion results | Independent byte-level vectors and malformed-input tests for each toggle before combinations |
| 5. MSC and publication | Manual feasibility record, literature matrix, machine measurements and archived datasets | Independent reproduction on another machine, review of the invariant and claims, explicit release decision |

**Decisions requested before region implementation.** Approve rectangular tilings of 9×9 permutations as the first geometry and 1×1, 2×1 and 3×3 as required fixtures. Choose the first Lab endpoint representation (proposed: exact cell internally, with both external representations evaluated). Choose the default start rule for that experiment (proposed: uniform per position plus a fixed-grid control). Approve the observer's access to endpoint metadata, the complete-frame display budget, resource limits, experiment size and manual feasibility criteria before the corresponding runs. A new public wire profile, dictionary, and changes to shipping defaults each need their own review.

For each run archive the hypothesis, exact profile identity and bytes, seeds for public fixtures, key/nonce policy, source revision, toolchain, hardware, dataset identities, query budget, independent run count, success measures, uncertainty, timing and peak memory. Preserve old data and append errata or replications as new records. Release only synthetic research keys where disclosure is part of the experiment. Keep keys for blind trials out of public scoring inputs.
