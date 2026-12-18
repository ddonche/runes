// Shared provisional KIC placement. A carries a length, B uses a fixed record.
import { createHmac, hkdfSync } from 'node:crypto';

export const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!#$%&*+-=?@§£¥ÆØÞæø';
const candidateA = {domain: 'RunesLab/KIC-A/'};
const saltBytes = 19;
const maxGlyphs = 2 ** 21;
const blockWidths = Array.from({length: 20}, (_, bytes) => {
  let digits = 0;
  while (81n ** BigInt(digits) < 256n ** BigInt(bytes)) digits++;
  return digits;
});

function width(bytes) {
  return 24 * Math.floor(bytes / 19) + blockWidths[bytes % 19];
}

// Each block is a big-endian integer, left padded to its exact digit count.
export function pack(bytes) {
  const digits = Buffer.alloc(width(bytes.length));
  let cursor = 0;
  for (let offset = 0; offset < bytes.length; offset += 19) {
    const block = bytes.subarray(offset, offset + 19);
    let value = 0n;
    for (const b of block) value = value * 256n + BigInt(b);
    const end = cursor + blockWidths[block.length];
    for (let i = end - 1; i >= cursor; i--) {
      digits[i] = Number(value % 81n);
      value /= 81n;
    }
    cursor = end;
  }
  return digits;
}

export function unpack(digits, size) {
  if (digits.length !== width(size)) throw new Error('invalid digit count');
  const bytes = Buffer.alloc(size);
  let cursor = 0;
  for (let offset = 0; offset < size; offset += 19) {
    const count = Math.min(19, size - offset);
    let value = 0n;
    for (let i = 0; i < blockWidths[count]; i++) {
      const digit = digits[cursor++];
      if (digit >= 81) throw new Error('invalid digit');
      value = value * 81n + BigInt(digit);
    }
    for (let i = offset + count - 1; i >= offset; i--) {
      bytes[i] = Number(value & 255n);
      value >>= 8n;
    }
    if (value) throw new Error('noncanonical block');
  }
  return bytes;
}

export function derive(key, salt, role, profile = candidateA) {
  if (!Buffer.isBuffer(key) || key.length !== 32 || !Buffer.isBuffer(salt) || salt.length !== saltBytes) {
    throw new Error('invalid key or salt');
  }
  return Buffer.from(hkdfSync('sha256', key, salt, profile.domain + role, 32));
}

// A lazy partial Fisher-Yates shuffle.
function positions(key, salt, size, profile) {
  const placementKey = derive(key, salt, 'placement', profile);
  const address = Buffer.alloc(8);
  address.writeUInt32LE(size);
  const pool = Uint32Array.from({length: size}, (_, i) => i);
  let words = Buffer.alloc(0);
  let counter = 0;
  let remaining = size;
  return function next() {
    if (!remaining) throw new Error('truncated body');
    const limit = 2 ** 32 - (2 ** 32 % remaining);
    let word;
    do {
      if (!words.length) {
        address.writeUInt32LE(counter++, 4);
        words = createHmac('sha256', placementKey).update(address).digest();
      }
      word = words.readUInt32LE();
      words = words.subarray(4);
    } while (word >= limit);
    const index = word % remaining;
    const selected = pool[index];
    pool[index] = pool[--remaining];
    return selected;
  };
}

export function lengthField(size) {
  const field = Buffer.alloc(3);
  field.writeUIntLE(size, 0, 3);
  return field;
}

export function embed(key, salt, protectedProgram, cells, profile = candidateA) {
  if (profile.fixedSize && profile.fixedSize !== protectedProgram.length) throw new Error('wrong record size');
  const size = (profile.fixedSize ? 0 : 4) + width(protectedProgram.length) + cells.length;
  if (size + 24 > maxGlyphs) throw new Error('KIC trial message too large');
  const next = positions(key, salt, size, profile);
  const body = Buffer.alloc(size, 255);
  if (!profile.fixedSize) {
    for (const digit of pack(lengthField(protectedProgram.length))) body[next()] = digit;
  }
  for (const digit of pack(protectedProgram)) body[next()] = digit;
  let cursor = 0;
  for (let i = 0; i < size; i++) {
    if (body[i] === 255) body[i] = cells[cursor++];
  }
  return Array.from(Buffer.concat([pack(salt), body]), id => alphabet[id]).join('');
}

// Extraction alone does not authenticate. Only the Lab evaluator uses the slot labels.
export function extract(key, message, profile = candidateA) {
  if (typeof message !== 'string' || message.length > maxGlyphs || message.length < 28) {
    throw new Error('invalid message size');
  }
  const digits = Buffer.alloc(message.length);
  for (let i = 0; i < message.length; i++) {
    const id = alphabet.indexOf(message[i]);
    if (id < 0) throw new Error('invalid glyph');
    digits[i] = id;
  }
  const salt = unpack(digits.subarray(0, 24), saltBytes);
  const body = digits.subarray(24);
  const next = positions(key, salt, body.length, profile);
  const labels = Buffer.alloc(body.length);
  function take(count, label) {
    const result = Buffer.alloc(count);
    for (let i = 0; i < count; i++) {
      const index = next();
      labels[index] = label;
      result[i] = body[index];
    }
    return result;
  }
  const size = profile.fixedSize ?? unpack(take(4, 2), 3).readUIntLE(0, 3);
  const n = width(size);
  const count = body.length - (profile.fixedSize ? 0 : 4) - n;
  if (size < 17 || count < 0 || count > 2 ** 20 || count % 2) throw new Error('invalid layout');
  const protectedProgram = unpack(take(n, 1), size);
  const cells = Buffer.alloc(count);
  let cursor = 0;
  for (let i = 0; i < body.length; i++) {
    if (labels[i] === 0) cells[cursor++] = body[i];
  }
  return {salt, protectedProgram, cells, labels};
}
