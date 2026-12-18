import assert from 'node:assert/strict';
import { createDecipheriv, hkdfSync } from 'node:crypto';
import test from 'node:test';
import { embed, extract } from './embedding.mjs';
import * as A from './kic.mjs';
import { candidateB, decrypt, deriveProgram, encrypt, sealTrial } from './kic-b.mjs';
import { encryptProgram } from './protect.mjs';
import { decodeTokens, encodeTokens, modes } from './symbolic.mjs';

const key = Buffer.alloc(32, 0x55);
const salt = Buffer.alloc(19, 0x77);
const vector = 'h£SæpOÞX5=R%hwhJ-!luSt+£icXSÞæ!I£æp@z3GO7fy#XVkD8Gk!y&bm#uVø';
const goblin = Buffer.from('GOBLIN');

test('compact vector recovers a three-byte instruction record and exact Rust cells', () => {
  const program = deriveProgram(key, salt);
  const seeds = [...program.seeds, ...program.sources.slice(1).map(s => s.seed)];
  assert.equal(new Set(seeds).size, 8);
  assert.equal(seeds[0], 'edd1f136f6668afeec3e81a05aea2071a70206f6e07c03ffaa4aee12f87a39cb');
  assert.notDeepEqual(program, deriveProgram(key, Buffer.alloc(19)));
  assert.notDeepEqual(program, deriveProgram(Buffer.alloc(32), salt));
  assert.equal(sealTrial(goblin, key, 'identity', salt), vector);
  assert.deepEqual(decrypt(vector, key), goblin);
  const {cells, protectedProgram} = extract(key, vector, candidateB);
  assert.deepEqual(cells, Buffer.from('221c4f4f3337060e15243e3f', 'hex'));
  const reference = A.sealTrial(goblin, key, program, Buffer.alloc(19, 1));
  assert.equal(reference.length, 433);
  assert.equal(vector.length, 60);
  assert.deepEqual(extract(key, reference).cells, cells);
  assert.throws(() => A.decrypt(vector, key));
  assert.throws(() => decrypt(reference, key));
  const subkey = hkdfSync('sha256', key, salt, 'RunesLab/KIC-B/instructions', 32);
  const cipher = createDecipheriv('chacha20-poly1305', subkey, salt.subarray(0, 12), {authTagLength: 16});
  cipher.setAAD(Buffer.concat([Buffer.from('RunesLab/KIC-B/'), salt, cells]));
  cipher.setAuthTag(protectedProgram.subarray(-16));
  assert.deepEqual(Buffer.concat([cipher.update(protectedProgram.subarray(0, 3)), cipher.final()]),
    Buffer.of(1, 1, 0));
});

test('each preprocessing choice is recovered using just the string and key', () => {
  const allBytes = Buffer.from(Array.from({length: 256}, (_, i) => i));
  const patterns = Buffer.from('strspringshthchdreresng\0\r\nStréø🗝st');
  for (const mode of modes) {
    for (const input of [Buffer.alloc(0), allBytes, patterns, Buffer.alloc(312), Buffer.alloc(4096, 255)]) {
      const message = encrypt(input, key, mode);
      assert.deepEqual(decrypt(message, key), input);
      assert.notEqual(message, encrypt(input, key, mode));
      if (!input.length) assert.equal(message.length, 48);
    }
  }
  assert.equal(encrypt(Buffer.from('string'), key, 'combined').length, 52);
  assert.throws(() => encrypt(goblin, key, 'unrecognized'));
  assert.throws(() => encrypt(Buffer.alloc(2 ** 19 + 1), key));
});

test('literal binary path, dictionary tokens, aliases and inverse order', () => {
  const text = Buffer.from('string');
  const aliasKey = Buffer.alloc(32, 16);
  const fixed = encodeTokens(text, 'dictionary');
  assert.deepEqual(fixed, Buffer.of(3, 13, 3, 15)); // tokens 256 and 258
  const combined = encodeTokens(text, 'combined', aliasKey);
  assert.deepEqual(combined, Buffer.of(75, 33, 78, 58));
  assert.deepEqual(decodeTokens(combined, 'combined'), text);
  const zeros = Buffer.alloc(312);
  assert.deepEqual(encodeTokens(zeros, 'dictionary'), encodeTokens(zeros, 'identity'));
  assert.deepEqual(encodeTokens(zeros, 'combined', aliasKey), encodeTokens(zeros, 'aliases', aliasKey));
  assert.notDeepEqual(encodeTokens(zeros, 'aliases', aliasKey), encodeTokens(zeros, 'identity'));
  for (let alias = 0; alias < 24; alias++) {
    for (let token = 0; token < 256; token++) {
      const value = token + 266 * alias;
      const digits = Buffer.of(Math.floor(value / 81), value % 81);
      assert.deepEqual(decodeTokens(digits, 'aliases'), Buffer.of(token));
    }
  }
});

test('malformed tokens and expansion beyond the input bound are rejected', () => {
  for (const digits of [Buffer.of(1), Buffer.of(0, 81), Buffer.of(80, 80)]) {
    assert.throws(() => decodeTokens(digits, 'combined'));
  }
  assert.throws(() => decodeTokens(Buffer.of(3, 13), 'aliases'));
  assert.throws(() => decodeTokens(Buffer.of(3, 23), 'dictionary'));
  assert.throws(() => decodeTokens(Buffer.alloc(400000, Buffer.of(3, 13)), 'dictionary'), /expansion/);
});

test('every transmitted position, length, key and authenticated profile is checked', () => {
  assert.throws(() => decrypt(vector, Buffer.alloc(32)), /invalid KIC-B/);
  for (let i = 0; i < vector.length; i++) {
    const changed = vector.slice(0, i) + (vector[i] === 'A' ? 'B' : 'A') + vector.slice(i + 1);
    assert.throws(() => decrypt(changed, key), /invalid KIC-B/);
    assert.throws(() => decrypt(vector.slice(0, i), key), /invalid KIC-B/);
  }
  assert.throws(() => decrypt(vector + 'AA', key));
  const {cells, protectedProgram} = extract(key, vector, candidateB);
  assert.throws(() => decrypt(embed(key, salt, protectedProgram, cells.reverse(), candidateB), key));
  for (let i = 0; i < 3; i++) {
    const record = Buffer.of(1, 1, 0);
    record[i] = 255;
    const s = Buffer.alloc(19, i + 17);
    const subkey = hkdfSync('sha256', key, s, 'RunesLab/KIC-B/instructions', 32);
    const aad = Buffer.concat([Buffer.from(candidateB.domain), s, cells]);
    const bad = encryptProgram(record, aad, subkey, s.subarray(0, 12));
    assert.throws(() => decrypt(embed(key, s, bad, cells, candidateB), key), /invalid KIC-B/);
  }
});
