// Reproducible synthetic data only. Public fixture seeds are never live keys.
import { createHash } from 'node:crypto';
import { observe, histogram, evaluate } from './observer.mjs';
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
  return observe(key, message);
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
