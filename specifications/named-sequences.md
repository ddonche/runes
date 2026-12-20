# Named sequences for integrated Runes v3

This opt-in extension implements the shared-source requirement following the [sequence review](../research/sequence-scope/README.md). The earlier proposed conversions of zero and nine are withdrawn. The default profile in [v3](integrated-v3.md) remains unchanged.

## Using the desktop

1. Open **Advanced settings → Grids & movement → Named sequences** and choose **Add sequence**.
2. Name it `steps`. Choose a repeating list and enter `7,3,4,1,2`. A shuffled list, fixed value or random range works too.
3. Choose **Named sequence** for **Hop count** and **Distance**. Select `steps` and **Literal** for each. Leave other fields alone. Choose **Apply settings**. Use **Save preset** to keep a copy for later.
4. Encrypt as usual. An updated reader opens the message with the key alone.

A list like `17,500,2,9000,43,1` contains six values. A string of digits like `8675309` starts as a single number in the source editor. Choose **Split digits** to turn it into `8,6,7,5,3,0,9`. Commas also preserve individual zero values. Direct grid settings retain their original nine-digit shorthand.

## Rules and timing

A binding stores a source name and one explicit rule. Names match exactly and must be unique and nonblank. A source cannot reference another source. Each field may use an ordinary v3 setting or bind to any source. Switching is available in **Switch grids per hop** mode, including on the first hop. Movement itself is unchanged.

- **Literal** returns the raw value.
- **Replace** takes comma-separated `input=output` pairs. Apply a single lookup to the raw value. If it has no entry, use the raw value. For example, with `2=4,4=6`, the list `2,4,6` becomes `4,6,6` in that binding only. This example supplies no defaults.

Every result must fit its field. Grid numbers run from 1 through the number of grids, counts from 1 through the work limit, directions from 1 through 8 clockwise from north, and distances from 0 through 4,294,967,295. Resource limits still apply to actual walks and encoded configurations. Duplicate replacement inputs, empty replacement tables, invalid outputs, unknown names and partially covered ranges fail validation before movement, even for an empty message. The seven phone digits can be used literally for distances. They cannot be used for directions until the user supplies valid replacements for both 0 and 9.

Let `i` count spatial symbols after preprocessing, starting at zero. Let `h` count hops from the start of the message, also starting at zero. A field takes its source's raw value at the following index, then applies its own rule.

| Index | Fields |
|---|---|
| `i` | Starting grid, hop count |
| `h` | Switching grid, direction, distance |

For `steps` above the first symbol takes 7 hops with distances `7,3,4,1,2,7,3`. The second takes 3 hops with distances `4,1,2`. A zero-distance hop still advances the hop index. Decryption regenerates paths in message order and walks each path backwards.

Fixed sources return the same value each time. Repeating and shuffled lists index modulo their own length. Each binding of a shuffled list uses the same v3 shuffle with the role `cycle/named/` followed by the exact UTF-8 name. Each binding of an inclusive range starts its own copy of the same stream at address zero under that role and uses the integrated range sampler once per use. Consequently the nth draw agrees for every reader of that source, even when one has advanced further. Renaming a generated or shuffled source changes its derivation role. Ordinary unbound fields keep their existing rules.

## Compatibility and storage

The [Core configuration](../crates/runes-core/src/runes/mod.rs) now includes `sources: Vec<NamedSource>`. Rust callers constructing every field explicitly should add `sources: vec![]` or supply definitions. Old JSON presets default to an empty list. Desktop preset files are local configuration files and include the raw settings. Keep them private.

The protected instruction record keeps `03 00` for the default profile and `03 01` for ordinary custom configurations. A nonempty source table uses `03 02` followed by the three-byte little-endian configuration size, configuration bytes and packed endings as before. The configuration appends the source list after the seven previous fields. Each entry stores a name and original sequence. The appended `Sequence::Named` variant holds a name and the rule, either `Literal` or `Replace` with ordered unsigned 32-bit pairs. The source table is stored once, including any unused definitions. All fields reside in the existing protected instruction material. The spatial payload and message framing are unchanged.

Readers predating this extension cannot open messages containing a source table. Readers with the extension continue to read the earlier formats. See the [CLI examples](../crates/runes-cli/CLI.md#named-sequences) and [functional checks](../research/named-sequences/README.md).
