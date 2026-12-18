import assert from 'node:assert/strict';
import { createDecipheriv, hkdfSync } from 'node:crypto';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { alphabet, embed, extract, pack, unpack } from './embedding.mjs';
import { decrypt, encrypt, sealTrial, trialProgram } from './kic.mjs';
import { fromText, toBinary } from './notation.mjs';

const program = fromText(readFileSync(new URL('example.rins', import.meta.url), 'utf8'));
const key = Buffer.alloc(32, 0x55);
const salt = Buffer.alloc(19, 0x77);
const vector = 'h£SæpOÞX5=R%hwhJ-!luSt+£%&#atbBx6tZuOOK%!%ALDGqL+4ZF94APPEy-!ø+§LPG-kÞSh$--S23DMuø=!qPbV£ÞFK3$?s0=%E!&qXvXKUÞøSPiRRæMXW?mp&ddOwIEs$ClVchtaØ#QeDbØ1S6';

test('one string and key recover arbitrary original bytes, with fresh messages on reuse', () => {
  for (const input of [Buffer.alloc(0), Buffer.from('GOBLIN 🗝\r\n\0'),
    Buffer.from(Array.from({length: 256}, (_, i) => i)), Buffer.alloc(2048, 255)]) {
    const message = encrypt(input, key);
    assert.equal(typeof message, 'string');
    assert.ok([...message].every(c => alphabet.includes(c)));
    assert.deepEqual(decrypt(Buffer.from(message).toString(), key), input);
    assert.notEqual(encrypt(input, key), message);
  }
});

test('published walks give two exact unencrypted endpoint digits and only RINS enters AEAD', () => {
  assert.equal(sealTrial(Buffer.of(1), key, program, salt), vector);
  assert.deepEqual(decrypt(vector, key), Buffer.of(1));
  const {cells, protectedProgram, labels} = extract(key, vector);
  assert.deepEqual(cells, Buffer.of(69, 42));
  assert.equal([...vector.slice(24)].filter((_, i) => !labels[i]).join(''), alphabet[69] + alphabet[42]);
  const subkey = hkdfSync('sha256', key, salt, 'RunesLab/KIC-A/instructions', 32);
  const cipher = createDecipheriv('chacha20-poly1305', subkey, salt.subarray(0, 12), {authTagLength: 16});
  cipher.setAAD(Buffer.concat([Buffer.from('RunesLab/KIC-A/'), salt, Buffer.of(93, 0, 0, 69, 42)]));
  cipher.setAuthTag(protectedProgram.subarray(-16));
  const clear = Buffer.concat([cipher.update(protectedProgram.subarray(0, -16)), cipher.final()]);
  assert.deepEqual(clear, toBinary(program));
});

test('slot selection needs only key, salt, body size and embedded length', () => {
  const {protectedProgram, cells, labels} = extract(key, vector);
  const arbitrary = Buffer.alloc(protectedProgram.length, 123);
  const recover = (k, s) => extract(k, embed(k, s, arbitrary, cells));
  assert.deepEqual(recover(key, salt).labels, labels);
  assert.deepEqual(recover(key, salt).protectedProgram, arbitrary);
  assert.notDeepEqual(recover(Buffer.alloc(32), salt).labels, labels);
  assert.notDeepEqual(recover(key, Buffer.alloc(19)).labels, labels);
  assert.throws(() => decrypt(embed(key, salt, protectedProgram, cells.reverse()), key));
});

test('wrong keys, changed glyphs, truncation, appended data and foreign characters fail', () => {
  assert.throws(() => decrypt(vector, Buffer.alloc(32)), /invalid KIC/);
  for (let i = 0; i < vector.length; i++) {
    const other = vector[i] === 'A' ? 'B' : 'A';
    assert.throws(() => decrypt(vector.slice(0, i) + other + vector.slice(i + 1), key), /invalid KIC/);
    assert.throws(() => decrypt(vector.slice(0, i), key), /invalid KIC/);
  }
  for (const bad of [vector + 'AA', vector + '\n', 'ø'.repeat(40), 'A'.repeat(2 ** 21 + 1)]) {
    assert.throws(() => decrypt(bad, key), /invalid KIC/);
  }
});

test('canonical radix blocks include partial blocks and leading zeros', () => {
  assert.equal(pack(Buffer.alloc(19)).length, 24);
  for (let size = 0; size <= 57; size++) {
    for (const byte of [0, 1, 255]) {
      const bytes = Buffer.alloc(size, byte);
      assert.deepEqual(unpack(pack(bytes), size), bytes);
    }
  }
  assert.throws(() => unpack(Buffer.of(80, 80), 1), /noncanonical/);
  assert.throws(() => unpack(Buffer.of(0, 81), 1), /digit/);
});

test('switching with a zero final distance still selects the last grid', () => {
  const p = trialProgram();
  p.sources[2] = {kind: 'fixed', values: [2]};
  p.sources[3] = {kind: 'repeat', values: [0, 2]};
  p.sources[5] = {kind: 'repeat', values: [0xffffffff, 0]};
  const input = Buffer.from('repeated repeated');
  assert.deepEqual(decrypt(sealTrial(input, key, p, Buffer.alloc(19, 2)), key), input);
  p.sources[5] = {kind: 'fixed', values: [0]};
  p.seeds[2] = program.seeds[0];
  const message = sealTrial(Buffer.of(1), key, p, Buffer.alloc(19, 3));
  assert.deepEqual(extract(key, message).cells, Buffer.of(65, 50));
  assert.deepEqual(decrypt(message, key), Buffer.of(1));
  p.mode = 'continuous';
  p.use[3] = null;
  assert.throws(() => sealTrial(input, key, p, salt), /tiled/);
});
