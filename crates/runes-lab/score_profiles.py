"""Replay the position-match file test and paired changes vs the default (percentage points)."""
import argparse
import csv
from math import sqrt
from statistics import mean, stdev

ARMS = ("default", "grids8", "min4", "max12", "distance24", "stay", "switch", "cardinal_finish")
DOCS = {"text": 137, "pgm": 269}


def load(path):
    result = {}
    with open(path, newline="", encoding="utf-8") as source:
        for row in csv.DictReader(source):
            i = int(row["key_index"])
            doc, arm = row["document"], row["profile"]
            truth, coin = int(row["actual"]), int(row["tie_coin"])
            a, b = int(row["matches_a"]), int(row["matches_b"])
            size = int(row["plain_bytes"])
            nonce = (7 if doc == "pgm" else 0) + (0 if arm == "cardinal_finish" else ARMS.index(arm))
            index = i, doc, arm
            if (index in result or size != DOCS[doc] or int(row["nonce"]) != nonce
                    or truth not in (0, 1) or coin not in (0, 1)
                    or not 0 <= min(a, b) <= max(a, b) <= 2 * size):
                raise ValueError("invalid row")
            guess = coin if a == b else int(b > a)
            result[index] = (int(guess == truth), (a, b)[truth] / (2 * size), truth, coin)
    if result.keys() != {(i, doc, arm) for i in range(128) for doc in DOCS for arm in ARMS}:
        raise ValueError("incomplete run")
    for (i, doc, _), row in result.items():
        if row[2:] != result[i, doc, "default"][2:]:
            raise ValueError("unpaired challenge")
    return result


def score(paths):
    runs = [load(path) for path in paths]
    if len(paths) > 1 and any(r == s for i, r in enumerate(runs) for s in runs[:i]):
        raise ValueError("repeated run")
    print("document,profile,hits_by_run,total,accuracy_pct,return_pct,paired_delta_pp,interval_low,interval_high")
    for doc in DOCS:
        for arm in ARMS:
            hit_counts, returns, gains = [], [], []
            for run in runs:
                hits = 0
                for i in range(128):
                    hit, rate, _, _ = run[i, doc, arm]
                    hits += hit
                    returns.append(rate)
                    gains.append(100 * (hit - run[i, doc, "default"][0]))
                hit_counts.append(hits)
            n = len(gains)
            delta = mean(gains)
            # Conservative rounded t multiplier for 14 comparisons, n >= 128.
            margin = 3.0 * stdev(gains) / sqrt(n)
            print(f"{doc},{arm},{'/'.join(map(str,hit_counts))},{n},{100*sum(hit_counts)/n:.2f},"
                  f"{100*mean(returns):.3f},{delta:.2f},{delta-margin:.2f},{delta+margin:.2f}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", nargs="+")
    score(parser.parse_args().corpus)
