use super::*;
pub struct X {
    clip: u32,
    utf8: u32,
    targets: u32,
    pending: bool,
    fd: usize,
    win: u32,
    depth: u8,
    quit: u32,
    buf: [u8; 512],
    n: usize,
    keys: [u16; 512],
}
fn word(x: i32, y: i32) -> u32 {
    x as u16 as u32 | ((y as u32) << 16)
}
fn get(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
impl X {
    fn flush(&mut self) {
        send(self.fd, &self.buf[..self.n]);
        self.n = 0
    }
    fn req(&mut self, op: u8, arg: u8, data: &[u32], extra: &[u8]) {
        let len = 1 + data.len() + extra.len().div_ceil(4);
        if self.n + 4 * len > self.buf.len() {
            self.flush()
        }
        let b = &mut self.buf[self.n..self.n + 4 * len];
        b.fill(0);
        self.n += 4 * len;
        b[..4].copy_from_slice(&[op, arg, len as u8, (len >> 8) as u8]);
        // X11 uses the host's little-endian u32 representation on x86-64.
        unsafe {
            core::ptr::copy_nonoverlapping(
                data.as_ptr().cast::<u8>(),
                b.as_mut_ptr().add(4),
                data.len() * 4,
            );
        }
        let i = 4 + data.len() * 4;
        b[i..i + extra.len()].copy_from_slice(extra)
    }
    fn read(&mut self, mut b: &mut [u8]) {
        self.flush();
        while !b.is_empty() {
            let n = sys(0, self.fd, b.as_mut_ptr() as _, b.len(), 0);
            if n == 0 || n > b.len() {
                exit(1)
            }
            b = &mut b[n..]
        }
    }
    fn skip(&mut self, mut n: usize) {
        while n > 0 {
            let k = n.min(256);
            self.read(&mut [0; 256][..k]);
            n -= k
        }
    }
    #[link_section = ".startup"]
    fn atom(&mut self, s: &[u8]) -> u32 {
        self.req(16, 0, &[s.len() as _], s);
        let mut b = [0; 32];
        self.read(&mut b);
        get(&b, 8)
    }
    pub fn open(display: &[u8], auth: &[u8]) -> &'static mut Self {
        let Some(d) = display.strip_prefix(b":") else {
            fail(b"Erro X11\n")
        };
        let d = d.split(|b| *b == 46).next().unwrap();
        if d.is_empty() || !d.iter().all(u8::is_ascii_digit) {
            exit(1)
        }
        let fd = sys(41, 1, 524289, 0, 0);
        let mut path = txt(b"\x01\0/tmp/.X11-unix/X");
        path.add(d);
        if sys(42, fd, path.0.as_ptr() as _, path.1 + 1, 0) != 0 {
            fail(b"Erro X11\n")
        }
        static mut STATE: X = X {
            clip: 0,
            utf8: 0,
            targets: 0,
            pending: false,
            fd: 0,
            win: 0,
            depth: 0,
            quit: 0,
            buf: [0; 512],
            n: 0,
            keys: [0; 512],
        };
        let x = unsafe { &mut *(&raw mut STATE) };
        x.fd = fd;
        // The screen is unused until X11 initialization finishes. Reuse its zeroed row index.
        let buf =
            unsafe { core::slice::from_raw_parts_mut((&raw mut super::SCREEN).cast::<u8>(), 2048) };
        let mut s = load(auth, buf);
        let mut cookie = &[][..];
        while s.len() >= 2 {
            s = &s[2..];
            let mut field = || {
                if s.len() < 2 {
                    return &[][..];
                }
                let n = u16::from_be_bytes([s[0], s[1]]) as usize;
                let f = s.get(2..2 + n).unwrap_or_default();
                s = s.get(2 + n..).unwrap_or_default();
                f
            };
            field();
            let num = field();
            let name = field();
            let key = field();
            if num == d && name == b"MIT-MAGIC-COOKIE-1" && key.len() == 16 {
                cookie = key;
                break;
            }
        }
        let mut hello = [0; 48];
        hello[0] = 108;
        hello[2] = 11;
        let n = if cookie.is_empty() {
            12
        } else {
            hello[6] = 18;
            hello[8] = 16;
            hello[12..30].copy_from_slice(b"MIT-MAGIC-COOKIE-1");
            hello[32..].copy_from_slice(cookie);
            48
        };
        send(fd, &hello[..n]);
        let mut b = [0; 40];
        x.read(&mut b[..8]);
        if b[0] != 1 {
            fail(b"Erro X11\n")
        }
        let left = u16at(&b, 6) as usize * 4;
        x.read(&mut b[..32]);
        let w = get(&b, 4);
        x.win = w;
        let skip = (u16at(&b, 16) as usize + 3) & !3;
        let skip = skip + b[21] as usize * 8;
        x.skip(skip);
        x.read(&mut b);
        x.depth = b[38];
        let root = get(&b, 0);
        x.skip(left - 72 - skip);
        x.clip = x.atom(b"CLIPBOARD");
        x.utf8 = x.atom(b"UTF8_STRING");
        x.targets = x.atom(b"TARGETS");
        let protocols = x.atom(b"WM_PROTOCOLS");
        x.quit = x.atom(b"WM_DELETE_WINDOW");
        buf.fill(0);
        x.req(101, 0, &[8 + 248 * 256], &[]);
        x.read(&mut b[..32]);
        let stride = b[1] as usize * 4;
        if b[0] != 1 || stride < 4 || stride > 1024 {
            exit(1)
        }
        for i in 8..256 {
            x.read(&mut buf[..stride]);
            x.keys[i] = u16::try_from(get(&buf, 0)).unwrap_or(0);
            x.keys[i + 256] = if stride >= 8 && get(&buf, 4) != 0 {
                u16::try_from(get(&buf, 4)).unwrap_or(0)
            } else {
                x.keys[i]
            }
        }
        buf.fill(0);
        x.req(
            1,
            0,
            &[
                w,
                root,
                0,
                word(916, 496),
                65536,
                0,
                2050,
                BG,
                1 | 4 | 8 | 256 | 32768 | 131072,
            ],
            &[],
        );
        let title = b"NitroTerm Ultra Lite";
        x.req(18, 0, &[w, 39, 31, 8, title.len() as _], title);
        x.req(18, 0, &[w, protocols, 4, 32, 1, x.quit], &[]);
        x.req(45, 0, &[w + 1, 4], b"9x15");
        x.req(45, 0, &[w + 2, 8], b"9x15bold");
        x.req(55, 0, &[w + 3, w, 65536, 0], &[]);
        x.req(8, 0, &[w], &[]);
        x
    }
    pub fn begin(&mut self, w: i32, h: i32, replace: bool) {
        if replace {
            self.req(54, 0, &[self.win + 4], &[])
        }
        self.req(53, self.depth, &[self.win + 4, self.win, word(w, h)], &[])
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, k: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let a = self.win;
        self.req(56, 0, &[a + 3, 4, k], &[]);
        self.req(70, 0, &[a + 4, a + 3, word(x, y), word(w, h)], &[])
    }
    pub fn label(&mut self, x: i32, y: i32, z: i32, k: u32, s: &[u8]) {
        let a = self.win;
        self.req(56, 0, &[a + 3, 16388, k, a + 1 + (z >= 16) as u32], &[]);
        let mut b = [0; 162];
        b[0] = s.len() as u8;
        b[2..2 + s.len()].copy_from_slice(s);
        self.req(74, 0, &[a + 4, a + 3, word(x, y)], &b[..2 + s.len()])
    }
    pub fn key(&self, e: &[u8]) -> u32 {
        self.keys[e[1] as usize + 256 * (e[28] as usize & 1)] as u32
    }
    pub fn finish(&mut self, w: i32, top: i32, bottom: i32, pty: usize) -> Option<[u8; 32]> {
        let a = self.win;
        if top < bottom {
            self.req(
                62,
                0,
                &[
                    a + 4,
                    a,
                    a + 3,
                    word(0, top),
                    word(0, top),
                    word(w, bottom - top),
                ],
                &[],
            );
        }

        self.flush();
        self.wait(pty)
    }
    pub fn wait(&mut self, pty: usize) -> Option<[u8; 32]> {
        loop {
            let mut f = [self.fd as u32, 1, pty as u32, 1];
            sys(7, f.as_mut_ptr() as _, 2, usize::MAX, 0);
            if f[1] >> 16 == 0 {
                return None;
            }
            let mut e = [0; 32];
            self.read(&mut e);
            if matches!(e[0], 12 | 22) {
                batch::damage(
                    self.fd,
                    &mut e,
                    if adaptive::pressure() != 0 { 512 } else { 192 },
                );
            }
            match e[0] {
                0 => fail(b"Erro X11\n"),
                161 if get(&e, 12) == self.quit => exit(0),
                1 | 2 | 4 | 5 | 6 | 12 | 22 | 30 | 159 => return Some(e),
                _ => (),
            }
        }
    }
}
impl X {
    pub fn copy(&mut self) {
        self.req(22, 0, &[self.win, self.clip, 0], &[])
    }
    pub fn paste(&mut self) {
        if !self.pending {
            self.req(24, 0, &[self.win, self.clip, self.utf8, self.clip, 0], &[]);
            self.pending = true
        }
    }
    #[inline(never)]
    pub fn selection(&mut self, e: &[u8], data: &[u8], fd: usize, bracket: bool) {
        match e[0] {
            30 => {
                let w = get(e, 12);
                let target = get(e, 20);
                let mut prop = get(e, 24);
                if prop == 0 {
                    prop = target
                }
                if get(e, 16) != self.clip {
                    prop = 0
                } else if target == self.targets {
                    self.req(18, 0, &[w, prop, 4, 32, 2, self.targets, self.utf8], &[])
                } else if target == self.utf8 {
                    for (i, s) in data.chunks(480).enumerate() {
                        self.req(
                            18,
                            if i == 0 { 0 } else { 2 },
                            &[w, prop, target, 8, s.len() as _],
                            s,
                        )
                    }
                } else {
                    prop = 0
                }
                self.req(
                    25,
                    0,
                    &[w, 0, 31, get(e, 4), w, self.clip, target, prop, 0, 0],
                    &[],
                )
            }
            159 if self.pending => {
                if get(e, 20) == self.clip {
                    self.req(20, 1, &[self.win, self.clip, self.utf8, 0, 2048], &[])
                } else {
                    self.pending = false
                }
            }
            1 => {
                let n = get(e, 4) as usize * 4;
                if n > 8192 {
                    self.skip(n);
                    self.pending = false;
                    return;
                }
                let mut buf = [0; 256];
                let len = get(e, 16) as usize;
                if self.pending
                    && len <= n
                    && get(e, 8) == self.utf8
                    && get(e, 12) == 0
                    && e[1] == 8
                {
                    if bracket {
                        send(fd, b"\x1b[200~")
                    }
                    let mut pos = 0;
                    while pos < n {
                        let count = (n - pos).min(buf.len());
                        self.read(&mut buf[..count]);
                        let mut k = 0;
                        for i in 0..count.min(len.saturating_sub(pos)) {
                            let b = buf[i];
                            if b >= 32 && b != 127 {
                                buf[k] = b;
                                k += 1
                            } else if matches!(b, 9 | 10 | 13) {
                                buf[k] = 32;
                                k += 1
                            }
                        }
                        send(fd, &buf[..k]);
                        pos += count;
                    }
                    if bracket {
                        send(fd, b"\x1b[201~")
                    }
                } else {
                    self.skip(n)
                }
                self.pending = false
            }
            _ => (),
        }
    }
}
