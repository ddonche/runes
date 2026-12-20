# Runes requirements after the integrated v3 review

**Follow-up.** The proposed zero and nine conversions below were withdrawn. No such defaults were adopted. See the [implemented named sequence rules](../../specifications/named-sequences.md). This document preserves the original candidate findings.

This addendum updates the decisions in the [original audit](../conformance-33b98c0/README.md). The [candidate](../conformance-33b98c0/candidate.json) remains `33b98c0ab0b318b70f5037be064fc4ac46a4c783`. The released defaults, message format, software and earlier results are unchanged. The main remaining functional gap is assigning one reusable source to multiple parameters with different valid values.

## Revised scope

| Review item | Decision | Integrated v3 |
|---|---|---|
| D1 · Salt | Request fresh randomness for every encryption. No persistent salt database is required. Deliberate reuse with the same key is outside the contract. | [Core](../../crates/runes-core/src/runes/mod.rs) requests 19 random bytes and propagates a randomness error. Freshness is probabilistic. |
| D2 · Sequence assignment | Any subset of fields may use one source. The remaining fields may use their own sources. Independent configuration does not require a separate random generator for every field. | Separate fields and list lengths work. Ranges use successive draws within a position. Shuffles use field-specific roles. Neither setting binds two fields to a single generated order. |
| D3 · Reuse | One sequence can supply starting grid, switching grid, hop count, direction and distance. Each field interprets the values in its own domain. | A compatible literal list can be copied into several fields. No common source reference or cross-domain conversion exists. The historical [RINS/1](../../specifications/instruction-notation.md) supports names but requires values valid in every bound field. Importing that entire language is a separate question. |
| D4 · Movement and geometry | Explicit grid switching is required. Continuous traversal is optional. Three dimensions, mixed grid sizes within a region and repeated characters within a grid are outside the requirements. | Both movement modes exist. Continuous remains the shipped default. Changing the default is a separate decision. |

Multiple hops form one symbol's walk. Reversible preprocessing passes run before spatial encryption. A complete additional encryption pass would process an entire message again. The latter remains undecided and is excluded from the present acceptance criteria. Other historical proposals remain recorded in the original audit.

## Reading a sequence

Use the [v3 counters](../../specifications/integrated-v3.md) even when fields share a source. Starting grid and hop count read by spatial symbol position after preprocessing. The switching grid, direction and distance read by cumulative hop position across the whole message. A zero distance consumes a hop. For a repeating list, each field takes its own index modulo the list length.

For example, if all fields repeat `7,3,4,1,2`, the first symbol starts on grid 7 and uses seven hops. Its per-hop fields read `7,3,4,1,2,7,3`. The next symbol starts on grid 3 and uses three hops. Its per-hop fields continue with `4,1,2`. Reading one field never consumes another field's entry.

In [v3 switching mode](../../crates/runes-core/src/runes/spatial.rs), Core locates the input label on the starting grid and transfers that label to the grid selected for hop one **before** moving. In this example the second symbol therefore makes its first move on grid 4. Each later switch carries the current label into the selected grid. The switch list includes the first hop, as in RINS/1. Moving on the starting grid before consulting the switch list would change existing behavior.

The default hop range 1–4 controls how many moves a symbol receives. It imposes no four-entry limit. Core requires nonempty lists and applies memory, serialization and cumulative work limits, including an 8 MiB serialized configuration limit.

## The seven digits 8675309

The intended source is `8,6,7,5,3,0,9`. In the current [desktop](../../crates/runes-desktop/src/settings.rs) and [CLI](../../crates/runes-cli/src/settings.rs) use commas for lists. The [compact grid shorthand](../../crates/runes-cli/src/lib.rs) only splits exactly nine digits from 1 to 9 on a nine-grid layout. A bare `8675309` can be read as a single number. Ordinary decimal numbers such as 17, 500 and 9000 must remain expressible as individual values.

| Target | V3 literal behavior on nine grids | Proposed interpretation of the seven digits, pending approval |
|---|---|---|
| Start or switch | Grid 0 is invalid | `8,6,7,5,3,9,9` |
| Hop count | Zero is invalid | `8,6,7,5,3,1,9` |
| Direction | Zero and nine are invalid | `8,6,7,5,3,8,1` |
| Distance | All seven values are valid | `8,6,7,5,3,0,9` |

The proposal applies only to an explicitly shared numeric source. For one-based grid and compass choices, wrap into 1 through N using mathematical `1 + ((value − 1) mod N)`. Zero selects the last choice. With eight clockwise directions, 0 gives NW and 9 gives N. For hop counts, map zero to one and preserve positive counts subject to work limits. Keep distances literal. These are proposed conventions, including the repeated 9 in the grid sequence. No mapping has been implemented or applied to saved presets. Existing literal fields still reject invalid values.

## Functional evidence

The [additional Lab target](../../crates/runes-lab/tests/sequence_contract.rs) calls the desktop's integrated Core API. On Windows x64 all four tests passed. Three complete messages recovered the exact bytes of `GOBLIN SAY HELLO` followed by CRLF, NUL and byte FF with the public fixture key 00 through 1F. The fourth test checked five validation errors. The [test log](sequence-contract.txt) records a repeat run.

| Check | Observed result |
|---|---|
| Seven compatible values copied to all five fields | Exact recovery |
| Five separate lists of lengths 9, 3, 5, 8 and 6, including a count of 19 | Exact recovery |
| Seven digits including zero and nine as distances | Exact recovery |
| Zero in start, switch, hop count or direction, and nine in direction | Each rejected as an invalid configuration |

Run from the repository root with the locked dependencies cached.

```powershell
cargo test --offline --locked --release -p runes-lab --test sequence_contract -- --test-threads=1
```

These checks cover the current literal interface. They do not demonstrate shared-source support or test the proposed conversion. The earlier 34 checks and their logs remain separate. Keep baseline designation pending while the shared-source requirement is unresolved.
