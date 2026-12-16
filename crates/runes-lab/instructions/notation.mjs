// Runes Lab instruction interchange. Layouts and sequences are data only.
const fields = ['region', 'start', 'hops', 'select', 'direction', 'distance'];
const modes = ['continuous', 'switch'];
const kinds = ['fixed', 'repeat', 'gen'];
const max = 0xffffffff;
const magic = Buffer.from('RINS\x01', 'latin1');

function requireThat(ok, why) {
  if (!ok) throw new Error(why);
}
function uint(value) {
  requireThat(Number.isInteger(value) && value >= 0 && value <= max, 'invalid u32');
  return value;
}
function decimal(s) {
  requireThat(/^(0|[1-9][0-9]*)$/.test(s), 'invalid decimal');
  return uint(Number(s));
}
function seed(s) {
  requireThat(typeof s === 'string' && /^[a-f0-9]{64}$/.test(s), 'expected 32-byte lowercase hex seed');
  return s;
}
function geometry(dims) {
  requireThat(dims.length === 5 && dims.every(n => uint(n) > 0), 'invalid layout dimensions');
  const [w,h,c,r,n] = dims;
  requireThat(w*h <= 65536 && c*r*n <= 4096 && w*h*c*r*n <= max, 'layout exceeds v1 limits');
  return c*r*n;
}
function validate(p) {
  requireThat(modes.includes(p.mode) && geometry(p.dims) === p.seeds.length, 'invalid layout');
  p.seeds.forEach(seed);
  requireThat(p.sources.length > 0 && p.sources.length <= 256, 'invalid source count');
  for (const s of p.sources) {
    requireThat(kinds.includes(s.kind), 'unknown source type');
    if (s.kind === 'gen') {
      requireThat(s.values.length === 2 && uint(s.values[0]) <= uint(s.values[1]), 'invalid generator range');
      seed(s.seed);
    } else {
      requireThat(s.values.length > 0 && s.values.length <= 4096, 'invalid sequence length');
      requireThat(s.kind !== 'fixed' || s.values.length === 1, 'constant needs one value');
      s.values.forEach(uint);
    }
  }
  const [, , c,r,n] = p.dims;
  const bounds = [[0,n-1],[0,c*r-1],[1,64],[0,c*r*n-1],[1,8],[0,max]];
  requireThat(p.use.length === fields.length, 'invalid binding count');
  for (const [i,id] of p.use.entries()) {
    if (fields[i] === 'select' && p.mode === 'continuous') {
      requireThat(id === null, 'continuous layout crosses seams by movement');
      continue;
    }
    const s = p.sources[uint(id)];
    requireThat(s && s.values.every(v => v >= bounds[i][0] && v <= bounds[i][1]), 'binding out of range: '+fields[i]);
  }
  return p;
}

export function fromText(text) {
  requireThat(Buffer.byteLength(text) <= 16*1024*1024, 'text input too large');
  const lines = text.split(/\r?\n/).map(s => s.split('#')[0].trim()).filter(Boolean);
  requireThat(lines.shift() === 'RINS/1', 'unknown instruction version');
  const [layout,mode,...numbers] = (lines.shift() ?? '').split(/\s+/);
  requireThat(layout === 'layout', 'missing layout');
  const dims = numbers.map(decimal);
  const count = geometry(dims);
  const seeds = [], sources = [], names = new Map();
  let line = 0;
  for (; line < count; line++) {
    const t = (lines[line] ?? '').split(/\s+/);
    requireThat(t.length === 2 && t[0] === 'seed', 'expected one seed per grid');
    seeds.push(seed(t[1]));
  }
  while (line < lines.length && lines[line].split(/\s+/,1)[0] === 'seq') {
    const [,name,kind,...args] = lines[line++].split(/\s+/);
    requireThat(/^[A-Za-z][A-Za-z0-9_]*$/.test(name ?? '') && !names.has(name), 'invalid source name');
    names.set(name,sources.length);
    const key = kind === 'gen' ? seed(args.pop()) : undefined;
    sources.push({kind, values:args.map(decimal), seed:key});
  }
  const use = fields.map(field => {
    const t = (lines[line++] ?? '').split(/\s+/);
    requireThat(t.length === 2 && t[0] === field && (t[1] === '-' || names.has(t[1])), 'invalid binding: '+field);
    return t[1] === '-' ? null : names.get(t[1]);
  });
  requireThat(line === lines.length,'trailing text');
  return validate({mode,dims,seeds,sources,use});
}

export function toText(p) {
  validate(p);
  const lines = ['RINS/1', ['layout',p.mode,...p.dims].join(' '), ...p.seeds.map(s=>'seed '+s)];
  p.sources.forEach((s,i) => lines.push(['seq','S'+i,s.kind,...s.values,...(s.kind === 'gen' ? [s.seed] : [])].join(' ')));
  fields.forEach((f,i)=>lines.push(f+' '+(p.use[i] === null ? '-' : 'S'+p.use[i])));
  return lines.join('\n')+'\n';
}

export function toBinary(p) {
  validate(p);
  const out = [...magic,modes.indexOf(p.mode)];
  function put(n) {
    while (n >= 128) { out.push((n % 128) + 128); n = Math.floor(n/128); }
    out.push(n);
  }
  p.dims.forEach(put);
  for (const s of p.seeds) out.push(...Buffer.from(s,'hex'));
  put(p.sources.length);
  for (const s of p.sources) {
    out.push(kinds.indexOf(s.kind));
    if (s.kind === 'repeat') put(s.values.length);
    s.values.forEach(put);
    if (s.kind === 'gen') out.push(...Buffer.from(s.seed,'hex'));
  }
  p.use.forEach(id=>put(id === null ? 0 : id+1));
  return Buffer.from(out);
}

export function fromBinary(input) {
  requireThat(input.length <= 8*1024*1024,'binary input too large');
  const buf = Buffer.from(input);
  let pos = 0;
  function take(n) {
    requireThat(n <= buf.length-pos,'truncated instructions');
    pos += n;
    return buf.subarray(pos-n,pos);
  }
  function get() {
    let value = 0;
    for (let i=0;i<5;i++) {
      const b = take(1)[0];
      value += (b % 128) * 128**i;
      if (b < 128) {
        requireThat(i === 0 || b !== 0,'overlong integer');
        return uint(value);
      }
    }
    throw new Error('u32 overflow');
  }
  requireThat(take(5).equals(magic),'unknown instruction version');
  const mode = modes[take(1)[0]];
  const dims = Array.from({length:5},get);
  const seeds = Array.from({length:geometry(dims)},()=>take(32).toString('hex'));
  const n = get();
  requireThat(n > 0 && n <= 256,'invalid source count');
  const sources = Array.from({length:n},()=>{
    const kind = kinds[take(1)[0]];
    requireThat(kind,'unknown source type');
    const len = kind === 'gen' ? 2 : kind === 'repeat' ? get() : 1;
    requireThat(len > 0 && len <= 4096,'invalid sequence length');
    const values = Array.from({length:len},get);
    const seed = kind === 'gen' ? take(32).toString('hex') : undefined;
    return {kind,values,seed};
  });
  const use = fields.map(()=>{ const ref=get(); return ref === 0 ? null : ref-1; });
  requireThat(pos === buf.length,'trailing bytes');
  return validate({mode,dims,seeds,sources,use});
}
