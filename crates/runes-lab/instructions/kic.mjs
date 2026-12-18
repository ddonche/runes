// Experimental single-message API. Candidate A is for Lab trials only.
import { randomBytes } from 'node:crypto';
import { derive, embed, extract, lengthField } from './embedding.mjs';
import { fromBinary, toBinary } from './notation.mjs';
import { decryptProgram, encryptProgram } from './protect.mjs';
import { spatial } from './spatial.mjs';

export function trialProgram(random = randomBytes) {
  return trialProfile(() => random(32).toString('hex'));
}

export function trialProfile(seed) {
  const generated = (role, lo, hi) => ({kind: 'gen', values: [lo, hi], seed: seed(role)});
  return {
    mode: 'switch', dims: [9, 9, 3, 1, 1], seeds: [seed('grid/0'), seed('grid/1'), seed('grid/2')],
    sources: [
      {kind: 'fixed', values: [0]}, generated('start', 0, 2), generated('count', 1, 4),
      generated('select', 0, 2), generated('direction', 1, 8), generated('distance', 1, 0xffffffff),
    ],
    use: [0, 1, 2, 3, 4, 5],
  };
}

function associatedData(salt, size, cells) {
  return Buffer.concat([Buffer.from('RunesLab/KIC-A/'), salt, lengthField(size), cells]);
}

// Controlled salt and program for reproducible Lab fixtures only.
export function sealTrial(bytes, key, program, salt) {
  if (!Buffer.isBuffer(bytes)) throw new Error('expected plaintext Buffer');
  const instructionKey = derive(key, salt, 'instructions');
  const instructions = toBinary(program);
  const cells = spatial(program, bytes);
  const aad = associatedData(salt, instructions.length + 16, cells);
  const protectedProgram = encryptProgram(instructions, aad, instructionKey, salt.subarray(0, 12));
  return embed(key, salt, protectedProgram, cells);
}

export function encrypt(bytes, key) {
  return sealTrial(bytes, key, trialProgram(), randomBytes(19));
}

export function decrypt(message, key) {
  let program, cells;
  try {
    const parts = extract(key, message);
    const {salt, protectedProgram} = parts;
    cells = parts.cells;
    const aad = associatedData(salt, protectedProgram.length, cells);
    const instructions = decryptProgram(protectedProgram, aad,
      derive(key, salt, 'instructions'), salt.subarray(0, 12));
    program = fromBinary(instructions);
  } catch {
    throw new Error('invalid KIC message');
  }
  return spatial(program, cells, true);
}
