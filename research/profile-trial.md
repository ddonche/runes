# Isolating the settings behind the two-document result

Two fresh runs on Windows x86-64 used 128 OS-generated keys each. Each key and document type selected one candidate and one tie-breaking bit independently of the encryption key. All configurations received the same choice for this key and document type. The public observer scored only its own frame using the existing position-match rule. Every Core encryption reserved a distinct nonce under the key. Every file was written, opened and checked against the original bytes. The cardinal finish used the very same default frame as its paired control. Candidate documents, observer model and earlier bundled eight-grid comparison are described in the [system trial](system-trial.md).

| Change from the three-grid default | Notes identified | Images identified | Input ID equals output ID, notes / images |
|---|---:|---:|---:|
| Baseline, 1–4 hops, distances 1–8 | 89.84% | 99.22% | 3.474% / 3.550% |
| Grid count 3 → 8 | 92.19% | 98.83% | 3.336% / 3.314% |
| Minimum hops 1 → 4 (exactly four hops) | 48.83% | 48.44% | 1.293% / 1.263% |
| Maximum hops 4 → 12 | 73.05% | 82.03% | 2.013% / 1.963% |
| Maximum distance 8 → 24 | 99.22% | 100.00% | 5.265% / 5.241% |
| Stay on the position's first selected grid | 96.48% | 99.61% | 4.422% / 4.285% |
| Require a grid change at each successive hop | 90.23% | 98.83% | 3.181% / 3.247% |
| Add final east and south hops on grid 0 | 50.78% | 51.95% | 1.227% / 1.231% |

Each accuracy uses 256 independent key challenges per file type across the runs. Random guessing has expected accuracy 50%. The setting that mattered most among the individual Core changes tested was raising the minimum to four: relative to baseline, −41.0 percentage points on notes and −50.8 on images. Approximate simultaneous intervals for those differences are [−52.2, −29.9] and [−60.5, −41.1] points. Widening the distance range raised return rates in both document types. Distances 9 and 18, for example, make complete laps on any nine-cell cardinal line. The paired file results identify the effect of changing a public setting in this configuration. Each configuration feeds HKDF and produces different secret schedules. Interactions among settings and other message distributions remain open.

## The cardinal finish

For each encoded position, use grid 0 of the same default message bank for both extra hops. Move east by a uniform distance from 1 through 9, then south by a separately drawn distance from 1 through 9. Distance 9 represents zero net displacement. Given any preceding endpoint and fixed grid, each possible final cell corresponds to exactly one offset pair modulo nine. Independent uniform offsets give probability 1/81 to every cell and every symbol. This conclusion conditions on the preceding walk and assumes ideal independent offsets. In the implementation both axis streams are pseudorandom and reproducible with the key. The finish supplies uniformity in the ideal model even if the prefix is the identity, so preceding spatial mechanisms still require their own controls.

A test enumerates all 81 starts and 81 offset pairs on each of three seeded arrangements, verifies exactly one visit to every destination, and reverses each path. Another test transposes the grid between axes. The original row then occupies one column in the second arrangement, yielding only nine destinations. A switch between axes requires a new proof.

Lab uses experimental magic `RLC1`. The payload holds the finished IDs, followed by the original Core tag and a separate outer HMAC. The outer HMAC covers all preceding Lab frame bytes. Opening verifies it first, reverses south then east, restores the Core frame, and calls its authenticated opener. The extra tag costs 32 bytes. This format allows a paired experiment using the exact same Core prefix. A distribution profile and a release-format decision are separate work.

For each axis and the outer MAC, use the existing HKDF extract with the message nonce and key. Expand with ASCII `RunesLab/cardinal-finish/v1` followed by the 34-byte Core context P, the one-byte label length and ASCII label `east`, `south` or `mac`. The axis seed supplies Core's existing position-addressed distance stream with unbiased sampling. The Core grid role and shuffle reproduce grid 0. For the published F3 prefix, the four (east,south) pairs are (1,9), (9,8), (8,7), (1,4). The finished payload is `15342916`. The Python/OpenSSL fixture and Rust test agree on the complete record and recovered bytes.

## Reproduction

```sh
cargo test --locked --release --workspace
python crates/runes-lab/reference_frames.py --cardinal-finish
cargo run --locked --release -p runes-lab -- profile-trial new-profile-trial.csv
python crates/runes-lab/score_profiles.py research/profile-trial.csv research/profile-replication.csv
```

The scorer verifies group completeness, nonces, pairing and lengths. It prints hits by run, counts, paired differences, and approximate intervals computed from one paired difference per key with a multiplier of 3 for fourteen comparisons. These runs replicate sampling on one host. Estimated success near chance concerns this observer and these two file pairs. The observations and scripts accompany the report. The workspace's pinned Cargo dependencies and the published F3 inputs define the reproduction environment.
