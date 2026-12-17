function encodeVarint(value: number): number[] {
  const out: number[] = [];
  let n = value;
  do {
    let byte = n & 0x7f;
    n >>>= 7;
    if (n !== 0) byte |= 0x80;
    out.push(byte);
  } while (n !== 0);
  return out;
}

function encodeUtf16Z(text: string): Uint8Array {
  const buf = new Uint8Array((text.length + 1) * 2);
  const view = new DataView(buf.buffer);
  for (let i = 0; i < text.length; i++) {
    view.setUint16(i * 2, text.charCodeAt(i), true);
  }
  return buf;
}

function pushDataEvent(bytes: number[], id: number, payload: Uint8Array): void {
  bytes.push(id, ...encodeVarint(payload.length), ...payload);
}

function wrapFlp(dt: number[], channelCount: number): Uint8Array {
  const out = new Uint8Array(22 + dt.length);
  const hdr = new DataView(out.buffer);
  out.set([0x46, 0x4c, 0x68, 0x64], 0); // FLhd
  hdr.setUint32(4, 6, true);
  hdr.setInt16(8, 0, true);
  hdr.setUint16(10, channelCount, true);
  hdr.setUint16(12, 96, true);
  out.set([0x46, 0x4c, 0x64, 0x74], 14); // FLdt
  hdr.setUint32(18, dt.length, true);
  out.set(dt, 22);
  return out;
}

export function makeMiniWav(): Uint8Array {
  const frames = 2400;
  const dataBytes = frames * 2;
  const buf = new ArrayBuffer(44 + dataBytes);
  const view = new DataView(buf);
  const bytes = new Uint8Array(buf);
  bytes.set([0x52, 0x49, 0x46, 0x46], 0); // RIFF
  view.setUint32(4, 36 + dataBytes, true);
  bytes.set([0x57, 0x41, 0x56, 0x45], 8); // WAVE
  bytes.set([0x66, 0x6d, 0x74, 0x20], 12); // fmt
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, 48000, true);
  view.setUint32(28, 96000, true);
  view.setUint16(32, 2, true);
  view.setUint16(34, 16, true);
  bytes.set([0x64, 0x61, 0x74, 0x61], 36); // data
  view.setUint32(40, dataBytes, true);
  for (let i = 0; i < frames; i++) {
    const sample = Math.sin((2 * Math.PI * 110 * i) / 48000) * 0.5;
    view.setInt16(44 + i * 2, Math.round(sample * 32767), true);
  }
  return bytes;
}

export function makeCompositeFlp(): Uint8Array {
  const dt: number[] = [];
  pushDataEvent(dt, 199, new TextEncoder().encode("21.2.0\0"));
  pushDataEvent(dt, 194, encodeUtf16Z("TS Roundtrip Song"));
  dt.push(156, 0x30, 0xec, 0x01, 0x00); // 126.000 BPM
  dt.push(33, 4, 34, 4);

  dt.push(64, 0, 0, 21, 2, 22, 1);
  pushDataEvent(dt, 201, encodeUtf16Z("3x Osc"));
  pushDataEvent(dt, 203, encodeUtf16Z("Lead Synth"));

  dt.push(64, 1, 0, 21, 2, 22, 2);
  pushDataEvent(dt, 201, encodeUtf16Z("3x Osc"));
  pushDataEvent(dt, 203, encodeUtf16Z("Sub Bass"));

  dt.push(65, 1, 0);
  pushDataEvent(dt, 193, encodeUtf16Z("Hook"));
  const noteBuf = new ArrayBuffer(48);
  const view = new DataView(noteBuf);
  view.setUint32(0, 0, true);
  view.setUint16(6, 0, true);
  view.setUint32(8, 96, true);
  view.setUint16(12, 64, true);
  view.setUint8(16, 120);
  view.setUint8(18, 64);
  view.setUint8(20, 64);
  view.setUint8(21, 110);
  view.setUint8(22, 128);
  view.setUint8(23, 128);

  view.setUint32(24, 32, true);
  view.setUint16(30, 1, true);
  view.setUint32(32, 64, true);
  view.setUint16(36, 40, true);
  view.setUint8(40, 120);
  view.setUint8(42, 64);
  view.setUint8(44, 64);
  view.setUint8(45, 100);
  view.setUint8(46, 128);
  view.setUint8(47, 128);
  pushDataEvent(dt, 224, new Uint8Array(noteBuf));
  return wrapFlp(dt, 2);
}

export function makeRichFlp(sampleFile: string): Uint8Array {
  const dt: number[] = [];
  pushDataEvent(dt, 199, new TextEncoder().encode("21.2.0\0"));
  pushDataEvent(dt, 194, encodeUtf16Z("Full Feature Song"));
  dt.push(156, 0x30, 0xec, 0x01, 0x00);
  dt.push(33, 4, 34, 4);

  dt.push(64, 0, 0, 21, 0, 22, 1);
  pushDataEvent(dt, 203, encodeUtf16Z("Kick Sample"));
  pushDataEvent(dt, 196, encodeUtf16Z(sampleFile));

  dt.push(64, 1, 0, 21, 5);
  pushDataEvent(dt, 203, encodeUtf16Z("Kick Level"));
  // Real FL `ev 234` 21-byte header + 2 x 24-byte points + 112-byte footer
  const autoBuf = new ArrayBuffer(21 + 48 + 112);
  const av = new DataView(autoBuf);
  av.setUint32(0, 1, true);
  av.setUint32(4, 64, true);
  av.setUint8(8, 0);
  av.setUint32(9, 4, true);
  av.setUint32(13, 3, true);
  av.setUint32(17, 2, true);
  av.setFloat64(21, 0, true);
  av.setFloat64(29, 0.5, true);
  av.setFloat32(37, 0.3, true);
  av.setUint32(41, 0, true);
  av.setFloat64(45, 4, true);
  av.setFloat64(53, 0.9, true);
  av.setFloat32(61, 0, true);
  av.setUint32(65, 2 << 24, true);
  pushDataEvent(dt, 234, new Uint8Array(autoBuf));

  // Real 20-byte `ev 227` link: channel 1 automation -> channel 0 volume (0x0000_0000)
  const linkBuf = new ArrayBuffer(20);
  const lv = new DataView(linkBuf);
  lv.setUint16(2, 1, true);
  lv.setUint32(8, 0x00000000, true);
  pushDataEvent(dt, 227, new Uint8Array(linkBuf));

  // Real 12-byte `ev 225` init event: Insert 1 -> Insert 2 send level = 0 (sidechain)
  const initBuf = new ArrayBuffer(12);
  const iv = new DataView(initBuf);
  iv.setUint32(0, 0, true);
  iv.setUint32(4, ((0x2000 + (1 << 6)) << 16) | (0x1f40 + 2), true);
  iv.setInt32(8, 0, true);
  pushDataEvent(dt, 225, new Uint8Array(initBuf));

  const flagsBuf = new Uint8Array(12);
  new DataView(flagsBuf.buffer).setUint32(4, 0x004c, true);
  pushDataEvent(dt, 204, encodeUtf16Z("Master"));
  pushDataEvent(dt, 236, flagsBuf);
  pushDataEvent(dt, 235, new Uint8Array([0, 0, 0]));
  pushDataEvent(dt, 204, encodeUtf16Z("Kick Bus"));
  pushDataEvent(dt, 236, flagsBuf);
  pushDataEvent(dt, 235, new Uint8Array([1, 0, 1]));
  pushDataEvent(dt, 204, encodeUtf16Z("Duck Bus"));
  pushDataEvent(dt, 236, flagsBuf);
  pushDataEvent(dt, 201, encodeUtf16Z("Fruity Compressor"));
  dt.push(98, 0, 0);
  pushDataEvent(dt, 235, new Uint8Array([1, 0, 0]));

  dt.push(65, 1, 0);
  const noteBuf = new ArrayBuffer(24);
  const nv = new DataView(noteBuf);
  nv.setUint32(0, 0, true);
  nv.setUint16(6, 0, true);
  nv.setUint32(8, 96, true);
  nv.setUint16(12, 60, true);
  nv.setUint8(16, 120);
  nv.setUint8(18, 64);
  nv.setUint8(20, 64);
  nv.setUint8(21, 110);
  nv.setUint8(22, 128);
  nv.setUint8(23, 128);
  pushDataEvent(dt, 224, new Uint8Array(noteBuf));

  dt.push(99, 0, 0);
  const plBuf = new ArrayBuffer(64);
  const pv = new DataView(plBuf);
  pv.setUint32(0, 0, true);
  pv.setUint16(4, 20480, true);
  pv.setUint16(6, 20481, true);
  pv.setUint32(8, 384, true);
  pv.setInt32(12, 500, true);
  pv.setInt32(24, -1, true);
  pv.setInt32(28, -1, true);
  pv.setUint32(32, 0, true);
  pv.setUint16(36, 20480, true);
  pv.setUint16(38, 1, true);
  pv.setUint32(40, 384, true);
  pv.setInt32(44, 499, true);
  pv.setInt32(56, -1, true);
  pv.setInt32(60, -1, true);
  pushDataEvent(dt, 233, new Uint8Array(plBuf));

  return wrapFlp(dt, 2);
}
