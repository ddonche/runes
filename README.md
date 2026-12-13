# Runes

Runes is an experimental spatial cipher under design for an independent Rust library. **Phase 1 is paused for design review.** The companion Runes Lab is planned from the first implementation phase. No security level has been established.

## Project record

| Document | What it contains |
|---|---|
| [Original design](specifications/original-design.txt) | The complete supplied design and technical addendum. |
| [Runes Core draft](specifications/core-draft.md) | The corrected spatial primitive, deterministic parameter generation, encoding, proposed authenticated byte format and resource limits. |
| [Reference vectors](specifications/reference-vectors.md) | The author's 6×6 example, inverse checks, seeded multi-grid traces, authenticated frames and rejection cases. |
| [Review and phased plan](specifications/review-and-plan.md) | Open decisions, phase gates, correctness tests, benchmarks and cryptanalysis objectives. |
| [Project conversation](research/project-conversation.md) | The design discussion, worked examples, corrections, terminology sources and project transfer history in chronological order. |
| [Visible alphabet discussion](research/visible-alphabet-discussion.txt) | The supplied discussion of repeated grid characters and the proposed 80-character repertoire for displaying ciphertext. Core §§4 and 8 describe the candidate occurrence rule and text rendering. |

## The rule to preserve

Locate each input symbol and follow the direction and distance assigned to that occurrence. **Flanking** wraps from the last square of the current finite row, column or diagonal to its first square. On the 6×6 board filled with A–Z then 0–9, the southeast diagonal through L contains just E and L. One southeast step from L lands on E. Clockwise unit moves starting north encrypt **GOBLIN → AJCEOS**. Six northward unit moves, one per character, give **GOBLIN → AI5FCH**.

One move on one grid suffices for the fundamental operation. Keyed profiles can vary the arrangement, direction, distance and number of hops for each position. Between grids, carry the current symbol ID and find it in the next arrangement. Each position has its own schedule, including repeated occurrences of the same input. Research claims must identify the profile and account for those separate schedules.

## Where work resumes

Review gates A1–A4 in the phased plan before implementing the spatial foundation. The author has settled line-preserving wrapping. The remaining choices include representation and resource limits, encoding, deterministic sampling and the initial Core/Lab interfaces. Runes Hash and Runes Protocol are outside these initial phases.
