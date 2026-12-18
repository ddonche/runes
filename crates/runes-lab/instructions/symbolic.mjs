// R4 Lab vocabulary v1. The first matching entry wins, longest entries first.
import { createHmac } from 'node:crypto';

const entries = ['str', 'spr', 'ing', 'sh', 'th', 'ch', 'dr', 'er', 'es', 'ng']
  .map(word => Buffer.from(word, 'ascii'));
const vocabulary = 256 + entries.length;
const aliases = Math.floor(81 ** 2 / vocabulary);
const maxBytes = 2 ** 19;
export const modes = Object.freeze(['identity', 'dictionary', 'aliases', 'combined']);

function flags(mode) {
  const id = modes.indexOf(mode);
  if (id < 0) throw new Error('unknown symbolic mode');
  return {dictionary: Boolean(id & 1), variations: Boolean(id & 2)};
}

function aliasStream(key) {
  const counter = Buffer.alloc(4);
  let block = Buffer.alloc(0);
  let index = 0;
  let number = 0;
  return () => {
    for (;;) {
      if (index === block.length) {
        counter.writeUInt32LE(number++);
        block = createHmac('sha256', key).update(counter).digest();
        index = 0;
      }
      const value = block[index++];
      if (value < 256 - 256 % aliases) return value % aliases;
    }
  };
}

export function encodeTokens(bytes, mode, aliasKey) {
  const {dictionary, variations} = flags(mode);
  if (!Buffer.isBuffer(bytes) || bytes.length > maxBytes) throw new Error('invalid symbolic input');
  const draw = variations ? aliasStream(aliasKey) : null;
  const digits = Buffer.alloc(2 * bytes.length);
  let end = 0;
  for (let i = 0; i < bytes.length;) {
    const match = dictionary ? entries.findIndex(entry =>
      bytes.subarray(i, i + entry.length).equals(entry)) : -1;
    const token = match < 0 ? bytes[i] : 256 + match;
    i += match < 0 ? 1 : entries[match].length;
    const value = token + (draw ? vocabulary * draw() : 0);
    digits[end++] = Math.floor(value / 81);
    digits[end++] = value % 81;
  }
  return digits.subarray(0, end);
}

export function decodeTokens(digits, mode) {
  const {dictionary, variations} = flags(mode);
  if (digits.length % 2 || digits.length > 2 * maxBytes) throw new Error('invalid token count');
  const bytes = Buffer.alloc(Math.min(maxBytes, (dictionary ? 3 : 1) * digits.length / 2));
  let end = 0;
  for (let i = 0; i < digits.length; i += 2) {
    const value = digits[i] * 81 + digits[i + 1];
    if (digits[i] >= 81 || digits[i + 1] >= 81 || value >= vocabulary * (variations ? aliases : 1)) {
      throw new Error('invalid symbolic ID');
    }
    const token = value % vocabulary;
    if (!dictionary && token >= 256) throw new Error('unexpected dictionary token');
    const entry = entries[token - 256];
    const length = entry?.length ?? 1;
    if (end + length > bytes.length) throw new Error('symbolic expansion limit');
    if (entry) bytes.set(entry, end);
    else bytes[end] = token;
    end += length;
  }
  return bytes.subarray(0, end);
}
