# Runes

Runes is an experimental spatial cipher under design for an independent Rust library. **Phase 1 is paused for design review.** The companion Runes Lab is planned from the first implementation phase. No security level has been established.

## Project record

| Document | What it contains |
|---|---|
| [Original design](specifications/original-design.txt) | The complete supplied design and technical addendum. |
| [Runes Core draft](specifications/core-draft.md) | The corrected spatial primitive, deterministic parameter generation, encoding, proposed authenticated byte format and resource limits. |
| [Reference vectors](specifications/reference-vectors.md) | Fixed 9×9 foundation vectors, including a seeded multi-grid frame, plus the earlier 6×6 example and reduced controls. |
| [Review and phased plan](specifications/review-and-plan.md) | Open decisions, phase gates, correctness tests, benchmarks and cryptanalysis objectives. |
| [Project conversation](research/project-conversation.md) | The design discussion, worked examples, corrections, terminology sources and project transfer history in chronological order. |
| [Visible alphabet discussion](research/visible-alphabet-discussion.txt) | Historical discussion of printable ciphertext. The foundation adds @ for a total of 81 unique grid characters. |

## The 9×9 foundation

Each seeded arrangement contains the same 81 characters exactly once. In canonical index order:

```text
ABCDEFGHIJKLMNOPQRSTUVWXYZ
abcdefghijklmnopqrstuvwxyz
0123456789
!#$%&*+-=?@
§£¥ÆØÞæø
```

Raw symbol traces use those characters directly. The byte interface encodes every byte as two base-81 digits, preserving arbitrary text, whitespace and binary files.

Locate each input symbol and follow the direction and distance assigned to that occurrence. **Flanking** wraps from the last square of the current finite row, column or diagonal to its first square. On the canonical 9×9 grid the southeast line through R contains just H and R. From R, one southeast step lands on H.

One move on one grid suffices for the fundamental operation. Keyed profiles can vary the arrangement, direction, distance and number of hops for each position. Between grids, carry the current symbol ID and find it in the next arrangement. Each position has its own schedule, including repeated occurrences of the same input. Research claims must identify the profile and account for those separate schedules.

## Where work resumes

Review gates A1–A4 in the phased plan before implementing the spatial foundation. The fixed alphabet, dimensions and flanking rule are settled for the first implementation. Evaluate arrangement, direction, distance, hop count and grid switching with Lab before adding configurable geometry, repeated cell characters, virtual grids, linguistic transformations or other extensions. Runes Hash and Runes Protocol are outside these initial phases.
