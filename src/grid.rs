const DEFAULT: u64 = (super::BG as u64) << 24 | super::FG as u64;
use super::{Line, N, W};
const ROWS: usize = N + 100;
const BLOCK: usize = 16;
// At worst every cell has its own 7-byte style, tag, run length and character.
const COUNT: usize = ROWS * (10 * W).div_ceil(BLOCK) + 1;
#[derive(Clone, Copy)]
struct Chunk {
    next: u16,
    bytes: [u8; BLOCK],
}
#[repr(C)]
pub struct Grid {
    heads: [u32; ROWS],
    free: u16,
    next: u16,
    current: usize,
    dirty: bool,
    line: Line,
    vacant: u16,
    changed: [u64; 10],
    styles: [u64; 16],
    pool: [Chunk; COUNT],
}
impl Grid {
    pub const fn new() -> Self {
        Self {
            heads: [0; ROWS],
            free: 0,
            next: 0,
            current: 0,
            dirty: false,
            line: [0; W],
            changed: [0; 10],
            vacant: 0,
            styles: [0; 16],
            pool: [Chunk {
                next: 0,
                bytes: [0; BLOCK],
            }; COUNT],
        }
    }
    fn mark(&mut self, r: usize) {
        self.changed[r / 64] |= 1 << (r % 64)
    }
    pub fn take_change(&mut self, r: usize) -> bool {
        let m = 1u64 << (r % 64);
        let p = &mut self.changed[r / 64];
        let changed = *p & m != 0;
        *p &= !m;
        changed
    }
    // Move live chunks above the new boundary into holes below it.
    pub fn trim(&mut self) {
        if self.vacant < 228 {
            return;
        }
        let live = self.next - self.vacant;
        for head in &mut self.heads {
            if *head > 65535 {
                continue;
            }
            let mut prev = 0;
            let mut id = *head as u16;
            while id != 0 {
                if id > live {
                    while self.free > live {
                        self.free = self.pool[self.free as usize].next
                    }
                    let dst = self.free;
                    self.free = self.pool[dst as usize].next;
                    self.pool[dst as usize] = self.pool[id as usize];
                    if prev == 0 {
                        *head = dst as u32
                    } else {
                        self.pool[prev].next = dst
                    }
                    id = dst;
                }
                prev = id as usize;
                id = self.pool[prev].next;
            }
        }
        let base = self.pool.as_mut_ptr() as usize;
        let chunk = core::mem::size_of::<Chunk>();
        let start = (base + (live as usize + 1) * chunk + 4095) & !4095;
        let end = (base + COUNT * chunk) & !4095;
        if start < end {
            super::sys(28, start, end - start, 4, 0);
        }
        self.next = live;
        self.free = 0;
        self.vacant = 0;
    }
    fn release(&mut self, r: usize) {
        let word = self.heads[r];
        let mut i = word as u16;
        self.heads[r] = 0;
        if word > 65535 {
            return;
        }
        while i != 0 {
            let block = &mut self.pool[i as usize];
            let next = block.next;
            block.next = self.free;
            self.free = i;
            self.vacant += 1;
            i = next
        }
    }
    pub fn clear(&mut self, r: usize) {
        self.mark(r);
        self.release(r);
        if self.current == r {
            self.line.fill(0);
            self.dirty = false
        }
    }
    fn save(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let r = self.current;
        self.release(r);
        let Some(last) = self.line.iter().rposition(|v| *v != 0) else {
            return;
        };
        // Keep up to three ordinary glyphs in the row index itself.
        if last < 3 {
            let mut v = 0u32;
            for &c in &self.line[..=last] {
                if c >> 8 != DEFAULT || c as u8 == 0 {
                    v = 0;
                    break;
                }
                v = v << 8 | c as u8 as u32;
            }
            if v != 0 {
                self.heads[r] = v | 0x1000000;
                return;
            }
        }
        let mut tail = 0;
        let mut offset = BLOCK;
        let mut write = |v: u8| {
            if offset == BLOCK {
                let id = if self.free == 0 {
                    let id = self.next + 1;
                    self.next += 1;
                    id
                } else {
                    self.vacant -= 1;
                    let id = self.free;
                    self.free = self.pool[id as usize].next;
                    id
                };
                self.pool[id as usize].next = 0;
                if tail == 0 {
                    self.heads[r] = id as u32
                } else {
                    self.pool[tail].next = id
                }
                tail = id as usize;
                offset = 0
            }
            self.pool[tail].bytes[offset] = v;
            offset += 1;
        };
        let mut i = 0;
        let mut previous = DEFAULT;
        while i <= last {
            let start = i;
            let style = self.line[i] >> 8;
            // A run has one style. Separate long character repetitions.
            let repeat = i + 3 <= last && self.line[i..i + 4].iter().all(|v| *v == self.line[i]);
            while i <= last && self.line[i] >> 8 == style {
                if repeat {
                    if self.line[i] != self.line[start] {
                        break;
                    }
                } else if i > start
                    && i + 3 <= last
                    && self.line[i..i + 4].iter().all(|v| *v == self.line[i])
                {
                    break;
                }
                i += 1;
            }
            write((i - start) as u8);
            // Slots never change while encoded rows can reference them.
            // Tags 18..24 carry one changed byte relative to the preceding run.
            let diff = style ^ previous;
            let shift = diff.trailing_zeros() & 56;
            let slot = if style == DEFAULT {
                0
            } else if style == 0 {
                1
            } else if diff != 0 && diff >> shift <= 255 {
                18 + (shift / 8) as u8
            } else if let Some(j) = self.styles.iter().position(|v| *v == style || *v == 0) {
                self.styles[j] = style;
                j as u8 + 2
            } else {
                127
            };
            write(slot | if repeat { 128 } else { 0 });
            previous = style;
            if (18..=24).contains(&slot) {
                write((diff >> shift) as u8)
            }
            if slot == 127 {
                for b in &style.to_le_bytes()[..7] {
                    write(*b)
                }
            }
            for v in &self.line[start..if repeat { start + 1 } else { i }] {
                write(*v as u8)
            }
        }
        if last + 1 < W && offset < BLOCK {
            self.pool[tail].bytes[offset] = 0
        }
    }
    pub fn read(&mut self, r: usize) -> &Line {
        if r != self.current {
            self.save();
            self.current = r;
            self.line.fill(0);
            let word = self.heads[r];
            if word > 65535 {
                let mut i = 0;
                for shift in [16, 8, 0] {
                    let c = (word >> shift) as u8;
                    if c != 0 {
                        self.line[i] = DEFAULT << 8 | c as u64;
                        i += 1
                    }
                }
                return &self.line;
            }
            let mut id = word as u16;
            let mut pos = 0;
            let mut byte = || {
                if id == 0 {
                    return 0;
                }
                let block = &self.pool[id as usize];
                let b = block.bytes[pos];
                pos += 1;
                if pos == BLOCK {
                    pos = 0;
                    id = block.next
                }
                b
            };
            let mut i = 0;
            let mut previous = DEFAULT;
            while i < W {
                let len = byte() as usize;
                if len == 0 {
                    break;
                }
                let tag = byte();
                let style = match tag & 127 {
                    0 => DEFAULT,
                    1 => 0,
                    k @ 18..=24 => previous ^ ((byte() as u64) << ((k - 18) * 8)),
                    127 => {
                        let mut s = [0; 8];
                        for b in &mut s[..7] {
                            *b = byte()
                        }
                        u64::from_le_bytes(s)
                    }
                    k => self.styles[k as usize - 2],
                } << 8;
                previous = style >> 8;
                let cells = &mut self.line[i..i + len];
                if tag >= 128 {
                    cells.fill(style | byte() as u64)
                } else {
                    for v in cells {
                        *v = style | byte() as u64
                    }
                }
                i += len
            }
        }
        &self.line
    }
    pub fn edit(&mut self, r: usize) -> &mut Line {
        self.read(r);
        self.mark(r);
        self.dirty = true;
        &mut self.line
    }
    pub fn swap(&mut self, r: usize, s: usize) {
        self.mark(r);
        self.mark(s);
        self.heads.swap(r, s);
        if self.current == r {
            self.current = s
        } else if self.current == s {
            self.current = r
        }
    }
}
