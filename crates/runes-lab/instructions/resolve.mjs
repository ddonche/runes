// Resolve named sources. The walker receives ordinary numbers and explicit hops.
import { createHmac } from 'node:crypto';

function draw(s, id, pos, slot) {
  const [lo,hi] = s.values;
  const range = hi-lo+1;
  if (range === 1) return lo;
  const limit = 2**32 - (2**32 % range);
  const address = Buffer.alloc(16);
  address.writeUInt32LE(id,0);
  address.writeUInt32LE(pos,4);
  address.writeUInt32LE(slot,8);
  for (let retry=0;retry<128;retry++) {
    address.writeUInt32LE(retry,12);
    const digest = createHmac('sha256',Buffer.from(s.seed,'hex'))
      .update('RINS1/draw','ascii').update(address).digest();
    const x = digest.readUInt32LE();
    if (x < limit) return lo + x % range;
  }
  throw new Error('generator rejection limit');
}

export function* walks(program, count) {
  if (!Number.isSafeInteger(count) || count < 0 || count > 2**26) throw new Error('invalid symbol count');
  let hopTotal = 0;
  for (let pos=0;pos<count;pos++) {
    function value(field, slot=0) {
      const id = program.use[field], s = program.sources[id];
      if (s.kind === 'gen') return draw(s,id,pos,slot);
      const index = slot === 0 ? pos : hopTotal + slot-1;
      return s.values[index % s.values.length];
    }
    const region = value(0), start = value(1), n = value(2);
    if (hopTotal+n > 2**26) throw new Error('walk budget exceeded');
    const hops = [];
    for (let slot=1;slot<=n;slot++) {
      hops.push({grid: program.mode === 'switch' ? value(3,slot) : null,
                 direction:value(4,slot), distance:value(5,slot)});
    }
    hopTotal += n;
    yield {region,start,hops};
  }
}
