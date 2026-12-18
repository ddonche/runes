// Reproducible synthetic data only. Public fixture seeds are never live keys.
import { createHash } from 'node:crypto';
import { extract } from './embedding.mjs';
import { sealTrial, trialProgram } from './kic.mjs';

const note = Buffer.from('Meet at the north gate after dark. Bring the maps.\r\n'.repeat(6));
const study = process.argv[2] ?? 'KIC-A-study';
const inputs = {
  note: random => note,
  binary: random => Buffer.concat(Array.from({length: 10}, () => random(32))).subarray(0, note.length),
  zeros: random => Buffer.alloc(note.length),
};

function sample(name, index) {
  let draw = 0;
  const random = size => createHash('sha256')
    .update([study, name, index, draw++].join('/')).digest().subarray(0, size);
  const key = random(32);
  const message = sealTrial(inputs[name](random), key, trialProgram(random), random(19));
  const body = message.slice(24);
  // Both features are computed from the visible string before attaching labels.
  const counts = new Map();
  for (const glyph of body) counts.set(glyph, (counts.get(glyph) ?? 0) + 1);
  const features = Array.from(body, glyph => [glyph, counts.get(glyph)]);
  const {labels} = extract(key, message);
  return {features, labels, glyphs: message.length, bytes: Buffer.byteLength(message)};
}

function histogram({features, labels}, feature) {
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

function evaluate(train, test, feature) {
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

console.log('input,bytes,glyphs,mean_utf8_bytes,cell_slots,protected_slots,identity_pct,identity_margin,count_pct,count_margin');
for (const name of Object.keys(inputs)) {
  const trials = Array.from({length: 192}, (_, i) => sample(name, i));
  const train = {
    features: trials.slice(0, 64).flatMap(t => t.features),
    labels: Buffer.concat(trials.slice(0, 64).map(t => t.labels)),
  };
  const test = trials.slice(64);
  const meanBytes = test.reduce((sum, t) => sum + t.bytes, 0) / test.length;
  console.log([name, note.length, test[0].glyphs, meanBytes.toFixed(1),
    ...histogram(test[0], 0).totals, ...evaluate(train, test, 0), ...evaluate(train, test, 1)].join(','));
}
