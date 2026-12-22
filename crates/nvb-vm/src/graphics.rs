//! NVB.Graphics: software bitmaps (shapes, text, image processing, PNG/BMP files).
//! Colors are Integers in 0xAARRGGBB form.
use crate::value::*;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug, Clone)]
pub struct Bitmap {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

pub type BitmapRef = Rc<RefCell<Bitmap>>;

pub fn argb(a: u32, r: u32, g: u32, b: u32) -> u32 {
    (a & 255) << 24 | (r & 255) << 16 | (g & 255) << 8 | (b & 255)
}

fn blend(dst: u32, src: u32) -> u32 {
    let sa = src >> 24;
    if sa == 255 {
        return src;
    }
    if sa == 0 {
        return dst;
    }
    let da = dst >> 24;
    let ch = |s: u32, d: u32| (s * sa + d * (255 - sa)) / 255;
    let oa = sa + da * (255 - sa) / 255;
    argb(oa, ch(src >> 16 & 255, dst >> 16 & 255), ch(src >> 8 & 255, dst >> 8 & 255), ch(src & 255, dst & 255))
}

impl Bitmap {
    pub fn new(w: usize, h: usize, fill: u32) -> Bitmap {
        Bitmap { w, h, px: vec![fill; w * h] }
    }
    pub fn get(&self, x: i64, y: i64) -> Option<u32> {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            None
        } else {
            Some(self.px[y as usize * self.w + x as usize])
        }
    }
    pub fn put(&mut self, x: i64, y: i64, c: u32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = y as usize * self.w + x as usize;
            self.px[i] = blend(self.px[i], c);
        }
    }
    pub fn fill_rect(&mut self, x: i64, y: i64, w: i64, h: i64, c: u32) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.put(xx, yy, c);
            }
        }
    }
    pub fn rect(&mut self, x: i64, y: i64, w: i64, h: i64, c: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.line(x, y, x + w - 1, y, c);
        self.line(x, y + h - 1, x + w - 1, y + h - 1, c);
        self.line(x, y, x, y + h - 1, c);
        self.line(x + w - 1, y, x + w - 1, y + h - 1, c);
    }
    pub fn line(&mut self, x0: i64, y0: i64, x1: i64, y1: i64, c: u32) {
        let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
        let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
        let (mut x, mut y, mut err) = (x0, y0, dx + dy);
        loop {
            self.put(x, y, c);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }
    pub fn ellipse(&mut self, x: i64, y: i64, w: i64, h: i64, c: u32, fill: bool) {
        if w <= 0 || h <= 0 {
            return;
        }
        let (cx, cy) = (x as f64 + w as f64 / 2.0, y as f64 + h as f64 / 2.0);
        let (rx, ry) = (w as f64 / 2.0, h as f64 / 2.0);
        for yy in y..y + h {
            for xx in x..x + w {
                let (dx, dy) = ((xx as f64 + 0.5 - cx) / rx, (yy as f64 + 0.5 - cy) / ry);
                let d = dx * dx + dy * dy;
                let edge = 1.0 - (1.5 / rx.min(ry)).min(0.5);
                if d <= 1.0 && (fill || d >= edge * edge) {
                    self.put(xx, yy, c);
                }
            }
        }
    }
    pub fn text(&mut self, s: &str, x: i64, y: i64, c: u32, scale: i64) {
        let sc = scale.max(1);
        let mut cx = x;
        for ch in s.chars() {
            let rows = glyph(ch.to_ascii_uppercase());
            for (ry, row) in rows.iter().enumerate() {
                for rx in 0..3 {
                    if row >> (2 - rx) & 1 == 1 {
                        self.fill_rect(cx + rx as i64 * sc, y + ry as i64 * sc, sc, sc, c);
                    }
                }
            }
            cx += 4 * sc;
        }
    }
    pub fn draw_image(&mut self, o: &Bitmap, x: i64, y: i64) {
        for yy in 0..o.h {
            for xx in 0..o.w {
                self.put(x + xx as i64, y + yy as i64, o.px[yy * o.w + xx]);
            }
        }
    }
    pub fn resize(&self, w: usize, h: usize) -> Bitmap {
        let mut o = Bitmap::new(w, h, 0);
        for y in 0..h {
            for x in 0..w {
                o.px[y * w + x] = self.px[(y * self.h / h.max(1)) * self.w + x * self.w / w.max(1)];
            }
        }
        o
    }
    pub fn crop(&self, x: i64, y: i64, w: i64, h: i64) -> Bitmap {
        let mut o = Bitmap::new(w.max(0) as usize, h.max(0) as usize, 0);
        for yy in 0..o.h {
            for xx in 0..o.w {
                o.px[yy * o.w + xx] = self.get(x + xx as i64, y + yy as i64).unwrap_or(0);
            }
        }
        o
    }
}

fn glyph(c: char) -> [u8; 5] {
    let g = |a: u8, b: u8, c: u8, d: u8, e: u8| [a, b, c, d, e];
    match c {
        '0' => g(7, 5, 5, 5, 7),
        '1' => g(2, 6, 2, 2, 7),
        '2' => g(7, 1, 7, 4, 7),
        '3' => g(7, 1, 7, 1, 7),
        '4' => g(5, 5, 7, 1, 1),
        '5' => g(7, 4, 7, 1, 7),
        '6' => g(7, 4, 7, 5, 7),
        '7' => g(7, 1, 2, 2, 2),
        '8' => g(7, 5, 7, 5, 7),
        '9' => g(7, 5, 7, 1, 7),
        'A' => g(2, 5, 7, 5, 5),
        'B' => g(6, 5, 6, 5, 6),
        'C' => g(3, 4, 4, 4, 3),
        'D' => g(6, 5, 5, 5, 6),
        'E' => g(7, 4, 6, 4, 7),
        'F' => g(7, 4, 6, 4, 4),
        'G' => g(3, 4, 5, 5, 3),
        'H' => g(5, 5, 7, 5, 5),
        'I' => g(7, 2, 2, 2, 7),
        'J' => g(1, 1, 1, 5, 2),
        'K' => g(5, 5, 6, 5, 5),
        'L' => g(4, 4, 4, 4, 7),
        'M' => g(5, 7, 7, 5, 5),
        'N' => g(6, 5, 5, 5, 5),
        'O' => g(2, 5, 5, 5, 2),
        'P' => g(6, 5, 6, 4, 4),
        'Q' => g(2, 5, 5, 6, 3),
        'R' => g(6, 5, 6, 5, 5),
        'S' => g(3, 4, 2, 1, 6),
        'T' => g(7, 2, 2, 2, 2),
        'U' => g(5, 5, 5, 5, 7),
        'V' => g(5, 5, 5, 5, 2),
        'W' => g(5, 5, 7, 7, 5),
        'X' => g(5, 5, 2, 5, 5),
        'Y' => g(5, 5, 2, 2, 2),
        'Z' => g(7, 1, 2, 4, 7),
        '.' => g(0, 0, 0, 0, 2),
        ',' => g(0, 0, 0, 2, 4),
        ':' => g(0, 2, 0, 2, 0),
        '!' => g(2, 2, 2, 0, 2),
        '?' => g(6, 1, 2, 0, 2),
        '-' => g(0, 0, 7, 0, 0),
        '+' => g(0, 2, 7, 2, 0),
        '=' => g(0, 7, 0, 7, 0),
        '/' => g(1, 1, 2, 4, 4),
        '(' => g(2, 4, 4, 4, 2),
        ')' => g(2, 1, 1, 1, 2),
        '_' => g(0, 0, 0, 0, 7),
        '*' => g(0, 5, 2, 5, 0),
        '%' => g(5, 1, 2, 4, 5),
        '#' => g(5, 7, 5, 7, 5),
        ' ' => g(0, 0, 0, 0, 0),
        _ => g(7, 5, 5, 5, 7),
    }
}

// ---------------------------------------------------------------- PNG / BMP
fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for b in data {
        c ^= *b as u32;
        for _ in 0..8 {
            c = if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for d in data {
        a = (a + *d as u32) % 65521;
        b = (b + a) % 65521;
    }
    b << 16 | a
}

pub fn encode_png(bm: &Bitmap) -> Vec<u8> {
    let mut raw = Vec::with_capacity((bm.w * 4 + 1) * bm.h);
    for y in 0..bm.h {
        raw.push(0);
        for x in 0..bm.w {
            let p = bm.px[y * bm.w + x];
            raw.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8]);
        }
    }
    let mut z = vec![0x78, 0x01];
    let mut chunks = raw.chunks(65535).peekable();
    if raw.is_empty() {
        z.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
    }
    while let Some(c) = chunks.next() {
        z.push(if chunks.peek().is_none() { 1 } else { 0 });
        z.extend_from_slice(&(c.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(c.len() as u16)).to_le_bytes());
        z.extend_from_slice(c);
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    let mut chunk = |kind: &[u8; 4], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(bm.w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(bm.h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    out
}

pub fn encode_bmp(bm: &Bitmap) -> Vec<u8> {
    let row = (bm.w * 3 + 3) / 4 * 4;
    let size = 54 + row * bm.h;
    let mut o = vec![b'B', b'M'];
    o.extend_from_slice(&(size as u32).to_le_bytes());
    o.extend_from_slice(&[0, 0, 0, 0]);
    o.extend_from_slice(&54u32.to_le_bytes());
    o.extend_from_slice(&40u32.to_le_bytes());
    o.extend_from_slice(&(bm.w as i32).to_le_bytes());
    o.extend_from_slice(&(bm.h as i32).to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&24u16.to_le_bytes());
    o.extend_from_slice(&[0; 24]);
    for y in (0..bm.h).rev() {
        let start = o.len();
        for x in 0..bm.w {
            let p = bm.px[y * bm.w + x];
            o.extend_from_slice(&[p as u8, (p >> 8) as u8, (p >> 16) as u8]);
        }
        while o.len() - start < row {
            o.push(0);
        }
    }
    o
}

fn decode_bmp(d: &[u8]) -> Result<Bitmap, String> {
    if d.len() < 54 || &d[0..2] != b"BM" {
        return Err("not a BMP file".into());
    }
    let le32 = |i: usize| u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]);
    let (off, w, h, bpp, comp) = (le32(10) as usize, le32(18) as i32, le32(22) as i32, u16::from_le_bytes([d[28], d[29]]), le32(30));
    if comp != 0 || (bpp != 24 && bpp != 32) || w <= 0 || h == 0 {
        return Err("only uncompressed 24/32-bit BMP files are supported".into());
    }
    let (wu, hu) = (w as usize, h.unsigned_abs() as usize);
    let bytes = (bpp / 8) as usize;
    let row = (wu * bytes + 3) / 4 * 4;
    let mut bm = Bitmap::new(wu, hu, 0);
    for y in 0..hu {
        let sy = if h > 0 { hu - 1 - y } else { y };
        for x in 0..wu {
            let i = off + sy * row + x * bytes;
            if i + bytes > d.len() {
                return Err("truncated BMP file".into());
            }
            let a = if bytes == 4 { d[i + 3] as u32 } else { 255 };
            bm.px[y * wu + x] = argb(a, d[i + 2] as u32, d[i + 1] as u32, d[i] as u32);
        }
    }
    Ok(bm)
}

// ---- inflate (RFC 1951), after the classic "puff" decoder
struct Bits<'a> {
    d: &'a [u8],
    pos: usize,
    bit: u32,
    cnt: u32,
}

impl<'a> Bits<'a> {
    fn need(&mut self, n: u32) -> Result<u32, String> {
        while self.cnt < n {
            let b = *self.d.get(self.pos).ok_or("unexpected end of compressed data")?;
            self.pos += 1;
            self.bit |= (b as u32) << self.cnt;
            self.cnt += 8;
        }
        let v = self.bit & ((1u32 << n) - 1);
        self.bit >>= n;
        self.cnt -= n;
        Ok(v)
    }
}

struct Huff {
    count: [u16; 16],
    symbol: Vec<u16>,
}

fn build(lengths: &[u8]) -> Huff {
    let mut count = [0u16; 16];
    for l in lengths {
        count[*l as usize] += 1;
    }
    let mut offs = [0u16; 16];
    for i in 1..15 {
        offs[i + 1] = offs[i] + count[i];
    }
    let mut symbol = vec![0u16; lengths.len()];
    for (s, l) in lengths.iter().enumerate() {
        if *l != 0 {
            symbol[offs[*l as usize] as usize] = s as u16;
            offs[*l as usize] += 1;
        }
    }
    Huff { count, symbol }
}

fn decode_sym(b: &mut Bits, h: &Huff) -> Result<usize, String> {
    let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
    for len in 1..16 {
        code |= b.need(1)? as i32;
        let count = h.count[len] as i32;
        if code - count < first {
            return Ok(h.symbol[(index + (code - first)) as usize] as usize);
        }
        index += count;
        first += count;
        first <<= 1;
        code <<= 1;
    }
    Err("invalid Huffman code".into())
}

fn inflate(d: &[u8]) -> Result<Vec<u8>, String> {
    const LB: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
    const LE: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
    const DB: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
    const DE: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
    let mut b = Bits { d, pos: 0, bit: 0, cnt: 0 };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = b.need(1)?;
        match b.need(2)? {
            0 => {
                b.bit = 0;
                b.cnt = 0;
                if b.pos + 4 > d.len() {
                    return Err("truncated stored block".into());
                }
                let len = u16::from_le_bytes([d[b.pos], d[b.pos + 1]]) as usize;
                b.pos += 4;
                if b.pos + len > d.len() {
                    return Err("truncated stored block".into());
                }
                out.extend_from_slice(&d[b.pos..b.pos + len]);
                b.pos += len;
            }
            t @ (1 | 2) => {
                let (lit, dist) = if t == 1 {
                    let mut l = [0u8; 288];
                    for (i, x) in l.iter_mut().enumerate() {
                        *x = match i {
                            0..=143 => 8,
                            144..=255 => 9,
                            256..=279 => 7,
                            _ => 8,
                        };
                    }
                    (build(&l), build(&[5u8; 30]))
                } else {
                    let (nlen, ndist, ncode) = (b.need(5)? as usize + 257, b.need(5)? as usize + 1, b.need(4)? as usize + 4);
                    const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
                    let mut cl = [0u8; 19];
                    for i in 0..ncode {
                        cl[ORDER[i]] = b.need(3)? as u8;
                    }
                    let clh = build(&cl);
                    let mut lengths = vec![0u8; nlen + ndist];
                    let mut i = 0;
                    while i < nlen + ndist {
                        let sym = decode_sym(&mut b, &clh)?;
                        if sym < 16 {
                            lengths[i] = sym as u8;
                            i += 1;
                        } else {
                            let (prev, rep) = match sym {
                                16 => {
                                    if i == 0 {
                                        return Err("invalid code lengths".into());
                                    }
                                    (lengths[i - 1], 3 + b.need(2)? as usize)
                                }
                                17 => (0, 3 + b.need(3)? as usize),
                                _ => (0, 11 + b.need(7)? as usize),
                            };
                            if i + rep > nlen + ndist {
                                return Err("invalid code lengths".into());
                            }
                            for _ in 0..rep {
                                lengths[i] = prev;
                                i += 1;
                            }
                        }
                    }
                    (build(&lengths[..nlen]), build(&lengths[nlen..]))
                };
                loop {
                    let sym = decode_sym(&mut b, &lit)?;
                    if sym < 256 {
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else {
                        let s = sym - 257;
                        if s >= 29 {
                            return Err("invalid length code".into());
                        }
                        let len = LB[s] as usize + b.need(LE[s] as u32)? as usize;
                        let ds = decode_sym(&mut b, &dist)?;
                        if ds >= 30 {
                            return Err("invalid distance code".into());
                        }
                        let dd = DB[ds] as usize + b.need(DE[ds] as u32)? as usize;
                        if dd > out.len() {
                            return Err("invalid distance".into());
                        }
                        for _ in 0..len {
                            out.push(out[out.len() - dd]);
                        }
                    }
                }
            }
            _ => return Err("invalid block type".into()),
        }
        if last == 1 {
            break;
        }
    }
    Ok(out)
}

fn decode_png(d: &[u8]) -> Result<Bitmap, String> {
    if d.len() < 33 || d[..8] != [0x89, b'P', b'N', b'G', 13, 10, 26, 10] {
        return Err("not a PNG file".into());
    }
    let (mut w, mut h, mut ct, mut depth, mut interlace) = (0usize, 0usize, 0u8, 0u8, 0u8);
    let mut idat = Vec::new();
    let mut i = 8;
    while i + 8 <= d.len() {
        let len = u32::from_be_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]) as usize;
        let kind = &d[i + 4..i + 8];
        let body = d.get(i + 8..i + 8 + len).ok_or("truncated PNG chunk")?;
        match kind {
            b"IHDR" => {
                w = u32::from_be_bytes([body[0], body[1], body[2], body[3]]) as usize;
                h = u32::from_be_bytes([body[4], body[5], body[6], body[7]]) as usize;
                depth = body[8];
                ct = body[9];
                interlace = body[12];
            }
            b"IDAT" => idat.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        i += 12 + len;
    }
    if depth != 8 || interlace != 0 || !matches!(ct, 0 | 2 | 4 | 6) || w == 0 || h == 0 || w * h > 100_000_000 {
        return Err("only non-interlaced 8-bit grayscale/RGB/RGBA PNG files are supported".into());
    }
    if idat.len() < 6 {
        return Err("missing image data".into());
    }
    let raw = inflate(&idat[2..])?;
    let bpp = match ct {
        0 => 1,
        4 => 2,
        2 => 3,
        _ => 4,
    };
    let stride = w * bpp;
    if raw.len() < (stride + 1) * h {
        return Err("image data is too short".into());
    }
    let mut cur = vec![0u8; stride];
    let mut prev = vec![0u8; stride];
    let mut bm = Bitmap::new(w, h, 0);
    for y in 0..h {
        let f = raw[y * (stride + 1)];
        cur.copy_from_slice(&raw[y * (stride + 1) + 1..(y + 1) * (stride + 1)]);
        for x in 0..stride {
            let a = if x >= bpp { cur[x - bpp] as i32 } else { 0 };
            let b = prev[x] as i32;
            let c = if x >= bpp { prev[x - bpp] as i32 } else { 0 };
            let add = match f {
                0 => 0,
                1 => a,
                2 => b,
                3 => (a + b) / 2,
                4 => {
                    let p = a + b - c;
                    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                    if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }
                }
                _ => return Err("invalid PNG filter".into()),
            };
            cur[x] = (cur[x] as i32 + add) as u8;
        }
        for x in 0..w {
            let p = &cur[x * bpp..x * bpp + bpp];
            bm.px[y * w + x] = match ct {
                0 => argb(255, p[0] as u32, p[0] as u32, p[0] as u32),
                4 => argb(p[1] as u32, p[0] as u32, p[0] as u32, p[0] as u32),
                2 => argb(255, p[0] as u32, p[1] as u32, p[2] as u32),
                _ => argb(p[3] as u32, p[0] as u32, p[1] as u32, p[2] as u32),
            };
        }
        std::mem::swap(&mut cur, &mut prev);
    }
    Ok(bm)
}

// ---------------------------------------------------------------- runtime glue
pub fn wrap(b: Bitmap) -> Value {
    Value::Native(Rc::new(RefCell::new(NativeObj::Bitmap(Rc::new(RefCell::new(b))))))
}

fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}

fn color(v: &Value) -> u32 {
    int(v) as u32
}

pub fn call_static(name: &str, a: &[Value]) -> Result<Value, RtErr> {
    let c = |n: u32| Value::Int(n as i32);
    Ok(match name {
        "Color.Rgb" => c(argb(255, int(&a[0]) as u32, int(&a[1]) as u32, int(&a[2]) as u32)),
        "Color.Argb" => c(argb(int(&a[0]) as u32, int(&a[1]) as u32, int(&a[2]) as u32, int(&a[3]) as u32)),
        "Color.Red" => c(argb(255, 255, 0, 0)),
        "Color.Green" => c(argb(255, 0, 160, 0)),
        "Color.Blue" => c(argb(255, 0, 0, 255)),
        "Color.Black" => c(argb(255, 0, 0, 0)),
        "Color.White" => c(argb(255, 255, 255, 255)),
        "Color.Yellow" => c(argb(255, 255, 255, 0)),
        "Color.Cyan" => c(argb(255, 0, 255, 255)),
        "Color.Magenta" => c(argb(255, 255, 0, 255)),
        "Color.Gray" => c(argb(255, 128, 128, 128)),
        "Color.Orange" => c(argb(255, 255, 165, 0)),
        "Color.Transparent" => c(0),
        "Bitmap.Create" => create(int(&a[0]), int(&a[1]))?,
        "Bitmap.Load" => {
            let path = a[0].display();
            let data = std::fs::read(&path).map_err(|e| RtErr { kind: "IOException", message: format!("cannot read '{}': {}", path, e) })?;
            let r = if data.starts_with(&[0x89, b'P']) { decode_png(&data) } else { decode_bmp(&data) };
            match r {
                Ok(b) => wrap(b),
                Err(e) => return rt("FormatException", format!("cannot load '{}': {}", path, e)),
            }
        }
        _ => return rt("InvalidOperationException", format!("unknown built-in '{}'", name)),
    })
}

pub fn create(w: i64, h: i64) -> Result<Value, RtErr> {
    if !(1..=16384).contains(&w) || !(1..=16384).contains(&h) {
        return rt("ArgumentException", "a bitmap must be between 1 and 16384 pixels in each direction");
    }
    Ok(wrap(Bitmap::new(w as usize, h as usize, argb(255, 255, 255, 255))))
}

pub fn get_prop(b: &Bitmap, name: &str) -> Result<Value, RtErr> {
    match name {
        "width" => Ok(Value::Int(b.w as i32)),
        "height" => Ok(Value::Int(b.h as i32)),
        _ => rt("InvalidOperationException", format!("Bitmap has no property '{}'", name)),
    }
}

pub fn call_method(r: &BitmapRef, name: &str, a: &[Value]) -> Result<Value, RtErr> {
    let mut b = r.borrow_mut();
    Ok(match name {
        "setpixel" => {
            let (x, y) = (int(&a[0]), int(&a[1]));
            if x >= 0 && y >= 0 && (x as usize) < b.w && (y as usize) < b.h {
                let i = y as usize * b.w + x as usize;
                b.px[i] = color(&a[2]);
            }
            Value::Nothing
        }
        "getpixel" => match b.get(int(&a[0]), int(&a[1])) {
            Some(p) => Value::Int(p as i32),
            None => return rt("IndexOutOfRangeException", format!("pixel ({}, {}) is outside the {}x{} bitmap", int(&a[0]), int(&a[1]), b.w, b.h)),
        },
        "clear" => {
            let c = color(&a[0]);
            b.px.iter_mut().for_each(|p| *p = c);
            Value::Nothing
        }
        "drawline" => {
            b.line(int(&a[0]), int(&a[1]), int(&a[2]), int(&a[3]), color(&a[4]));
            Value::Nothing
        }
        "drawrect" => {
            b.rect(int(&a[0]), int(&a[1]), int(&a[2]), int(&a[3]), color(&a[4]));
            Value::Nothing
        }
        "fillrect" => {
            b.fill_rect(int(&a[0]), int(&a[1]), int(&a[2]), int(&a[3]), color(&a[4]));
            Value::Nothing
        }
        "drawellipse" | "fillellipse" => {
            b.ellipse(int(&a[0]), int(&a[1]), int(&a[2]), int(&a[3]), color(&a[4]), name == "fillellipse");
            Value::Nothing
        }
        "drawtext" => {
            let scale = a.get(4).map(int).unwrap_or(1);
            b.text(&a[0].display(), int(&a[1]), int(&a[2]), color(&a[3]), scale);
            Value::Nothing
        }
        "drawimage" => {
            if let Value::Native(n) = &a[0] {
                if let NativeObj::Bitmap(o) = &*n.borrow() {
                    let o = o.borrow().clone();
                    b.draw_image(&o, int(&a[1]), int(&a[2]));
                    return Ok(Value::Nothing);
                }
            }
            return rt("InvalidCastException", "an image was expected");
        }
        "invert" => {
            b.px.iter_mut().for_each(|p| *p = (*p & 0xFF00_0000) | (!*p & 0x00FF_FFFF));
            Value::Nothing
        }
        "grayscale" => {
            b.px.iter_mut().for_each(|p| {
                let (r, g, bl) = (*p >> 16 & 255, *p >> 8 & 255, *p & 255);
                let y = (r * 299 + g * 587 + bl * 114) / 1000;
                *p = argb(*p >> 24, y, y, y);
            });
            Value::Nothing
        }
        "resize" => {
            let (w, h) = (int(&a[0]), int(&a[1]));
            if !(1..=16384).contains(&w) || !(1..=16384).contains(&h) {
                return rt("ArgumentException", "invalid bitmap size");
            }
            wrap(b.resize(w as usize, h as usize))
        }
        "crop" => wrap(b.crop(int(&a[0]), int(&a[1]), int(&a[2]), int(&a[3]))),
        "clone" => wrap(b.clone()),
        "save" => {
            let path = a[0].display();
            let lower = path.to_lowercase();
            let data = if lower.ends_with(".png") {
                encode_png(&b)
            } else if lower.ends_with(".bmp") {
                encode_bmp(&b)
            } else {
                return rt("ArgumentException", "Save supports the .png and .bmp extensions");
            };
            std::fs::write(&path, data).map_err(|e| RtErr { kind: "IOException", message: format!("cannot write '{}': {}", path, e) })?;
            Value::Nothing
        }
        _ => return rt("InvalidOperationException", format!("Bitmap has no method '{}'", name)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn png_and_bmp_roundtrip() {
        let mut b = Bitmap::new(5, 4, argb(255, 1, 2, 3));
        b.put(2, 1, argb(255, 250, 10, 20));
        b.put(0, 0, argb(128, 0, 0, 255));
        let p = decode_png(&encode_png(&b)).unwrap();
        assert_eq!((p.w, p.h), (5, 4));
        assert_eq!(p.px[1 * 5 + 2], argb(255, 250, 10, 20));
        let m = decode_bmp(&encode_bmp(&b)).unwrap();
        assert_eq!(m.px[1 * 5 + 2], argb(255, 250, 10, 20));
    }
    #[test]
    fn decodes_a_compressed_png() {
        // 2x2 RGB PNG produced by zlib: red, green / blue, white
        let hex = "89504e470d0a1a0a0000000d4948445200000002000000020802000000fdd49a73000000124944415478da63f8cfc0c000c20cff8100001fee05fbf1abba770000000049454e44ae426082";
        let data: Vec<u8> = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap()).collect();
        let b = decode_png(&data).unwrap();
        assert_eq!(b.px[0], argb(255, 255, 0, 0));
        assert_eq!(b.px[1], argb(255, 0, 255, 0));
        assert_eq!(b.px[2], argb(255, 0, 0, 255));
        assert_eq!(b.px[3], argb(255, 255, 255, 255));
    }
    #[test]
    fn decodes_a_dynamic_huffman_png() {
        // 24x12 RGB gradient compressed by zlib at level 9
        let hex = "89504e470d0a1a0a0000000d49484452000000180000000c0802000000f752ea22000003034944415478da15d28b7b15021cc7e15f6dedd6693b4e67ebd4e6636b471d6bcb5ab52d0e674dcd52cb498b3995a64d356656494baccca6646cc4b4b9ad12596218451ab9cc97502db98e5c97dc858787278fc7fb37bc66468ce13630f94c5926bf5160048d90a9dc5465aa31ea8c46a3c5d46eea307519dd868c5e539fa9df6461c690010c1b484a98c6846be22005229816c9ec28e6476b718c960ed66a070d43688aa5354e5b9dda798a76b9d83794fd6e8ec4eb68828e0f934518ce818c08c71ba1b151ca8d51be8319b15ceca4d4a52bddba3641b51ed68fe0ae24ee478f24ab73a45ef0f2da28def5f1619abe4cd70f6365d1a6a1613a3542a3a319e7e0ec38a6ba7461bc2ef5a82c91ab61650a377975db68dd93a68732782c9367c6b3375b6f4cd221bf3e09f04d3e3f4fc51ca68470254729cdc10427e7ba29f4e8a224cd4bd6222fd53eae4fa73e53774cd0a65c6df1f3781ecf4de1e542bd3543ef05f55931df9670621e16671a3e48a931ca8823c7cde4e14c477352b5c0a78a0c966771630eebfcba73b2ee2bd0b6e93c19e4f939bc1ad23b0bf441b9bea8e0fb2afe588eb98ca4084639c874e92c8fa6a0995e4ad258984965b6aef36b6dbe361472f74c1e2c667b484f97eac545eaa9e4e0323eaee1eb5afd54afbf36c8e28dd322392396f1f13a2749e7a76a561a73c771452ed704b4aa403717e9f662ee9dcbe685eca8d0b3d57a69a5deace570039f36726ca37e6dd33f9b651e636414e94eb23dca4bd6053e156772592e4bf25856a81b82baa544cda5b42de1e16a9ea8d1eeb57a65bdde6ee6fd4d7cdece77dbf57ba7fedd2d4b349d1ead335d9a94c8795e8a32b8245b97077455a156cc624d885bcbd858a90756e8d15a3db58e3dcdbcdeca812dfa6887beead28f7bf9b3870107b0ff43c728cb2d3f14f8086611f2abbc405541d584a82ba7b18a961ab5d7a9a3515d2d74b7a30e7abbd4d7ad7ee9975efeee23bc1f4b318d19ac89090aa4302d9dd939cccfd7e2222d2dd1ea321aaa685a456bbdb63669679b766d635f27fbf770a447470fe9789f7e3bc6c913449ee43f4d3259884f87f0580000000049454e44ae426082";
        let data: Vec<u8> = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap()).collect();
        let b = decode_png(&data).unwrap();
        assert_eq!((b.w, b.h), (24, 12));
        for (x, y) in [(7usize, 5usize), (23, 11), (0, 0)] {
            assert_eq!(b.px[y * 24 + x], argb(255, ((x * 10 + y * 3) % 256) as u32, ((x * y) % 256) as u32, if (x / 3 + y / 3) % 2 == 1 { 200 } else { 30 }));
        }
    }
    #[test]
    fn shapes_and_text_draw_pixels() {
        let mut b = Bitmap::new(20, 10, 0xFFFFFFFF);
        b.fill_rect(1, 1, 3, 3, argb(255, 0, 0, 0));
        assert_eq!(b.px[1 * 20 + 1], argb(255, 0, 0, 0));
        b.line(0, 9, 19, 9, argb(255, 255, 0, 0));
        assert_eq!(b.px[9 * 20 + 10], argb(255, 255, 0, 0));
        b.text("A", 10, 0, argb(255, 0, 0, 255), 1);
        assert!(b.px.iter().any(|p| *p == argb(255, 0, 0, 255)));
        b.ellipse(0, 0, 8, 8, argb(255, 0, 255, 0), true);
        assert_eq!(b.px[4 * 20 + 4], argb(255, 0, 255, 0));
    }
}
