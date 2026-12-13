# The Jacket Cipher

The Jacket Cipher is the hand-operated predecessor of Runes. Its designer supplied the grid pictured below and described memorizing the arrangement, agreeing on directions, and remembering a string of digits to use as movement distances. The top row and left column provide a memory aid. Starting at the upper-right corner, read leftward from 0 to 4, pass the corner A, then read downward from 5 to 9.

![Original Jacket Cipher grid supplied by the designer](HADES.jpg)

```text
A 4 3 2 1 0
5 E S V M K
6 B I X P H
7 D Q O R F
8 G N Z U C
9 J L W T Y
```

## Using the grid

Locate the first plaintext character. Take the first agreed direction and move the distance given by the first key digit. Write down the character where you land. For the next plaintext character, start at its own square and use the next direction and digit. Each character takes one move. A zero digit consumes its position in the key and leaves the character in place.

Movement uses **flanking**. Once you reach the end of your column, row or diagonal, the next step takes you to the opposite end of that same line. To decrypt, keep the characters and digits in their original order and reverse the direction at each position.

## Two reproducible examples

Both examples use the photographed grid, plaintext `GOBLIN`, and distance key `8675309` starting at its first digit. Six letters use six digits. The final 9 is unused. For longer messages, a compatibility profile must specify what to do when the digits run out.

| Plaintext | G | O | B | L | I | N |
|---|---|---|---|---|---|---|
| Distance | 8 | 6 | 7 | 5 | 3 | 0 |
| Cardinal example, clockwise from north | N | E | S | W | N | E |
| Output | B | O | D | W | L | N |
| Eight-direction example, clockwise from north | N | NE | E | SE | S | SW |
| Output | B | P | I | G | L | N |

The designer described cardinal movement and also supplied the eight-direction worked example. The cardinal order above is an illustrative agreement. With that order, decryption of **BODWLN** gives **GOBLIN**. The supplied eight-direction example gives **BPIGLN** and decrypts to **GOBLIN**. Its fourth move makes the boundary rule visible: the southeast line is `7 → G → L → 7`. Five steps from L land on G.

## Changing the configuration

The grid arrangement and distance key can change independently. The designer described keeping a memorized grid while changing the digit string, or using a different grid each day with a common distance key. Phone- or ZIP-code-like strings, dates and numbers taken from a receipt were examples of how people might agree on memorable digits. The cipher uses the digits in order regardless of their source. Such examples do not establish the secrecy of a key. Changing the configuration affects subsequent messages; it cannot retroactively protect messages whose configuration was exposed.

## Relationship to computational Runes

| Jacket Cipher | Runes Core foundation |
|---|---|
| Memorized 6×6 arrangement | Seeded shuffle of 81 characters in each 9×9 grid |
| Agreed direction and next distance-key digit | Separate deterministic direction and distance draws per hop |
| One move per plaintext character, including distance zero | A variable positive hop count per encoded position, with positive hop distances |
| People agree on when to change grids or digits | The research engine accepts separate grid and schedule seeds and supports switching arrangements between hops |

Both use the same finite-line flanking rule. The photographed grid and distance-key examples document Jacket Cipher history and provide fixtures for a future Runes Classic implementation. Core's 9×9 profile has its own alphabet and vectors.
