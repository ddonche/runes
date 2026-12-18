// Pass resolved walks over local pipes to the existing Rust spatial engine.
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { walks } from './resolve.mjs';

const executable = fileURLToPath(new URL('../../../target/release/runes-lab' +
  (process.platform === 'win32' ? '.exe' : ''), import.meta.url));

export function spatial(program, data, inverse = false, rawDigits = false) {
  const [width, height, columns, rows] = program.dims;
  if (width !== 9 || height !== 9 || program.seeds.length > 32 ||
      (program.mode === 'continuous' && columns * rows !== 1)) {
    throw new Error('KIC trial requires Core 9x9 grids, up to 32, with switching for tiled regions');
  }
  const count = inverse || rawDigits ? data.length : data.length * 2;
  if (count > 2 ** 20 || count % 2) throw new Error('invalid spatial input size');
  const header = Buffer.alloc(6);
  header[0] = Number(inverse) + (rawDigits ? 2 : 0);
  header[1] = program.seeds.length;
  header.writeUInt32LE(count, 2);
  const chunks = [header, ...program.seeds.map(seed => Buffer.from(seed, 'hex')), data];
  let block = Buffer.alloc(65536);
  let offset = 0;
  let total = 0;
  for (const {region, hops} of walks(program, count)) {
    total += hops.length;
    if (total > 2 ** 23) throw new Error('KIC trial hop budget exceeded');
    if (offset + 1 + 6 * hops.length > block.length) {
      chunks.push(block.subarray(0, offset));
      block = Buffer.alloc(65536);
      offset = 0;
    }
    block[offset++] = hops.length;
    for (const hop of hops) {
      // In switch mode the first selection carries the starting ID to its grid.
      block[offset++] = hop.grid ?? region;
      block[offset++] = hop.direction - 1;
      offset = block.writeUInt32LE(hop.distance, offset);
    }
  }
  chunks.push(block.subarray(0, offset));
  const result = spawnSync(executable, ['kic-walk'], {
    input: Buffer.concat(chunks), windowsHide: true, maxBuffer: 2 ** 21,
  });
  if (result.error) throw result.error;
  if (result.status !== 0 || result.stdout.length !== (inverse && !rawDigits ? count / 2 : count)) {
    throw new Error('Rust spatial operation failed');
  }
  return result.stdout;
}
