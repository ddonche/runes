"""Score the fixed two-document experiments saved by runes-lab system-trial."""
import argparse
import csv
from math import sqrt


def score(path):
    groups = {}
    seen = set()
    with open(path, newline="", encoding="utf-8") as source:
        for row in csv.DictReader(source):
            key = int(row["key_index"])
            profile, document = row["profile"], row["document"]
            index = key, profile, document
            a, b = int(row["matches_a"]), int(row["matches_b"])
            truth, coin = int(row["actual"]), int(row["tie_coin"])
            size = int(row["plain_bytes"])
            nonce = 4 * (profile == "deep") + 2 * (document == "pgm")
            if (index in seen or truth not in (0, 1) or coin not in (0, 1)
                    or int(row["frame_bytes"]) != 94 + 2 * size
                    or int(row["nonce"]) != nonce or not 0 <= min(a,b) <= max(a,b) <= 2 * size):
                raise ValueError("invalid trial row")
            seen.add(index)
            guess = coin if a == b else int(b > a)
            groups.setdefault((profile, document), []).append((guess == truth, a == b))
    if seen != {(i, p, d) for i in range(128) for p in ("default","deep") for d in ("text","pgm")}:
        raise ValueError("incomplete trial")
    print("profile,document,correct,total,ties,accuracy%,99% Wilson interval")
    # Four groups per run. Each group has one independent challenge per key.
    for (p, d), outcomes in groups.items():
        n = len(outcomes)
        hits = sum(correct for correct, _ in outcomes)
        ties = sum(tied for _, tied in outcomes)
        q = hits/n
        z = 2.576
        scale = 1 + z*z/n
        center = (q + z*z/(2*n)) / scale
        half = z*sqrt(q*(1-q)/n + z*z/(4*n*n)) / scale
        print(f"{p},{d},{hits},{n},{ties},{100*q:.2f},[{100*(center-half):.2f}, {100*(center+half):.2f}]")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus")
    score(parser.parse_args().corpus)
