// Compact Lab proposal. Candidate A remains the reference for full RINS programs.
import { randomBytes } from 'node:crypto';
import { derive, embed, extract } from './embedding.mjs';
import { trialProfile } from './kic.mjs';
import { decryptProgram, encryptProgram } from './protect.mjs';
import { spatial } from './spatial.mjs';
import { decodeTokens, encodeTokens, modes } from './symbolic.mjs';

export const candidateB = Object.freeze({domain: 'RunesLab/KIC-B/', fixedSize: 19});

export function deriveProgram(key, salt) {
  return trialProfile(role => derive(key, salt, role, candidateB).toString('hex'));
}

function associatedData(salt, cells) {
  return Buffer.concat([Buffer.from(candidateB.domain), salt, cells]);
}

// Fixture entry point. A salt must be unique per key across all B modes.
export function sealTrial(bytes, key, mode, salt) {
  const program = deriveProgram(key, salt);
  const digits = encodeTokens(bytes, mode, derive(key, salt, 'aliases', candidateB));
  const cells = spatial(program, digits, false, true);
  const record = Buffer.of(1, 1, modes.indexOf(mode));
  const protectedRecord = encryptProgram(record, associatedData(salt, cells),
    derive(key, salt, 'instructions', candidateB), salt.subarray(0, 12));
  return embed(key, salt, protectedRecord, cells, candidateB);
}

export function encrypt(bytes, key, mode = 'identity') {
  return sealTrial(bytes, key, mode, randomBytes(19));
}

export function decrypt(message, key) {
  let parts, mode;
  try {
    parts = extract(key, message, candidateB);
    const {salt, cells, protectedProgram} = parts;
    const record = decryptProgram(protectedProgram, associatedData(salt, cells),
      derive(key, salt, 'instructions', candidateB), salt.subarray(0, 12));
    mode = modes[record[2]];
    if (record[0] !== 1 || record[1] !== 1 || !mode) throw new Error('unsupported instruction record');
  } catch {
    throw new Error('invalid KIC-B message');
  }
  const digits = spatial(deriveProgram(key, parts.salt), parts.cells, true, true);
  return decodeTokens(digits, mode);
}
