//! Offline ISO/IEC 18004 QR Code generator (Byte mode, ECC Level L, Versions 1–9).
//! Zero external dependencies and zero network calls — supports URLs up to 230 UTF-8 bytes
//! (including long `.ics?token=<64-hex>` calendar subscription feeds).

const GF_EXP = new Uint8Array(512);
const GF_LOG = new Uint8Array(256);

(() => {
  let x = 1;
  for (let i = 0; i < 255; i++) {
    GF_EXP[i] = x;
    GF_LOG[x] = i;
    x <<= 1;
    if (x & 0x100) x ^= 0x11d;
  }
  for (let i = 255; i < 512; i++) GF_EXP[i] = GF_EXP[i - 255];
})();

function gfMul(a: number, b: number): number {
  if (a === 0 || b === 0) return 0;
  return GF_EXP[GF_LOG[a] + GF_LOG[b]];
}

function rsGenerator(degree: number): number[] {
  let poly = [1];
  for (let i = 0; i < degree; i++) {
    const next = new Array<number>(poly.length + 1).fill(0);
    for (let j = 0; j < poly.length; j++) {
      next[j] ^= poly[j];
      next[j + 1] ^= gfMul(poly[j], GF_EXP[i]);
    }
    poly = next;
  }
  return poly;
}

function rsCompute(data: number[], ecLen: number): number[] {
  const gen = rsGenerator(ecLen);
  const res = new Array<number>(ecLen).fill(0);
  for (const byte of data) {
    const factor = byte ^ res[0];
    res.shift();
    res.push(0);
    for (let i = 0; i < ecLen; i++) {
      res[i] ^= gfMul(gen[i + 1], factor);
    }
  }
  return res;
}

/** ISO/IEC 18004 BCH(18, 6) version information bits (generator 0x1F25) for Versions >= 7. */
function versionInfoBits(version: number): number {
  let d = version << 12;
  for (let i = 5; i >= 0; i--) {
    if ((d >> (i + 12)) & 1) {
      d ^= 0x1f25 << i;
    }
  }
  return (version << 12) | d;
}

interface VersionSpec {
  version: number;
  size: number;
  dataCw: number;
  ecCwPerBlock: number;
  blocks: number[];
  align: number[];
}

// ISO/IEC 18004 Level-L specs for Versions 1..9 (Byte mode 8-bit count => up to 230 UTF-8 bytes)
const VERSION_SPECS: VersionSpec[] = [
  { version: 1, size: 21, dataCw: 19, ecCwPerBlock: 7, blocks: [19], align: [] },
  { version: 2, size: 25, dataCw: 34, ecCwPerBlock: 10, blocks: [34], align: [6, 18] },
  { version: 3, size: 29, dataCw: 55, ecCwPerBlock: 15, blocks: [55], align: [6, 22] },
  { version: 4, size: 33, dataCw: 80, ecCwPerBlock: 20, blocks: [80], align: [6, 26] },
  { version: 5, size: 37, dataCw: 108, ecCwPerBlock: 26, blocks: [108], align: [6, 30] },
  { version: 6, size: 41, dataCw: 136, ecCwPerBlock: 18, blocks: [68, 68], align: [6, 34] },
  { version: 7, size: 45, dataCw: 156, ecCwPerBlock: 20, blocks: [78, 78], align: [6, 22, 38] },
  { version: 8, size: 49, dataCw: 194, ecCwPerBlock: 24, blocks: [97, 97], align: [6, 24, 42] },
  { version: 9, size: 53, dataCw: 232, ecCwPerBlock: 30, blocks: [116, 116], align: [6, 26, 46] },
];

export const MAX_QR_UTF8_BYTES = VERSION_SPECS[VERSION_SPECS.length - 1].dataCw - 2; // 230

export function generateQrMatrix(text: string): boolean[][] {
  const utf8 = Array.from(new TextEncoder().encode(text));
  const spec = VERSION_SPECS.find((s) => utf8.length <= s.dataCw - 2);
  if (!spec) {
    throw new Error(`QR payload too long (${utf8.length} bytes; max ${MAX_QR_UTF8_BYTES}).`);
  }
  const payload = utf8;

  // Build bit buffer (Byte mode 0100 + 8-bit length + bytes + terminator)
  const bits: number[] = [];
  const pushBits = (val: number, len: number) => {
    for (let i = len - 1; i >= 0; i--) bits.push((val >> i) & 1);
  };
  pushBits(0b0100, 4);
  pushBits(payload.length, 8);
  for (const b of payload) pushBits(b, 8);
  for (let i = 0; i < 4 && bits.length < spec.dataCw * 8; i++) bits.push(0);
  while (bits.length % 8 !== 0) bits.push(0);

  const dataBytes: number[] = [];
  for (let i = 0; i < bits.length; i += 8) {
    let v = 0;
    for (let j = 0; j < 8; j++) v = (v << 1) | bits[i + j];
    dataBytes.push(v);
  }
  let padToggle = 0;
  while (dataBytes.length < spec.dataCw) {
    dataBytes.push(padToggle % 2 === 0 ? 0xec : 0x11);
    padToggle++;
  }

  // Split into RS blocks, compute EC codewords per block, and interleave
  const dataBlocks: number[][] = [];
  const ecBlocks: number[][] = [];
  let offset = 0;
  for (const blkLen of spec.blocks) {
    const blk = dataBytes.slice(offset, offset + blkLen);
    offset += blkLen;
    dataBlocks.push(blk);
    ecBlocks.push(rsCompute(blk, spec.ecCwPerBlock));
  }

  const maxDataLen = Math.max(...dataBlocks.map((b) => b.length));
  const allBytes: number[] = [];
  for (let i = 0; i < maxDataLen; i++) {
    for (const blk of dataBlocks) {
      if (i < blk.length) allBytes.push(blk[i]);
    }
  }
  for (let i = 0; i < spec.ecCwPerBlock; i++) {
    for (const ec of ecBlocks) {
      if (i < ec.length) allBytes.push(ec[i]);
    }
  }

  const allBits: number[] = [];
  for (const b of allBytes) {
    for (let i = 7; i >= 0; i--) allBits.push((b >> i) & 1);
  }

  const n = spec.size;
  const grid: (boolean | null)[][] = Array.from({ length: n }, () => Array(n).fill(null));
  const reserved: boolean[][] = Array.from({ length: n }, () => Array(n).fill(false));

  const setMod = (r: number, c: number, dark: boolean, res = true) => {
    if (r < 0 || c < 0 || r >= n || c >= n) return;
    grid[r][c] = dark;
    if (res) reserved[r][c] = true;
  };

  // Finder patterns + separators
  const placeFinder = (row: number, col: number) => {
    for (let dr = -1; dr <= 7; dr++) {
      for (let dc = -1; dc <= 7; dc++) {
        const rr = row + dr;
        const cc = col + dc;
        if (rr < 0 || cc < 0 || rr >= n || cc >= n) continue;
        const inOuter = dr >= 0 && dr <= 6 && dc >= 0 && dc <= 6;
        const dark =
          inOuter &&
          (dr === 0 ||
            dr === 6 ||
            dc === 0 ||
            dc === 6 ||
            (dr >= 2 && dr <= 4 && dc >= 2 && dc <= 4));
        setMod(rr, cc, dark, true);
      }
    }
  };
  placeFinder(0, 0);
  placeFinder(0, n - 7);
  placeFinder(n - 7, 0);

  // Alignment patterns (skip corners overlapping finder patterns)
  for (const ar of spec.align) {
    for (const ac of spec.align) {
      if ((ar <= 8 && ac <= 8) || (ar <= 8 && ac >= n - 9) || (ar >= n - 9 && ac <= 8)) {
        continue;
      }
      for (let dr = -2; dr <= 2; dr++) {
        for (let dc = -2; dc <= 2; dc++) {
          const dark = Math.max(Math.abs(dr), Math.abs(dc)) !== 1;
          setMod(ar + dr, ac + dc, dark, true);
        }
      }
    }
  }

  // Timing patterns
  for (let i = 8; i < n - 8; i++) {
    setMod(6, i, i % 2 === 0, true);
    setMod(i, 6, i % 2 === 0, true);
  }

  // Dark module
  setMod(4 * spec.version + 9, 8, true, true);

  // Reserve format info bits
  for (let i = 0; i < 9; i++) {
    if (!reserved[8][i]) reserved[8][i] = true;
    if (!reserved[i][8]) reserved[i][8] = true;
  }
  for (let i = 0; i < 8; i++) {
    reserved[8][n - 1 - i] = true;
    reserved[n - 1 - i][8] = true;
  }

  // Version information bits (Versions >= 7)
  if (spec.version >= 7) {
    const vBits = versionInfoBits(spec.version);
    for (let i = 0; i < 18; i++) {
      const bit = ((vBits >> i) & 1) === 1;
      const a = Math.floor(i / 3);
      const b = n - 11 + (i % 3);
      setMod(a, b, bit, true);
      setMod(b, a, bit, true);
    }
  }

  // Place data bits (zigzag upwards/downwards) with mask 0: (r + c) % 2 === 0
  let bitIdx = 0;
  let goingUp = true;
  for (let col = n - 1; col >= 1; col -= 2) {
    if (col === 6) col -= 1;
    for (let step = 0; step < n; step++) {
      const r = goingUp ? n - 1 - step : step;
      for (let dc = 0; dc < 2; dc++) {
        const c = col - dc;
        if (reserved[r][c]) continue;
        const rawBit = bitIdx < allBits.length ? allBits[bitIdx++] === 1 : false;
        const masked = (r + c) % 2 === 0 ? !rawBit : rawBit;
        grid[r][c] = masked;
      }
    }
    goingUp = !goingUp;
  }

  // Format info for ECC Level L (01) + Mask 0 (000) -> BCH masked 15-bit value = 0x77C4
  const fmt = 0x77c4;
  for (let i = 0; i < 15; i++) {
    const bit = ((fmt >> i) & 1) === 1;
    if (i < 6) grid[i][8] = bit;
    else if (i < 8) grid[i + 1][8] = bit;
    else grid[n - 15 + i][8] = bit;

    if (i < 8) grid[8][n - 1 - i] = bit;
    else if (i < 9) grid[8][7] = bit;
    else grid[8][14 - i] = bit;
  }

  return grid.map((row) => row.map((v) => Boolean(v)));
}

export function buildQrSvgPath(matrix: boolean[][]): string {
  const parts: string[] = [];
  for (let r = 0; r < matrix.length; r++) {
    for (let c = 0; c < matrix[r].length; c++) {
      if (matrix[r][c]) {
        parts.push(`M${c},${r}h1v1h-1z`);
      }
    }
  }
  return parts.join("");
}

/** Convenience wrapper returning a complete standalone SVG string with 4-module quiet zone. */
export function generateLocalQrSvg(text: string, size = 160): string {
  const matrix = generateQrMatrix(text);
  const quiet = 4;
  const total = matrix.length + quiet * 2;
  const d = buildQrSvgPath(matrix);
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${total} ${total}" width="${size}" height="${size}" shape-rendering="crispEdges"><rect width="${total}" height="${total}" fill="#FFFFFF"/><g transform="translate(${quiet},${quiet})"><path d="${d}" fill="#1C1917"/></g></svg>`;
}
