# Integrated Runes message revision 3

## One starting sequence per message

Grids are numbered from 1 across each row, then down the region, then across regions. With the default layout, the three rows are 1–3, 4–6 and 7–9. The default starts with the list 1 through 9, shuffles it once with the message key material and cycles through that permutation. Each grid appears exactly once per cycle. The last landing grid has no effect on the next start.

The following example treats each letter as a spatial symbol and uses spaces to separate words.

```text
Symbols      G O B L I N   S A Y   H E L L O
Sequential   1 2 3 4 5 6   7 8 9   1 2 3 4 5
Custom       7 3 9 1 5 8   2 6 4   7 3 9 1 5
```

The text and file interfaces preserve every byte, including spaces. Preprocessing creates tokens and splits each token into one or more spatial symbols. The default vocabulary currently uses three symbols per token. The example illustrates the schedule at the input to the spatial engine.

## Independent counters

For zero-based spatial position i, read the starting grid and hop count at i. For each hop, read direction, distance and optional switching grid at the total number of hops already processed. Increment this hop counter even for distance zero. The counters advance in message order during decryption as well. Reverse the resulting walk for each individual symbol.

| Instruction | Behavior at index j |
|---|---|
| Fixed | Use the supplied value |
| Repeat | Use list position j modulo list length |
| Range | Draw from the inclusive range on each use |
| Shuffle | Shuffle the supplied list once and index it like Repeat |
| ShuffledGrids | Use Shuffle on all grid numbers from 1 through N, for grid selectors only |

Each shuffled list uses the existing HKDF role derivation and stream number zero with its own role. The roles are `cycle/start`, `cycle/hops`, `cycle/directions`, `cycle/distances` and `cycle/switch`. Iterate backward from the last list position to the second, swapping each entry with an unbiased draw from the first position through that position inclusive. The receiver regenerates each order from the key and message salt. The record holds the recipe once, regardless of message length.

## Protected instructions and compatibility

The [revision 2](integrated-v2.md) landing-symbol representation, encrypted ending-grid packing, authenticated payload and key-derived placement are unchanged. Each continuous walk uses the region determined by its own scheduled start. Ending identifiers inside the packed field remain zero-based offsets. The external grid numbers in configuration, presets and controls are one-based.

The protected default record is `03 00` followed by the packed endings. A custom record is `03 01`, the three-byte little-endian configuration size, the bincode configuration including the sequences, then the packed endings. The first three sequence variants retain their binary order. Shuffle and ShuffledGrids are appended. No public version tag or per-symbol starting-grid table is added.

Older records retain their original schedules. On read, zero-based starting and switching references are converted to one-based numbers. Revision 1 retains its original address decoder and revision 2 retains its fixed starting grid. New desktop preset files declare `grid_base` equal to 1. The loader migrates old unwrapped presets. When reusing old CLI flags or JSON settings, increment explicit start and switch numbers and both bounds of grid ranges by one.
