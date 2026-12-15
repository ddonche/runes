# Runes Core end-to-end file trials

These trials run the Rust file and byte APIs on the experimental revision 2 frame. Every encryption uses the ordinary OS-generated key, persisted nonce counter, HKDF role keys, ChaCha20-derived shuffles and schedules, per-position flanking walks and HMAC. The canonical alphabet defines stable symbol IDs. Physical placement comes from a freshly derived secret grid bank for each frame.

**Finding.** With the current default profile, an observer who knew the two possible files correctly identified the encrypted note in 237 of 256 trials and the encrypted image in 253 of 256. Random guessing has a 50% success probability. Both runs used fresh keys. This demonstrates a confidentiality weakness for these equal-length document pairs without recovering any grid, key or hop schedule.

| Configuration and challenge | Run 1 correct | Replication correct | Replication accuracy (99% Wilson interval) |
|---|---:|---:|---:|
| Default, 137-byte text notes | 120/128 | 117/128 | 91.4% (82.8–95.9%) |
| Default, 269-byte binary images | 126/128 | 127/128 | 99.2% (93.7–99.9%) |
| Eight grids with forced changes, notes | 62/128 | 73/128 | 57.0% (45.7–67.7%) |
| Eight grids with forced changes, images | 65/128 | 65/128 | 50.8% (39.6–61.8%) |

Some default-profile walks end on their starting ID. An observer can count those matches across the many positions where two candidate files differ. A valid HMAC authenticates those visible payload IDs. It adds no concealment to them. The evidence applies to distinguishing these candidate files. The eight-grid results are compatible with chance for this observer at this sample size. They leave open which parameter changes matter, other leakage, and performance on other document pairs. The library default stays available as the measured research baseline.

## Profiles and documents

| Setting | Current default | Additional experimental configuration |
|---|---|---|
| Grids | 3 independently shuffled 9×9 grids | 8 independently shuffled 9×9 grids |
| Hops per encoded position | 1–4 | 4–12 |
| Distance per hop | 1–8 | 1–24 |
| Direction | Any of 8 | Any of 8 |
| Grid selection | Independent index per hop, repeats allowed | Successive hops within a position must change grids |

The eight-grid configuration changes several settings together. It tests the full implementation with more movement and switching. It has no assigned security strength.

The first pair of possible files contains UTF-8 notes with punctuation and CRLF line endings, one about a delivery and one about a kitchen. The shorter note is space-padded to give identical byte lengths. The second pair contains two valid binary grayscale PGM files with identical headers and lengths. One image has a horizontal gradient, the other a vertical gradient.

## What the observer gets

For each profile and file type the evaluator chooses one of the two known candidate files with a fresh independent random bit. The observer gets the two candidates and the complete resulting public frame. It receives no key, grid, hop trace, other frames or labeled training data. The document choice is independent of the nonce. The observation rule was fixed before either document trial ran, following the separate repeated-symbol experiment.

For each candidate, count positions where its base-81 digit equals the spatial ID in the payload. Select the candidate with the higher count. An independent random bit resolves ties. Equal candidate lengths remove the frame-length shortcut. Common headers, common input digits and identical suffixes contribute equally to both scores. The score asks whether someone can identify a file from two known possibilities without decrypting it. Recovering arbitrary text or secret movement instructions is a different question.

Each run uses 128 fresh OS-generated keys and four scored frames per key, one per document type and profile. A second encryption of each selected file exercises fresh nonces and file/byte interoperability, and stays outside the observer dataset. Each accuracy row contains one independent observation per key. The replication uses a separate set of 128 fresh keys on the same Windows x86-64 machine.

## Functional checks

All 1,024 file challenges across 256 fresh keys completed these checks, including 2,048 encryptions, 1,024 wrong-key rejections and 1,024 modified-frame rejections. Both runs were performed on the same machine.

For every challenge the harness performs all of the following:

1. Encrypt the file on disk, check its exact frame size and assigned nonce, and read the frame back. Open it through both decryption APIs and compare every byte to the source.
2. Encrypt the same bytes again with the byte API, verify that the next nonce was used, write the new frame to disk and decrypt it through the file API.
3. Attempt opening with an incorrect key and with a modified payload. Require authentication failure and verify that a pre-existing destination file retains its original contents in both cases.

The full-size test also encrypted and decrypted the default profile's 8 MiB maximum and a one-hop profile's 32 MiB maximum. Each rejected an input one byte over its limit while preserving an existing output file. The [position study](position-prediction.md) records the timing and replay command.

## Reproduce

```sh
cargo run --locked --release -p runes-lab -- system-trial new-system-trial.csv
python crates/runes-lab/score_system.py new-system-trial.csv
python crates/runes-lab/score_system.py research/system-trial.csv
python crates/runes-lab/score_system.py research/system-replication.csv
```

The stored rows contain the two scores, selected file, tie bit, public nonce, sizes and key index. A row is written only after all its functional checks pass. No secret key material is saved. The Core code under test was commit `57af4ac`, built with rustc 1.96.0 on an AMD Ryzen 5 5600X running Windows x86-64. The source file [system_trial.rs](../crates/runes-lab/src/system_trial.rs) contains the complete candidate messages and exact settings.
