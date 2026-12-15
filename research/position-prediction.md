# Predicting the destination of a repeated symbol

With the default 9×9 profile, a known input ID of zero also appeared as the output at **3.91%** of held-out positions in the first run and **3.74%** in a fresh-key replication. A uniform destination among 81 IDs would give **1.23%**. Both runs used the authenticated byte API with a fresh nonce for every encryption under a given key. A return to the input reveals one property of an endpoint. Many different paths can produce it.

## Observer and samples

Each run used 120 OS-generated research keys. Under each key, Lab encrypted 80 zero bytes once for each of five public profiles in the order below, assigning nonces 0 through 4. This chosen message encodes to 160 copies of ID zero. Each position received its own keyed schedule. The repetition makes the observer's question precise: can knowing where this input landed at 32 other positions help predict its destination at a new position on the same message bank?

The first 24 keys were reserved for calibration and the remaining 96 for evaluation. For each evaluation frame the observer saw the first 32 input/output pairs and knew the target input. It made its predictions for the final 128 positions without seeing any of their outputs. No target answers were fed back. That gives 12,288 scored positions per profile per run. The public profile and nonce were available. Neither predictor uses the numeric nonce as a feature. Keys, grids and individual traces stayed inside the evaluator. The two runs used disjoint freshly generated key sets on one Windows x86-64 machine.

* **Public-profile guess.** For a uniformly shuffled unknown grid bank, relabeling the 80 other IDs leaves their marginal probabilities equal under ideal parameter draws. Compare the probability of returning to zero with that of any one other ID. For one hop, enumerate all 81 starting cells and all allowed equally likely moves. For multiple hops, estimate the return probability from all positions of the separate calibration keys. Predict zero if its probability is at least as large, and otherwise guess uniformly among the other 80 IDs. In the eight-direction unit-step control all labels tie in the ideal model, and the rule selects zero.
* **Same-message guess.** Predict the most frequent output among the first 32 positions. Ties share credit uniformly. The rule can use the shared arrangement while each target still has its own direction, distance, hop count and grid choices. Both predictors are scored on the same targets. This comparison tests one simple way of using observations. It does not bound the success of a better observer.
* **Hidden schedule control.** Separately guess north as the first direction and one hop on grid 0, north by one, as the complete path. The evaluator regenerates each synthetic path and checks its destination against the authenticated frame's payload. It scores the two guesses only on held-out positions. These fixed guesses measure chance agreement with the hidden instructions. Neither receives endpoint credit for a different path.

## Endpoint results

Numbers are hit percentages. Each row changes one public setting from the row above it. Changing configuration also changes the derived keys. The paired control below holds the individual directions and distances fixed.

| Grid and moves | Run 1 profile guess | Run 1 same-message | Replication profile guess | Replication same-message | Replication gain, percentage points |
|---|---:|---:|---:|---:|---:|
| 1 grid, cardinal, distance 1, one hop | 1.250 | 25.370 | 1.250 | 25.751 | +24.501 |
| Enable all eight directions | 0.724 | 13.355 | 1.961 | 14.073 | +12.112 |
| Allow distances 1–8 | 8.919 | 7.361 | 9.025 | 7.653 | −1.372 |
| Allow 1–4 hops per position | 3.613 | 2.135 | 4.045 | 2.480 | −1.564 |
| Enable three grids and independent selection per hop (default) | 3.906 | 1.762 | 3.743 | 1.691 | −2.052 |

On the unit cardinal profile, a fixed cell has exactly four distinct neighboring IDs and each receives probability 1/4. Previous occurrences expose members of this small set even when they use different directions. Before any same-message observations, the shuffled grid leaves 80 possible non-self labels. This accounts for the jump from 1/80 to about 1/4. In the default profile, adopting the most frequent observed output did worse than the calibrated public rule of guessing zero. A stronger observer could always retain that public rule.

For the default profile, the approximate interval for the return rate was **3.35–4.46%** in run 1 and **3.27–4.22%** in the replication. The replication interval for the same-message guess's gain over the profile guess was **−2.55 to −1.56 percentage points**. The script computes uncertainty from the 96 independent evaluation keys, since positions in a frame share grids. It uses a t multiplier of 2.63 for five two-sided profile comparisons within each metric and run (approximate simultaneous 95% coverage). It also reports the other profiles' intervals. These intervals describe sampling variation for this experiment.

For the default profile, blindly guessing north on the first hop matched 1,528 and 1,559 times out of 12,288 (expected 1,536). Guessing the complete one-hop path matched 23 and 18 times (expected 16). The latter probability under the public schedule is 1/4 × 1/3 × 1/8 × 1/8. We have not demonstrated recovery of a secret schedule or key.

## Why the default has a return bias

A hop around a finite line of length L returns to its input whenever L divides the distance. For one hop with all eight directions and distances 1–8 there are 81 × 8 × 8 = 5,184 equally weighted cell/direction/distance combinations under uniform placement. The four cardinal directions have length nine everywhere and contribute zero returns. For each diagonal direction there are two lines of every length 1–8 and one line of length nine. Each line contributes L × floor(8/L) returns. That gives 112 per diagonal direction, or **448/5,184 = 7/81** overall.

The default gives a position exactly one hop with probability 1/4. **One-hop positions alone therefore contribute 7/324 ≈ 2.16% to the overall return probability** under ideal uniform, independent draws. Longer walks can also return. The one-hop contribution already exceeds 1/81. Shuffling the symbols changes who sits on each line while preserving its length. Switching grids has no effect on a one-hop path. This calculation explains a structural departure from uniform endpoint guesses even with fresh nonces.

## Paired grid and hop control

Lab also generated 256 reproducible synthetic banks with 256 schedules each. For every schedule, it measured returns after just the first hop, after all hops pinned to the first selected grid of that position, and after all hops with their original grid choices. Every variant starts at ID zero. The two full walks share every direction, distance and hop count. The switching variant permits drawing the same grid again. The public seed recipe is in the Lab source.

| Assigned hops | Positions | Returns after first hop | Returns with grid pinned | Returns with switching enabled |
|---:|---:|---:|---:|---:|
| 1 | 16,415 | 1,377 | 1,377 | 1,377 |
| 2 | 16,156 | 1,396 | 764 | 430 |
| 3 | 16,476 | 1,402 | 339 | 231 |
| 4 | 16,489 | 1,412 | 260 | 210 |

For example, on the same 16,156 two-hop paths, switching reduced the return rate from 4.73% to 2.66%. This measures one observable under this profile. Evaluating confidentiality for varied plaintexts, other observers, unseen target input IDs and different amounts of known text requires further experiments. A second machine has yet to reproduce the results.

## Reproduce

Core revision `57af4ac`, Windows x86-64, AMD Ryzen 5 5600X, rustc 1.96.0, release build. The corpus includes each public spatial payload in position order, its profile and per-key nonce, and the evaluator's two aggregate hidden-schedule scores. The index identifies a research key without storing its bytes. Re-scoring the checked-in corpora reproduces the tables. Collecting a new corpus draws fresh keys and produces new measurements. The collector requires a new output path.

```sh
python crates/runes-lab/score_predictions.py research/prediction-samples.csv
python crates/runes-lab/score_predictions.py research/prediction-replication.csv
cargo run --locked --release -p runes-lab -- sample-predictions new-samples.csv
cargo run --locked --release -p runes-lab -- paired-walks
```

## File boundary check

On the same machine the default profile encrypted and decrypted an 8 MiB file at its limit, and the one-hop profile did the same at its 32 MiB limit. The test compared every recovered byte and each exact frame size. Both profiles rejected an extra byte while preserving an existing output file. Observed encrypt/decrypt times were 14.2/12.1 seconds and 36.8/38.2 seconds respectively, in a single run with concurrent research activity. These are functional boundary checks. Power-loss testing remains open.

```sh
cargo test --locked --release -p runes-core --test large_files -- --ignored --nocapture
```
