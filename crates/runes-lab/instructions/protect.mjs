// Optional Lab envelope. This adapter only handles bytes; the caller owns nonce allocation.
import { createCipheriv, createDecipheriv } from 'node:crypto';

const magic = Buffer.from('RIPA\x01','latin1');

function aad(endpoints) {
  if (!Buffer.isBuffer(endpoints) || endpoints.length < 4 ||
      endpoints.readUInt32LE(0) > 2**26 ||
      endpoints.length !== 4 + 4*endpoints.readUInt32LE(0)) throw new Error('invalid endpoint list');
  return Buffer.concat([magic,endpoints]);
}
export function sealInstructions(bytes, endpoints, key, nonce) {
  if (key.length !== 32 || nonce.length !== 12 || bytes.length > 8*1024*1024) throw new Error('invalid sealing input');
  return Buffer.concat([magic,nonce,encryptProgram(bytes,aad(endpoints),key,nonce)]);
}

export function encryptProgram(bytes, associatedData, key, nonce) {
  const cipher = createCipheriv('chacha20-poly1305',key,nonce,{authTagLength:16});
  cipher.setAAD(associatedData);
  return Buffer.concat([cipher.update(bytes),cipher.final(),cipher.getAuthTag()]);
}
export function openInstructions(packet, endpoints, key) {
  if (key.length !== 32 || packet.length < 33 || packet.length > 8*1024*1024+33 ||
      !packet.subarray(0,5).equals(magic)) throw new Error('invalid protected packet');
  return decryptProgram(packet.subarray(17),aad(endpoints),key,packet.subarray(5,17));
}

export function decryptProgram(packet, associatedData, key, nonce) {
  if (packet.length < 16) throw new Error('missing instruction tag');
  const cipher = createDecipheriv('chacha20-poly1305',key,nonce,{authTagLength:16});
  cipher.setAAD(associatedData);
  cipher.setAuthTag(packet.subarray(-16));
  return Buffer.concat([cipher.update(packet.subarray(0,-16)),cipher.final()]);
}
