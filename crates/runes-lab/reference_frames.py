"""Regenerate public F3/F4 vectors using Python 3 and OpenSSL's ChaCha20."""
import argparse
import hmac
import struct
import subprocess

DIRECTIONS = [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)]


def frame(openssl, grids, hops_max, mask, distance_max, data, *, cardinal=False):
    # These fixtures use independent draws per hop (cadence 3).
    p = struct.pack("<BBHH5I8B", 1, 1, 1, 2, 9, 9, grids, 1, distance_max,
                    1, 1, hops_max, 3, mask, 0, 0, 0)
    nonce = bytes(range(16))
    prk = hmac.digest(nonce, bytes(range(32)), "sha256")

    def key(label, domain=b"RunesCore"):
        info = domain + p + bytes([len(label)]) + label
        return hmac.digest(prk, info + b"\x01", "sha256")

    def words(label, address, domain=b"RunesCore"):
        # Only public fixture keys enter the external program.
        iv = struct.pack("<IIQ", 0, 0, address)
        block = subprocess.run(
            [openssl, "enc", "-chacha20", "-K", key(label, domain).hex(), "-iv", iv.hex()],
            input=bytes(1024), capture_output=True, check=True
        ).stdout
        return iter(struct.unpack("<256I", block))

    def draw(source, n):
        if n == 1:
            return 0
        for _ in range(128):
            word = next(source)
            if word < (2**32 // n) * n:
                return word % n
        raise ValueError("fixture exhausted its rejection budget")

    bank = []
    for g in range(grids):
        layout = list(range(81))
        source = words(b"grid", g)
        for j in reversed(range(1, 81)):
            k = draw(source, j + 1)
            layout[j], layout[k] = layout[k], layout[j]
        bank.append(layout)

    body = bytearray()
    trace = []
    enabled = [d for i, d in enumerate(DIRECTIONS) if mask & (1 << i)]
    inside = lambda x, y: 0 <= x < 9 and 0 <= y < 9
    for byte in data:
        for symbol in divmod(byte, 81):
            pos = len(body)
            hops = 1 + draw(words(b"count", pos), hops_max)
            select, direction, distance = (words(label, pos) for label in (b"select", b"dir", b"dist"))
            path = []
            for _ in range(hops):
                g = draw(select, grids)
                dx, dy = enabled[draw(direction, len(enabled))]
                steps = 1 + draw(distance, distance_max)
                y, x = divmod(bank[g].index(symbol), 9)
                for _ in range(steps):
                    if inside(x + dx, y + dy):
                        x, y = x + dx, y + dy
                    else:
                        while inside(x - dx, y - dy):
                            x, y = x - dx, y - dy
                symbol = bank[g][9 * y + x]
                path.append((g, DIRECTIONS.index((dx, dy)), steps, symbol))
            trace.append(path)
            body.append(symbol)
    signed = b"RUNS" + p + nonce + struct.pack("<Q", len(body)) + body
    tag = hmac.digest(key(b"mac"), signed, "sha256")
    if cardinal:
        domain = b"RunesLab/cardinal-finish/v1"
        for i, symbol in enumerate(body):
            y, x = divmod(bank[0].index(symbol), 9)
            east = 1 + draw(words(b"east", i, domain), 9)
            south = 1 + draw(words(b"south", i, domain), 9)
            x = (x + east) % 9
            trace[i].append((0, 2, east, bank[0][9*y+x]))
            body[i] = bank[0][9*((y+south) % 9)+x]
            trace[i].append((0, 4, south, body[i]))
        signed = b"RLC1" + signed[4:62] + body + tag
        tag = hmac.digest(key(b"mac", domain), signed, "sha256")
    return trace, signed + tag


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--openssl", default="openssl")
    parser.add_argument("--cardinal-finish", action="store_true",
                        help="also generate the Lab-only cardinal finish on F3")
    args = parser.parse_args()
    for name, params in [("F3", (3, 4, 255, 8, b"\x00\xff")), ("F4", (1, 1, 0x55, 1, b"A"))]:
        trace, encoded = frame(args.openssl, *params)
        print(name, trace, encoded.hex(), sep="\n")
    if args.cardinal_finish:
        trace, encoded = frame(args.openssl, 3, 4, 255, 8, b"\x00\xff", cardinal=True)
        print("F3 with cardinal finish", trace, encoded.hex(), sep="\n")
