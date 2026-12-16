import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fromText, toText, fromBinary, toBinary } from './notation.mjs';
import { walks } from './resolve.mjs';
import { sealInstructions, openInstructions } from './protect.mjs';

const sample = readFileSync(new URL('./example.rins',import.meta.url),'utf8');
const seed = '000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f';
const vector = Buffer.from('52494e5301000909010101'+seed+
  '0400000105070304010201080102050406030708010501110205f403010102000304','hex');

test('text and compact binary describe the same program',()=>{
  const p = fromText(sample);
  assert.deepEqual(toBinary(p),vector);
  assert.deepEqual(fromBinary(vector),p);
  assert.deepEqual(fromText(toText(p)),p);
  assert.deepEqual(toBinary(fromText(sample.replaceAll('seq K ','seq MyCount ').replace('hops K','hops MyCount'))),vector);
});

test('published text and bytes resolve to the walks exercised by Rust Core',()=>{
  const spec = readFileSync(new URL('../../../specifications/instruction-notation.md',import.meta.url),'utf8');
  const blocks = Array.from(spec.matchAll(/^```text\r?\n([\s\S]*?)^```/gm), m=>m[1]);
  const encoded = toBinary(fromText(blocks[0]));
  assert.deepEqual(encoded,Buffer.from(blocks[1].replace(/\s/g,''),'hex'));
  const fixture = readFileSync(new URL('./example.walks',import.meta.url),'utf8');
  const expected = fixture.trim().split(/\r?\n/).filter(line=>!line.startsWith('#'))
    .map(line=>line.split(/\s+/).slice(4));
  const actual = Array.from(walks(fromBinary(encoded),expected.length), w=>
    w.hops.map(h=>h.direction+':'+h.distance));
  assert.deepEqual(actual,expected);
});

test('hop counts advance once per symbol and hop tapes continue across symbols',()=>{
  const p = fromBinary(vector);
  const [a,b] = walks(p,2);
  assert.deepEqual(a.hops.map(h=>[h.direction,h.distance]),[[1,1],[2,17],[5,2],[4,5],[6,500],[3,1],[7,17]]);
  assert.deepEqual(b.hops.map(h=>[h.direction,h.distance]),[[8,2],[1,5],[2,500]]);
  assert.deepEqual([...walks(p,0)],[]);
  const reused = fromText(sample.replace('direction D','direction K').replace('distance L','distance K'));
  const [first,next] = walks(reused,2);
  assert.deepEqual(first.hops.map(h=>h.distance),[7,3,4,1,2,7,3]);
  assert.deepEqual(next.hops.map(h=>h.direction),[4,1,2]);
  assert.ok(first.hops.every(h=>h.distance === h.direction));
});

test('generated values use stable source, position and local hop addresses',()=>{
  const p = fromText(sample.replace('seq D repeat 1 2 5 4 6 3 7 8','seq D gen 1 8 '+seed));
  const [a,b] = walks(fromBinary(toBinary(p)),2);
  assert.deepEqual(a.hops.slice(0,4).map(h=>h.direction),[7,8,6,2]);
  assert.deepEqual(b.hops.map(h=>h.direction),[5,4,3]);
  const [,changed] = walks(fromText(toText(p).replace('repeat 7 3','repeat 1 3')),2);
  assert.deepEqual(changed.hops.map(h=>h.direction),[5,4,3]);
});

test('multiple regions, constituent seeds, per-hop grid selection',()=>{
  const p = fromText(sample.replace('continuous 9 9 1 1 1','switch 9 9 2 1 2')
    .replace('seed '+seed,('seed '+seed+'\n').repeat(4).trimEnd())
    .replace('region Z','seq Last fixed 1\nseq G repeat 3 0\nregion Last')
    .replace('select -','select G'));
  const [w] = walks(fromBinary(toBinary(p)),1);
  assert.equal(w.region,1);
  assert.deepEqual(w.hops.map(h=>h.grid),[3,0,3,0,3,0,3]);
});

test('reject malformed syntax, references, lengths and noncanonical integers',()=>{
  for (const s of [sample+'extra',sample.replace('region Z','region Undefined'),
    sample.replace('seq D','seq K'),sample.replace('hops K','hops Z'),
    sample.replace('direction D','direction L'),sample.replace('select -','select K'),
    sample.replace('1 17 2 5 500',''),sample.replace(seed,seed.slice(2))]) {
    assert.throws(()=>fromText(s));
  }
  for(let i=0;i<vector.length;i++) assert.throws(()=>fromBinary(vector.subarray(0,i)));
  for(const b of [Buffer.concat([vector,Buffer.from([0])]),
    Buffer.concat([vector.subarray(0,6),Buffer.from([0x89,0]),vector.subarray(7)]),
    Buffer.concat([vector.subarray(0,6),Buffer.from([255,255,255,255,16]),vector.subarray(7)])]) {
    assert.throws(()=>fromBinary(b));
  }
});

test('optional wrapper binds endpoint order; clear instruction bytes open identically',()=>{
  const key = Buffer.alloc(32,0x55), nonce = Buffer.alloc(12,0x77);
  const endpoints = Buffer.from('020000000100000005000000','hex');
  const packet = sealInstructions(vector,endpoints,key,nonce);
  assert.deepEqual(fromBinary(openInstructions(packet,endpoints,key)),fromText(sample));
  assert.throws(()=>openInstructions(packet,Buffer.from('020000000500000001000000','hex'),key));
  assert.throws(()=>openInstructions(packet,endpoints,Buffer.alloc(32)));
  for(let i=0;i<packet.length;i++) {
    const bad = Buffer.from(packet); bad[i] ^= 1;
    assert.throws(()=>openInstructions(bad,endpoints,key));
  }
});
