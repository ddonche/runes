"""Score only the public observations from runes-lab sample-predictions."""
import argparse
import csv
from collections import Counter
from math import sqrt
from statistics import mean, stdev

# Name, number of grids, enabled compass directions, maximum distance, maximum hops.
PROFILES = [
    ("cardinal", 1, 4, 1, 1),
    ("compass", 1, 8, 1, 1),
    ("distances", 1, 8, 8, 1),
    ("hops", 1, 8, 8, 4),
    ("preset", 3, 8, 8, 4),
]
CALIBRATION = 24
KEYS = 120
KNOWN = 32
TARGETS = 128


def fixed_probability(directions, distance):
    """Exact one-hop probability over uniform cells and public move choices."""
    vectors = [(0, -1), (1, 0), (0, 1), (-1, 0)]
    if directions == 8:
        vectors.extend([(1, -1), (1, 1), (-1, 1), (-1, -1)])
    fixed = 0
    for x in range(9):
        for y in range(9):
            for dx, dy in vectors:
                length = sum(0 <= x+i*dx < 9 and 0 <= y+i*dy < 9 for i in range(-8, 9))
                fixed += distance // length
    return fixed / (81 * directions * distance)


def context_prediction(known):
    counts = Counter(known)
    largest = max(counts.values())
    return [label for label, n in counts.items() if n == largest]


def load(path):
    rows = {}
    with open(path, newline="", encoding="utf-8") as source:
        for row in csv.DictReader(source):
            key, name = int(row["key_index"]), row["profile"]
            payload = bytes.fromhex(row["payload_hex"])
            north, exact = int(row["north_hits"]), int(row["path_hits"])
            nonce = int(row["nonce"])
            if not (0 <= nonce < len(PROFILES) and PROFILES[nonce][0] == name
                    and len(payload) == KNOWN + TARGETS and max(payload) < 81
                    and 0 <= exact <= north <= TARGETS and (key, name) not in rows):
                raise ValueError("invalid observation")
            if name == "cardinal" and (0 in payload or len(set(payload)) > 4):
                raise ValueError("unit cardinal walk violated its four-neighbor bound")
            if name in {"cardinal", "compass"} and north != exact:
                raise ValueError("unit one-grid path score disagrees with direction score")
            rows[key, name] = payload, north, exact
    if rows.keys() != {(i, p[0]) for i in range(KEYS) for p in PROFILES}:
        raise ValueError("incomplete corpus")
    return rows


def score(rows):
    print("profile     prior% context% gain_pp [approx simultaneous 95% interval]  "
          "fixed%   first_N/targets  exact_path/targets")
    for name, grids, directions, distance, hops in PROFILES:
        if hops == 1:
            prior_self = fixed_probability(directions, distance)
        else:
            prior_self = mean(rows[i, name][0].count(0) / (KNOWN + TARGETS)
                              for i in range(CALIBRATION))
        choose_self = prior_self >= (1 - prior_self) / 80
        pairs = []
        north = full = fixed = 0
        fixed_rates = []
        for key in range(CALIBRATION, KEYS):
            payload, first_hits, full_hits = rows[key, name]
            selected = context_prediction(payload[:KNOWN])
            target = Counter(payload[KNOWN:])
            # Exact expected scores for uniform tie-breaking.
            context = sum(target[s] for s in selected) / (TARGETS * len(selected))
            baseline = target[0] if choose_self else (TARGETS-target[0]) / 80
            pairs.append((baseline / TARGETS, context))
            north += first_hits
            full += full_hits
            fixed += target[0]
            fixed_rates.append(100 * target[0] / TARGETS)
        diff = [100 * (b-a) for a, b in pairs]
        # Rounded t_(.995,95) for five two-sided profile comparisons.
        margin = 2.63 * stdev(diff) / sqrt(len(diff))
        total = len(pairs) * TARGETS
        base, context = [100*mean(column) for column in zip(*pairs)]
        print(f"{name:10} {base:7.3f} {context:7.3f} {mean(diff):+7.3f} "
              f"[{mean(diff)-margin:+7.3f}, {mean(diff)+margin:+7.3f}]   "
              f"{100*fixed/total:6.3f}   {north:5}/{total}      {full:5}/{total}")
        print(f"  prior P(self)={prior_self:.6f}, blind P(first N)={1/directions:.6f}, "
              f"P(exact path)={1/(grids*directions*distance*hops):.6f}")
        rate = mean(fixed_rates)
        width = 2.63 * stdev(fixed_rates) / sqrt(len(fixed_rates))
        print(f"  unchanged ID rate, approximate interval by key: "
              f"[{max(0, rate-width):.3f}, {min(100, rate+width):.3f}]%")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus")
    score(load(parser.parse_args().corpus))
