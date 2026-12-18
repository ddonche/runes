import { extract } from './embedding.mjs';

export function observe(key, message, profile) {
  const body = message.slice(24);
  // Both features are computed from the visible string before attaching labels.
  const counts = new Map();
  for (const glyph of body) counts.set(glyph, (counts.get(glyph) ?? 0) + 1);
  const features = Array.from(body, glyph => [glyph, counts.get(glyph)]);
  const {labels, cells} = extract(key, message, profile);
  return {features, labels, cells, glyphs: message.length, bytes: Buffer.byteLength(message)};
}

export function histogram({features, labels}, feature) {
  const bins = new Map();
  const totals = [0, 0];
  for (let i = 0; i < labels.length; i++) {
    const label = labels[i];
    if (label === 2) continue; // hidden length metadata
    const value = features[i][feature];
    if (!bins.has(value)) bins.set(value, [0, 0]);
    bins.get(value)[label]++;
    totals[label]++;
  }
  return {bins, totals};
}

export function evaluate(train, test, feature) {
  const training = histogram(train, feature);
  const scores = test.map(sample => {
    const {bins, totals} = histogram(sample, feature);
    const correct = [0, 0];
    for (const [value, counts] of bins) {
      const [cells, instructions] = training.bins.get(value) ?? [0, 0];
      const guess = Number(instructions / training.totals[1] > cells / training.totals[0]);
      correct[guess] += counts[guess];
    }
    return 50 * (correct[0] / totals[0] + correct[1] / totals[1]);
  });
  const mean = scores.reduce((a, b) => a + b, 0) / scores.length;
  const variance = scores.reduce((v, x) => v + (x - mean) ** 2, 0) / (scores.length - 1);
  return [mean, 1.96 * Math.sqrt(variance / scores.length)].map(x => x.toFixed(3));
}
