// RIPA v2 message protection. The caller allocates a unique nonce per key.
import { createCipheriv, createDecipheriv } from 'node:crypto';

const magic = Buffer.from('RIPA\x02', 'latin1');
const nonceSize = 12;
const tagSize = 16;
const headerSize = magic.length + nonceSize;
const maxInstructions = 8 * 1024 * 1024;
const maxEndpoints = 2 ** 26;
const maxPacket = headerSize + 4 + maxInstructions + 4 + 4 * maxEndpoints + tagSize;

function validEndpoints(endpoints) {
  if (!Buffer.isBuffer(endpoints) || endpoints.length < 4) return false;
  const count = endpoints.readUInt32LE(0);
  return count <= maxEndpoints && endpoints.length === 4 + 4 * count;
}

export function sealInstructions(instructions, endpoints, key, nonce) {
  if (!Buffer.isBuffer(instructions) || instructions.length > maxInstructions ||
      !validEndpoints(endpoints) || key.length !== 32 || nonce.length !== nonceSize) {
    throw new Error('invalid sealing input');
  }
  const header = Buffer.concat([magic, nonce]);
  const length = Buffer.alloc(4);
  length.writeUInt32LE(instructions.length);
  const cipher = createCipheriv('chacha20-poly1305', key, nonce, { authTagLength: tagSize });
  cipher.setAAD(header);
  return Buffer.concat([
    header, cipher.update(length), cipher.update(instructions), cipher.update(endpoints),
    cipher.final(), cipher.getAuthTag(),
  ]);
}

export function openInstructions(packet, key) {
  if (!Buffer.isBuffer(packet) || packet.length < headerSize + 8 + tagSize ||
      packet.length > maxPacket || key.length !== 32 ||
      !packet.subarray(0, magic.length).equals(magic)) {
    throw new Error('invalid protected packet');
  }
  const nonce = packet.subarray(magic.length, headerSize);
  const cipher = createDecipheriv('chacha20-poly1305', key, nonce, { authTagLength: tagSize });
  cipher.setAAD(packet.subarray(0, headerSize));
  cipher.setAuthTag(packet.subarray(-tagSize));
  const plain = cipher.update(packet.subarray(headerSize, -tagSize));
  // ChaCha20 emits the complete plaintext in update. Verify before parsing or returning it.
  cipher.final();
  const length = plain.readUInt32LE(0);
  if (length > maxInstructions || length > plain.length - 8) {
    throw new Error('invalid protected packet');
  }
  const endpoints = plain.subarray(4 + length);
  if (!validEndpoints(endpoints)) throw new Error('invalid protected packet');
  return { instructions: plain.subarray(4, 4 + length), endpoints };
}
