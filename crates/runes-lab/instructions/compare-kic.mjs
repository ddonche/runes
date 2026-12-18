// Synthetic fixtures only. Each study has separate training and held-out messages.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import * as A from './kic.mjs';
import * as B from './kic-b.mjs';
import { observe, evaluate } from './observer.mjs';
import { modes } from './symbolic.mjs';

const study = process.argv[2] ?? 'primary';
const note = Buffer.from('Meet at the north gate after dark. Bring the maps.\r\n'.repeat(6));
const rich = Buffer.from('string spring shelter the children drawing letters '.repeat(7)).subarray(0, note.length);

function fixture(name, index, role) {
  return createHash('sha256').update(['KIC-compare-v1', study, name, index, role].join('/')).digest();
}

const inputs = {
  zeros: () => Buffer.alloc(note.length),
  byte82: () => Buffer.alloc(note.length, 82), // Core IDs 1,1 instead of 0,0
  note: () => note,
  rich: () => rich,
  binary: i => Buffer.concat(Array.from({length: 10}, (_, j) =>
    fixture('binary', i, 'bytes/' + j))).subarray(0, note.length),
};

function sample(name, index) {
  const input = inputs[name](index);
  const key = fixture(name, index, 'key');
  const salt = mode => fixture(name, index, 'salt/' + mode).subarray(0, 19);
  const record = {};
  // Give A and B-identity identical grids and walks in this matched comparison.
  const program = B.deriveProgram(key, salt('identity'));
  const reference = A.sealTrial(input, key, program, salt('A'));
  record.A = observe(key, reference);
  if (index === 0) assert.deepEqual(A.decrypt(reference, key), input);
  for (const mode of modes) {
    const message = B.sealTrial(input, key, mode, salt(mode));
    record[mode] = observe(key, message, B.candidateB);
    if (index === 0) assert.deepEqual(B.decrypt(message, key), input);
  }
  assert.deepEqual(record.identity.cells, record.A.cells);
  return record;
}

// Evaluator-only diagnostic. Probability that two distinct spatial slots agree.
function collisions({cells}) {
  const counts = new Uint32Array(81);
  let pairs = 0;
  for (const cell of cells) pairs += counts[cell]++;
  return 200 * pairs / (cells.length * (cells.length - 1));
}

console.log('study,input,arm,mean_glyphs,mean_utf8_bytes,cell_collision_pct,glyph_pct,glyph_margin,count_pct,count_margin');
for (const name of Object.keys(inputs)) {
  const trials = Array.from({length: 192}, (_, index) => sample(name, index));
  for (const arm of ['A', ...modes]) {
    const rows = trials.map(record => record[arm]);
    const train = {
      features: rows.slice(0, 64).flatMap(t => t.features),
      labels: Buffer.concat(rows.slice(0, 64).map(t => t.labels)),
    };
    const test = rows.slice(64);
    const mean = f => test.reduce((sum, row) => sum + f(row), 0) / test.length;
    console.log([study, name, arm, mean(t => t.glyphs).toFixed(2), mean(t => t.bytes).toFixed(2),
      mean(collisions).toFixed(4), ...evaluate(train, test, 0), ...evaluate(train, test, 1)].join(','));
  }
}
