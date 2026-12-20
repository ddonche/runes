# Integrated Runes message revision 2

## Reason for the correction

Revision 1 wrote each landing address in row-major order across the entire continuous region. For the standard 27×27 region, the index ran from 0 to 728. Its leading base-81 digit could only be 0 through 8, or A through I. The grid shuffles and walks could never change that constraint. Revision 1 also selected a fresh starting grid for every spatial digit.

Revision 2 chooses one starting grid for the message, emits the symbol occupying each landing cell, and includes the ending grids in the protected instructions. The spatial walks, line-preserving flanking, preprocessing, 81-character alphabet and key-derived placement remain in place.

## Encryption and recovery

1. Validate the configuration and generate the usual 19-byte salt. Resolve the starting grid once. A fixed value is used directly. A range or list draws one value with the separate `start` role, stream zero. The default draws from grids 0 through 8. A saved list supplies choices, including duplicates, for this draw. The protected configuration stores only the resolved grid.
2. Use the existing preprocessing and split each token into spatial digits. For each digit, locate its symbol on the starting grid. Generate a fresh walk for its position. Direction and distance lists retain their existing per-hop indexing.
3. In continuous mode, follow the walk within the starting region. For an endpoint at zero-based coordinates (x, y), the ending grid within the region is `floor(y / height) * columns + floor(x / width)`. Its local cell is `(y % height) * width + x % width`. Read the shuffled symbol from this grid and cell. Explicit switching uses the final hop's grid and local cell.
4. Write the symbol into the spatial payload. For example, a walk from B2 to the letter R on C3 contributes R to the payload and grid 8 to the protected ending list. A custom grid with more than 81 symbols uses the minimum fixed number of base-81 characters that can name all its symbol IDs. These custom layouts can still restrict the leading digit of a symbol ID.
5. Encrypt the instructions with ChaCha20-Poly1305, authenticating the ordered spatial payload, salt, length and context as associated data. Keep the existing KIC slot selection and salt encoding. The protected material and spatial payload travel in one string.
6. Authenticate before parsing the instructions. On each ending grid, locate the received symbol, reconstruct its region position if needed and reverse the hops in reverse order. Check that a continuous walk returns to the starting grid. For explicit switching, check the ending grid against the last scheduled hop. Reassemble the digits and reverse preprocessing.

## Protected record

The following layouts describe bytes **inside** the authenticated encryption. The existing outer framing remains unchanged. All grid numbers are zero-based, with grids numbered across rows and then by region.

| Revision | Contents before sealing |
|---|---|
| 2, standard | `02 00`, one starting-grid byte, packed endings |
| 2, custom | `02 01`, three-byte little-endian configuration size, bincode configuration with fixed start, packed endings |
| 1, read only | `01 00` or `01 01` followed by a custom configuration. Retains per-position starts and row-major endpoint decoding |

In continuous mode, the starting grid identifies the region and each ending identifies a grid within it. In explicit switching mode, endings use the full grid number across regions. For N possible grids, use ceiling(log₂ N) bits per walk, including zero bits for N = 1. Pack consecutive identifiers least significant bit first and zero the unused high bits of the last byte. Validate the exact byte count, padding and grid bounds. The encrypted record and its 16-byte tag together must fit the existing three-byte length field. Configurations retain the 8 MiB serialization limit.

For the standard preset, T tokens produce 3T spatial symbols and ceiling(3T/2) bytes of ending grids. The sealed instructions take 19 + ceiling(3T/2) bytes before base-81 packing. The message also contains 24 salt characters and four distributed length characters. For six tokens this totals 82 characters. The character count depends on tokenization.

## Compatibility checks

The [previous CLI fixtures](../crates/runes-core/tests/integrated-v1.txt) and [updated CLI fixture](../crates/runes-core/tests/integrated-v2.txt) each decrypt to `GOBLIN` with the public test key containing bytes 0 through 31 in order. Each line represents one message without its file newline. Existing keys need no conversion. Earlier builds cannot read revision 2.

This change removes the compulsory A–I address prefix from the standard profile. It does not establish statistical uniformity or confidentiality.
