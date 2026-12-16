// Message boundary for RINS notation. Plain text/binary codecs remain useful for local editing.
import { fromBinary, toBinary } from './notation.mjs';
import { openInstructions, sealInstructions } from './protect.mjs';

const maxEndpoints = 2 ** 26;

function checkCell(cell, capacity) {
  if (!Number.isInteger(cell) || cell < 0 || cell >= capacity) {
    throw new Error('ending cell outside the layout');
  }
}

export function sealMessage(program, endingCells, key, nonce) {
  const instructions = toBinary(program);
  const capacity = program.dims.reduce((a, b) => a * b, 1);
  if (!(Array.isArray(endingCells) || endingCells instanceof Uint32Array) ||
      endingCells.length > maxEndpoints) throw new Error('invalid ending cells');
  const endpoints = Buffer.alloc(4 + 4 * endingCells.length);
  endpoints.writeUInt32LE(endingCells.length);
  for (let i = 0; i < endingCells.length; i++) {
    checkCell(endingCells[i], capacity);
    endpoints.writeUInt32LE(endingCells[i], 4 + 4 * i);
  }
  return {
    encryptedInstructions: sealInstructions(instructions, endpoints, key, nonce),
    runesCiphertext: endpoints,
  };
}

export function openMessage(packet, key) {
  const { encryptedInstructions, runesCiphertext: endpoints } = packet;
  if (!Buffer.isBuffer(encryptedInstructions) || !Buffer.isBuffer(endpoints)) {
    throw new Error('expected encryptedInstructions and runesCiphertext');
  }
  const instructions = openInstructions(encryptedInstructions, endpoints, key);
  const program = fromBinary(instructions);
  const capacity = program.dims.reduce((a, b) => a * b, 1);
  const endingCells = new Uint32Array(endpoints.readUInt32LE(0));
  for (let i = 0; i < endingCells.length; i++) {
    const cell = endpoints.readUInt32LE(4 + 4 * i);
    checkCell(cell, capacity);
    endingCells[i] = cell;
  }
  return { program, endingCells };
}
