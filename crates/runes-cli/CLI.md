# Runes command line

Extract the Windows x64 ZIP to a folder you can write to. Open PowerShell in that folder. The only runtime file is `runes.exe`. The English dictionary is built in.

## First message

```powershell
.\runes.exe keygen -o shared.key
.\runes.exe encrypt -k shared.key --text 'GOBLIN' -o note.runes
.\runes.exe decrypt -k shared.key -i note.runes
```

The last command prints `GOBLIN`. To send a second message, reuse `shared.key` and choose another output filename. Each encryption draws fresh randomness. To open a message on another computer, run the same executable with the complete ciphertext and a copy of the same secret key. Keep the key private and transfer it separately from the ciphertext. The recipient gets all encryption settings from the message.

The key file contains exactly 32 random bytes. Keep a secure copy. Generating another key creates a different secret. With no `-o`, `keygen` creates `runes.key` in the current directory. Commands writing files require new filenames. A wrong key, malformed input or failed authentication returns a nonzero exit code and releases no plaintext.

## Files, text and pipes

These PowerShell examples use the example settings file as ordinary input data. Substitute any file path, including a photo or archive. The two SHA-256 values should match.

```powershell
.\runes.exe encrypt -k shared.key -i example.json -o file.runes
.\runes.exe decrypt -k shared.key -i file.runes -o restored.json
Get-FileHash -LiteralPath example.json,restored.json
```

`--text` or `-t` supplies an exact UTF-8 string to either command. For sensitive input use a file or standard input to keep the text out of shell history. Use `-i` and `-o` for binary data in PowerShell. Encrypted files contain a single UTF-8 string. Keep all characters intact, including case and punctuation. Text editors can add a newline or a byte-order mark that invalidates a message.

Omit `-i` and `-t` to read standard input to EOF. Omit `-o` to write standard output. A single dash works for either stream. Output has no added newline. Diagnostics go to standard error. For a byte-preserving Windows pipe, run this in **Command Prompt (cmd.exe)** in the extracted folder.

```bat
runes.exe encrypt -k shared.key < example.json | runes.exe decrypt -k shared.key > piped.json
fc /b example.json piped.json
```

Shell redirection opens the destination itself. Use `-o` for the CLI's overwrite protection. Core buffers one message in memory and accepts up to 8 MiB of original bytes. Expansion, grid, instruction and walk budgets can reduce the effective limit. Each ciphertext is a complete message.

## Configure encryption

With no settings, Core uses nine shuffled 9×9 grids in a continuous 3×3 arrangement. It shuffles the starting order of grids 1 through 9 once per message and cycles through the order. Each spatial symbol gets 1–4 hops. The defaults use all eight directions, generated distances from 1 through 4,294,967,295, variable English substitutions and four representations per token.

Each spatial walk emits its landing symbol. The encrypted instructions contain the sequence settings and ending grids. Both current applications read both earlier integrated formats. Use the updated CLI or desktop app to open new messages. Key files are unchanged. When migrating older CLI flags or JSON files, add one to every explicit starting or switching grid number, including both bounds of a range. Leave `auto` unchanged.

Try the included JSON settings and override the hop count. Decryption uses the same command for every configuration.

```powershell
.\runes.exe encrypt -k shared.key -c example.json --hops '2..6' -t 'Meet at the north gate.' -o region.runes
.\runes.exe decrypt -k shared.key -i region.runes
```

To switch grids on individual hops, use `--switch`. This example has four grids numbered 1–4.

```powershell
.\runes.exe encrypt -k shared.key --grid 7x11 --region 2x1 --regions 2 --start '1,4' --switch '2,3,1,4' --hops '7,3,4,1,2' --directions 'N,NE,E,SE,S,SW,W,NW' --distances '1,17,2,5,500' --pass none -t 'GOBLIN' -o switched.runes
.\runes.exe decrypt -k shared.key -i switched.runes
```

| Flag | Meaning |
|---|---|
| `--grid 9x9` | Width × height in cells per grid |
| `--region 3x3` | Grid columns × rows in each region |
| `--regions 2` | Number of regions |
| `--start auto` | Cycle through all grids in a shuffled order. Use `9` for a fixed grid, `1..9` for a fresh draw per symbol or `7,3,9,1,5,8,2,6,4` to cycle in that order. Nine-grid layouts also accept `123456789` |
| `--switch auto` | Grid per hop. Use `auto` for fresh draws, `shuffle` for a shuffled cycle, a sequence, or `off` for continuous movement with flanking at the outer boundary |
| `--hops '2..6'` | Positive hop count per position |
| `--directions 'N,E,S,W'` | Direction per hop. Numbers 1–8 run clockwise from north |
| `--distances '1,17,500'` | Distance per hop in 0–4,294,967,295. Zero consumes the hop |

Each setting supports a fixed value (`3`), an inclusive generated range (`1..8`), a repeating list (`7,3,4,1,2`) or a list shuffled once per message and then repeated (`shuffle:7,3,4,1,2`). Starting grid and hop count advance once per spatial symbol. Other lists advance once per hop across symbol boundaries. Each list cycles independently.

Quote comma-separated lists in PowerShell. Use `--config` or `-c` with a UTF-8 JSON object using the flag names without dashes. Values are strings except for `regions` (integer), `passes` and `sources` (arrays of strings). Omitted fields use Core defaults. Command-line values override the file. Run `.\runes.exe encrypt --help` for a summary.

## Named sequences

Declare a reusable sequence with `--source NAME=SEQ`. Select it on any combination of `--start`, `--switch`, `--hops`, `--directions` and `--distances`. Each reference requires a rule. Quote references in PowerShell.

```powershell
.\runes.exe encrypt -k shared.key --source 'steps=1..8' --hops '@steps:literal' --distances '@steps:literal' -t 'GOBLIN' -o shared.runes
.\runes.exe decrypt -k shared.key -i shared.runes
```

Use `@name:literal` for unchanged values or `@name:input=output,input=output` for explicit, simultaneous replacements. Unlisted inputs stay literal. For example, `--source 'path=2,4,6' --directions '@path:2=5' --distances '@path:literal'` gives directions 5,4,6 and distances 2,4,6. Invalid results are rejected. A shared range or shuffled list replays the same raw order for all its users. Start and hops advance per spatial symbol, other fields per hop.

Use `digits:8675309` for seven separate digits. Without `digits:`, a single decimal number is one value. Lists like `17,500,2,9000,43,1` preserve multi-digit values. Also available are `shuffle:1,2,3` and inclusive ranges like `1..8`. Repeat `--source` for additional names. In CLI JSON use `"sources": ["steps=1..8", "path=2,4,6"]`. Command-line declarations replace the entire file list. Only builds supporting named sources can open messages using this extension. No source file is needed for decryption.

## Dictionaries and ordered passes

Each `--pass` appends one operation. The first explicit pass replaces the entire default or configured pass list. Use `--pass none` alone to use literal bytes. A settings file uses the same specifications in its `passes` array. Relative dictionary paths in a settings file resolve beside that file. Flag paths resolve in the working directory.

| Pass | Action |
|---|---|
| `english` | Built-in English dictionary with variable tokenization |
| `dict:words.txt` | One UTF-8 sequence per line, skipping empty lines and retaining spaces |
| `bytes:patterns.json` | Byte sequences such as `[[0,255],[13,10]]` |
| `tokens:pairs.json` | Sequences of prior token IDs such as `[[256,257]]` |
| `representations:128` | Choose among 128 reversible representations per token |
| `dummies:8` | Insert a typed dummy after each token with probability 1/8 |
| `pad:32` | Pad to a multiple of 32 tokens |

Dictionary passes normally choose among all matching prefixes and the literal. Append `-longest` to the dictionary type for longest matching. Use unique nonempty entries. The first 256 tokens represent literal bytes. New tokens begin at the previous vocabulary size and follow dictionary order. In this example the first pass maps `str` and `ing` to 256 and 257. The second pass merges that pair. Both custom dictionaries travel inside the encrypted instructions.

```powershell
Set-Content -LiteralPath words.txt -Value 'str','ing' -Encoding ascii
Set-Content -LiteralPath pairs.json -Value '[[256,257]]' -Encoding ascii
.\runes.exe encrypt -k shared.key -t 'string' --pass dict-longest:words.txt --pass tokens-longest:pairs.json --pass representations:128 --pass dummies:8 --pass pad:32 -o custom.runes
.\runes.exe decrypt -k shared.key -i custom.runes
```

Runes Core performs spatial encryption. ChaCha20-Poly1305 encrypts only the instructions and authenticates the ordered spatial ciphertext as associated data. Secret-key-derived positions embed the protected instructions throughout the message. Custom settings and dictionaries contribute to the message size. Runes is experimental and its confidentiality is still under evaluation.
