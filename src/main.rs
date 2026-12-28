#![no_std]
#![no_main]
mod adaptive;
mod batch;
use core::arch::{asm, global_asm};
global_asm!(".global _start", "_start:", "mov rdi,rsp", "call start");
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    exit(2)
}
fn sys(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    unsafe {
        let r;
        asm!("syscall",inlateout("rax") n=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,lateout("rcx")_,lateout("r11")_,options(nostack));
        r
    }
}
fn exit(n: usize) -> ! {
    sys(60, n, 0, 0, 0);
    loop {}
}
#[no_mangle]
unsafe extern "C" fn memcpy(p: usize, q: usize, n: usize) -> usize {
    asm!("rep movsb",inout("rdi")p=>_,inout("rsi")q=>_,inout("rcx")n=>_);
    p
}
#[no_mangle]
unsafe extern "C" fn memset(p: usize, q: usize, n: usize) -> usize {
    asm!("rep stosb",inout("rdi")p=>_,in("rax")q,inout("rcx")n=>_);
    p
}
#[no_mangle]
unsafe extern "C" fn memmove(p: usize, q: usize, n: usize) -> usize {
    if p <= q || n == 0 {
        memcpy(p, q, n)
    } else {
        asm!("std","rep movsb","cld",inout("rdi")p+n-1=>_,inout("rsi")q+n-1=>_,inout("rcx")n=>_);
        p
    }
}
fn send(fd: usize, mut s: &[u8]) {
    while !s.is_empty() {
        let n = sys(1, fd, s.as_ptr() as _, s.len(), 0);
        if n == 0 || n > s.len() {
            exit(1)
        }
        s = &s[n..]
    }
}
fn fail(s: &[u8]) -> ! {
    send(2, s);
    exit(1)
}
fn close(fd: usize) {
    sys(3, fd, 0, 0, 0);
}
fn open(s: &[u8]) -> usize {
    sys(2, s.as_ptr() as _, 0, 0, 0)
}
fn load<'a>(s: &[u8], buf: &'a mut [u8]) -> &'a [u8] {
    let fd = open(s);
    let n = sys(0, fd, buf.as_mut_ptr() as _, buf.len(), 0);
    close(fd);
    buf.get(..n).unwrap_or_default()
}
struct Text([u8; 160], usize);
fn txt(s: &[u8]) -> Text {
    let mut t = Text([0; 160], 0);
    t.add(s);
    t
}
impl Text {
    fn add(&mut self, s: &[u8]) -> &mut Self {
        let n = s.len().min(160 - self.1);
        self.0[self.1..self.1 + n].copy_from_slice(&s[..n]);
        self.1 += n;
        self
    }
    fn num(&mut self, mut v: usize) -> &mut Self {
        let mut b = [0; 20];
        let mut i = 20;
        loop {
            i -= 1;
            b[i] = 48 + (v % 10) as u8;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        self.add(&b[i..])
    }
    fn s(&self) -> &[u8] {
        &self.0[..self.1]
    }
}
fn u16at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
mod x;
const FG: u32 = 0xe9eff8;
const GREEN: u32 = 0x56e5bc;
const BLUE: u32 = 0x86acff;
const BG: u32 = 0x101724;
unsafe fn arg<'a>(p: *const u8) -> &'a [u8] {
    let mut n = 0;
    while p.add(n).read_volatile() != 0 {
        n += 1
    }
    core::slice::from_raw_parts(p, n)
}
#[no_mangle]
unsafe fn start(stack: *const usize) -> ! {
    let (x, fd) = init(stack);
    // No startup routine is needed after the PTY and child have been created.
    extern "C" {
        static boot_begin: u8;
        static boot_end: u8;
    }
    let base = &raw const boot_begin as usize;
    sys(28, base, (&raw const boot_end as usize) - base, 4, 0);
    run(x, fd, stack)
}
#[inline(never)]
#[link_section = ".startup"]
unsafe fn init(stack: *const usize) -> (&'static mut x::X, usize) {
    let mut env = stack.add(*stack + 2);
    let (mut display, mut auth, mut home) = (&[][..], &[][..], &[][..]);
    while *env != 0 {
        let s = arg(*env as _);
        if let Some(v) = s.strip_prefix(b"DISPLAY=") {
            display = v
        }
        if let Some(v) = s.strip_prefix(b"XAUTHORITY=") {
            auth = v
        }
        if let Some(v) = s.strip_prefix(b"HOME=") {
            home = v
        }
        env = env.add(1)
    }
    let mut file = txt(if auth.is_empty() { home } else { auth });
    if auth.is_empty() {
        file.add(b"/.Xauthority");
    }
    file.0[159] = 0;
    let x = x::X::open(display, &file.0);
    (x, open_tab(stack))
}
unsafe fn open_tab(stack: *const usize) -> usize {
    let fd = sys(2, c"/dev/ptmx".as_ptr() as _, 258 | 0x80000, 0, 0);
    if fd > i32::MAX as usize || sys(16, fd, 0x40045431, &0u32 as *const _ as _, 0) != 0 {
        fail(b"PTY indisponivel\n")
    }
    let slave = sys(16, fd, 0x5441, 258, 0);
    if slave > i32::MAX as usize {
        fail(b"PTY indisponivel\n")
    }
    size(fd, 100, 30);
    let pid = sys(57, 0, 0, 0, 0);
    if pid == usize::MAX || pid > i32::MAX as usize {
        exit(1)
    }
    if pid == 0 {
        child(stack, fd, slave)
    }
    close(slave);
    fd
}
#[inline(never)]
#[link_section = ".startup"]
unsafe fn child(stack: *const usize, fd: usize, slave: usize) -> ! {
    close(fd);
    if sys(112, 0, 0, 0, 0) > i32::MAX as usize || sys(16, slave, 0x540e, 0, 0) != 0 {
        exit(1)
    }
    for i in 0..3 {
        if sys(33, slave, i, 0, 0) != i {
            exit(1)
        }
    }
    if slave > 2 {
        close(slave)
    }
    let mut p = stack.add(*stack + 2);
    let mut shell = c"/bin/sh".as_ptr() as usize;
    let mut storage = core::mem::MaybeUninit::<[usize; 1024]>::uninit();
    let vars = storage.as_mut_ptr().cast::<usize>();
    let mut n = 0;
    while *p != 0 {
        let s = arg(*p as _);
        if s.starts_with(b"SHELL=/") {
            shell = *p + 6
        }
        if !s.starts_with(b"TERM=")
            && !s.starts_with(b"COLORTERM=")
            && !s.starts_with(b"LINES=")
            && !s.starts_with(b"COLUMNS=")
        {
            if n >= 1020 {
                exit(1)
            }
            vars.add(n).write(*p);
            n += 1
        }
        p = p.add(1)
    }
    *vars.add(n) = c"TERM=xterm-256color".as_ptr() as _;
    *vars.add(n + 1) = c"COLORTERM=truecolor".as_ptr() as _;
    vars.add(n + 2).write(0);
    sys(59, shell, [shell, 0].as_ptr() as _, vars as _, 0);
    fail(b"Falha ao iniciar shell\r\n")
}
fn size(fd: usize, w: usize, h: usize) {
    sys(16, fd, 0x5414, [h as u16, w as u16, 0, 0].as_ptr() as _, 0);
}
#[no_mangle]
unsafe extern "C" fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    for i in 0..n {
        let d = a.add(i).read_volatile() as i32 - b.add(i).read_volatile() as i32;
        if d != 0 {
            return d;
        }
    }
    0
}
global_asm!(".global bcmp", "bcmp=memcmp");
const W: usize = 160;
const N: usize = 512;
type Line = [u64; W];
mod grid;
use grid::Grid;
const TABS: usize = 8;
#[repr(align(4096))]
struct Page(Grid);
static mut SCREEN: [Page; TABS] = [const { Page(Grid::new()) }; TABS];
fn monitor(ep: usize, fd: usize, index: usize) {
    let event = [1u32, index as u32, 0];
    if sys(233, ep, 1, fd, event.as_ptr() as _) != 0 {
        fail(b"epoll_ctl\n")
    }
}
fn blank() -> Term {
    Term {
        w: 100,
        h: 30,
        end: 30,
        fg: FG,
        bg: BG,
        ..Default::default()
    }
}

const PAL: [u32; 16] = [
    0x222938, 0xff707d, GREEN, 0xfad67a, BLUE, 0xd79cf7, 0x63d6ef, 0xd5dbe9, 0x808da8, 0xff95a0,
    0x95f8c7, 0xffe698, 0xaac6ff, 0xedbaff, 0x9aecff, 0xffffff,
];
fn color(n: usize) -> u32 {
    match n {
        0..16 => PAL[n],
        16..232 => {
            let v = n - 16;
            let c = |i: usize| [0u32, 95, 135, 175, 215, 255][i % 6];
            c(v / 36) << 16 | c(v / 6) << 8 | c(v)
        }
        _ => 0x10101 * (8 + 10 * (n.min(255) - 232) as u32),
    }
}
#[derive(Default)]
struct Term {
    w: usize,
    h: usize,
    x: usize,
    y: usize,
    base: usize,
    history: usize,
    view: usize,
    fg: u32,
    bg: u32,
    reverse: bool,
    bold: bool,
    mode: u8,
    params: [usize; 24],
    idx: usize,
    private: bool,
    utf: u8,
    code: u32,
    hidden: bool,
    alt: bool,
    saved: (usize, usize),
    primary: (usize, usize),
    top: usize,
    end: usize,
    app: bool,
    bracket: bool,
}
impl Term {
    #[inline(never)]
    fn row(&self, y: usize) -> usize {
        if self.alt {
            N + y
        } else {
            (self.base + y) % N
        }
    }
    fn cell(&self, b: u8) -> u64 {
        let (f, g) = if self.reverse {
            (self.bg, self.fg)
        } else {
            (self.fg, self.bg)
        };
        b as u64 | ((f as u64) << 8) | ((g as u64) << 32) | ((self.bold as u64) << 56)
    }
    #[inline(never)]
    fn scroll(&mut self, a: &mut Grid, down: bool) {
        if !down && !self.alt && self.top == 0 && self.end == self.h {
            if self.history == N - 100 {
                a.clear((self.base + 100) % N)
            }
            self.base = (self.base + 1) % N;
            self.history = (self.history + 1).min(N - 100)
        } else {
            for k in 1..self.end - self.top {
                let y = if down { self.end - k } else { self.top + k };
                a.swap(self.row(y), self.row(y - 1));
            }
        }
        a.clear(self.row(if down { self.top } else { self.end - 1 }))
    }
    fn lf(&mut self, a: &mut Grid) {
        if self.y + 1 == self.end {
            self.scroll(a, false)
        } else {
            self.y = (self.y + 1).min(self.h - 1)
        }
    }
    fn put(&mut self, a: &mut Grid, b: u8) {
        if self.x >= self.w {
            self.x = 0;
            self.lf(a)
        }
        a.edit(self.row(self.y))[self.x] = self.cell(b);
        self.x += 1
    }
    fn sgr(&mut self) {
        let p = self.params;
        let mut i = 0;
        while i <= self.idx {
            let n = p[i];
            match n {
                0 => {
                    self.fg = FG;
                    self.bg = BG;
                    self.reverse = false;
                    self.bold = false
                }
                1 => self.bold = true,
                22 => self.bold = false,
                7 => self.reverse = true,
                27 => self.reverse = false,
                30..=37 => self.fg = color(n - 30),
                40..=47 => self.bg = color(n - 40),
                90..=97 => self.fg = color(n - 82),
                100..=107 => self.bg = color(n - 92),
                39 => self.fg = FG,
                49 => self.bg = BG,
                38 | 48 if i < self.idx => {
                    let c = if p[i + 1] == 5 && i + 2 <= self.idx {
                        i += 2;
                        color(p[i])
                    } else if p[i + 1] == 2 && i + 4 <= self.idx {
                        i += 4;
                        ((p[i - 2].min(255) << 16) | (p[i - 1].min(255) << 8) | p[i].min(255))
                            as u32
                    } else {
                        break;
                    };
                    if n == 38 {
                        self.fg = c
                    } else {
                        self.bg = c
                    }
                }
                _ => (),
            }
            i += 1
        }
    }
    fn csi(&mut self, a: &mut Grid, b: u8, fd: usize) {
        let p = self.params[0];
        let n = p.max(1);
        let x = self.x.min(self.w - 1);
        let r = self.row(self.y);
        let blank = self.cell(32);
        match b {
            b'm' => self.sgr(),
            b'A' => self.y = self.y.saturating_sub(n),
            b'B' => self.y += n,
            b'C' => self.x += n,
            b'D' => self.x = self.x.saturating_sub(n),
            b'G' | b'`' => self.x = n - 1,
            b'd' => self.y = n - 1,
            b'H' | b'f' => {
                self.y = n - 1;
                self.x = self.params[1].saturating_sub(1)
            }
            b'K' => match p {
                0 => a.edit(r)[x..].fill(blank),
                1 => a.edit(r)[..=x].fill(blank),
                _ => a.edit(r).fill(blank),
            },
            b'J' => {
                if p == 3 {
                    for i in 1..=self.history {
                        a.clear((self.base + N - i) % N)
                    }
                    self.history = 0;
                    self.view = 0
                } else {
                    for y in 0..self.h {
                        let l = a.edit(self.row(y));
                        if p == 2 || p == 0 && y > self.y || p == 1 && y < self.y {
                            l.fill(0)
                        } else if y == self.y {
                            if p == 0 {
                                l[x..].fill(blank)
                            } else {
                                l[..=x].fill(blank)
                            }
                        }
                    }
                }
            }
            b'P' | b'@' | b'X' => {
                let l = a.edit(r);
                let k = n.min(self.w - x);
                if b == b'P' {
                    l.copy_within(x + k..self.w, x);
                    l[self.w - k..].fill(blank)
                } else {
                    if b == b'@' {
                        l.copy_within(x..self.w - k, x + k)
                    }
                    l[x..x + k].fill(blank)
                }
            }
            b'r' => {
                let end = if self.params[1] == 0 {
                    self.h
                } else {
                    self.params[1]
                };
                if n <= end && end <= self.h {
                    self.top = n - 1;
                    self.end = end;
                    self.x = 0;
                    self.y = 0
                }
            }
            b'L' | b'M' | b'S' | b'T' => {
                let old = self.top;
                if matches!(b, b'L' | b'M') {
                    self.top = self.y
                }
                if self.top < self.end {
                    for _ in 0..n.min(self.h) {
                        self.scroll(a, matches!(b, b'L' | b'T'))
                    }
                }
                self.top = old
            }
            b'h' | b'l' if self.private => {
                let on = b == b'h';
                match p {
                    1 => self.app = on,
                    25 => self.hidden = !on,
                    2004 => self.bracket = on,
                    1049 | 47 | 1047 if self.alt != on => {
                        self.alt = on;
                        self.view = 0;
                        self.top = 0;
                        self.end = self.h;
                        if on {
                            self.primary = (self.x, self.y);
                            self.x = 0;
                            self.y = 0;
                            for r in N..N + self.h {
                                a.clear(r)
                            }
                        } else {
                            (self.x, self.y) = self.primary
                        }
                    }
                    _ => (),
                }
            }
            b'n' if p == 6 => send(
                fd,
                txt(b"\x1b[")
                    .num(self.y + 1)
                    .add(b";")
                    .num(x + 1)
                    .add(b"R")
                    .s(),
            ),
            b'c' => send(fd, b"\x1b[?1;2c"),
            b's' => self.saved = (self.x, self.y),
            b'u' => (self.x, self.y) = self.saved,
            _ => (),
        }
        self.y = self.y.min(self.h - 1);
        self.x = self.x.min(if b == b'm' { self.w } else { self.w - 1 })
    }
    fn feed(&mut self, a: &mut Grid, b: u8, fd: usize) {
        match self.mode {
            1 => {
                self.mode = 0;
                match b {
                    b'[' => {
                        self.mode = 2;
                        self.params.fill(0);
                        self.idx = 0;
                        self.private = false
                    }
                    b']' | b'P' | b'_' | b'^' => self.mode = 3,
                    b'(' | b')' => self.mode = 5,
                    b'7' => self.saved = (self.x, self.y),
                    b'8' => self.csi(a, b'u', fd),
                    b'M' => {
                        if self.y == self.top {
                            self.scroll(a, true)
                        } else {
                            self.y = self.y.saturating_sub(1)
                        }
                    }
                    b'D' => self.lf(a),
                    _ => (),
                }
            }
            2 => match b {
                48..=57 => {
                    let n = &mut self.params[self.idx];
                    *n = (*n * 10 + (b - 48) as usize).min(65535)
                }
                59 | 58 => self.idx = (self.idx + 1).min(23),
                63 => self.private = true,
                64..=126 => {
                    self.mode = 0;
                    self.csi(a, b, fd)
                }
                27 => self.mode = 1,
                _ => (),
            },
            3 => {
                if b == 7 {
                    self.mode = 0
                } else if b == 27 {
                    self.mode = 4
                }
            }
            4 => self.mode = if b == 92 { 0 } else { 3 },
            5 => self.mode = 0,
            _ => {
                if self.utf > 0 && b & 192 == 128 {
                    self.code = self.code * 64 + (b & 63) as u32;
                    self.utf -= 1;
                    if self.utf == 0 {
                        self.put(
                            a,
                            match self.code {
                                32..=255 => self.code as u8,
                                0x2500 => 45,
                                0x2502 => 124,
                                0x250c..=0x257f => 43,
                                _ => 63,
                            },
                        )
                    }
                    return;
                }
                self.utf = 0;
                match b {
                    27 => self.mode = 1,
                    13 => self.x = 0,
                    10..=12 => self.lf(a),
                    8 => self.x = self.x.saturating_sub(1),
                    9 => self.x = ((self.x / 8 + 1) * 8).min(self.w - 1),
                    32..=126 => self.put(a, b),
                    194..=244 => {
                        self.utf = if b < 224 {
                            1
                        } else if b < 240 {
                            2
                        } else {
                            3
                        };
                        self.code = (b & (63 >> self.utf)) as u32
                    }
                    _ => (),
                }
            }
        }
    }
}
static mut CLIP: [u8; 8192] = [0; 8192];
fn run(c: &mut x::X, first: usize, stack: *const usize) -> ! {
    let ep = sys(291, 0x80000, 0, 0, 0);
    monitor(ep, first, 0);
    let mut fds = [usize::MAX; TABS];
    fds[0] = first;
    let mut active = 0usize;
    let mut terms: [Term; TABS] = core::array::from_fn(|_| blank());
    let pages = unsafe { &mut *(&raw mut SCREEN) };

    let large = unsafe { &mut *(&raw mut CLIP) };
    let mut small = [0u8; 192];
    let mut clip: &mut [u8] = &mut small;
    let mut used = 0;
    let (mut w, mut h) = (916, 496);
    let mut selection: Option<(usize, usize)> = None;
    let mut previous = None;
    let mut old_cursor = 0;
    let mut dims = (0, 0);
    let mut restore = false;
    'render: loop {
        while sys(61, usize::MAX, 0, 1, 0) as isize > 0 {}
        let fd = fds[active];
        let a = &mut pages[active].0;
        let t = &mut terms[active];
        a.trim();
        let resize = dims != (w, h);
        if resize {
            c.begin(w, h, dims.0 != 0);
            dims = (w, h)
        }
        let state = (t.base, t.view, t.alt, selection);
        let full = resize || previous != Some(state);
        previous = Some(state);
        if full {
            c.rect(0, 0, w, h, BG)
        }

        let row = |y: usize| {
            if t.alt {
                N + y
            } else {
                (t.base + N + y - t.view) % N
            }
        };
        let selected =
            move |i: usize| selection.is_some_and(|(l, r)| l.min(r) <= i && i <= l.max(r));
        let (mut top, mut bottom) = if full || restore || t.view > 0 {
            (0, h)
        } else {
            (h, 0)
        };
        restore = false;
        for y in 0..t.h {
            let changed = a.take_change(row(y));
            if !full {
                if !changed && y != old_cursor && y != t.y {
                    continue;
                }
                let row_top = 8 + 16 * y as i32;
                top = top.min(row_top);
                bottom = bottom.max((row_top + 16).min(h));
                c.rect(0, row_top, w, 16, BG);
            }
            let line = a.read(row(y));
            let mut x = 0;
            while x < t.w {
                let v = line[x];
                let sel = selected(y * W + x);
                let start = x;
                let mut s = [32; W];
                while x < t.w && line[x] >> 8 == v >> 8 && selected(y * W + x) == sel {
                    s[x - start] = (line[x] as u8).max(32);
                    x += 1
                }
                let bg = if sel {
                    0x365579
                } else if v == 0 {
                    BG
                } else {
                    (v >> 32) as u32 & 0xffffff
                };
                let px = 8 + start as i32 * 9;
                let py = 8 + y as i32 * 16;
                if bg != BG {
                    c.rect(px, py, (x - start) as i32 * 9, 16, bg)
                }
                if v != 0 {
                    c.label(
                        px,
                        py + 12,
                        if v >> 56 != 0 { 16 } else { 13 },
                        (v >> 8) as u32 & 0xffffff,
                        &s[..x - start],
                    )
                }
            }
        }
        old_cursor = t.y;
        if t.view == 0 && !t.hidden {
            c.rect(
                8 + t.x.min(t.w - 1) as i32 * 9,
                22 + t.y as i32 * 16,
                9,
                2,
                GREEN,
            )
        }
        if t.view > 0 {
            c.rect(
                w - 4,
                (t.history - t.view) as i32 * (h - 24) / t.history.max(1) as i32,
                3,
                24,
                BLUE,
            )
        }
        if full {
            let mut offset = 8;
            for (i, &f) in fds.iter().enumerate() {
                if f == usize::MAX {
                    continue;
                }
                c.rect(offset, 1, 40, 4, if i == active { GREEN } else { BLUE });
                offset += 44;
            }
            c.rect(offset, 1, (w - offset).max(0), 4, BG);
        }
        let mut closed = None;
        let mut event = c.finish(w, top, bottom, ep);
        let e = loop {
            if let Some(e) = event {
                break e;
            }
            let mut info = [0u32; 3];
            if sys(232, ep, info.as_mut_ptr() as _, 1, 0) != 1 {
                event = c.wait(ep);
                continue;
            }
            let i = info[1] as usize;
            let mut buf = [0; 4096];
            let n = sys(0, fds[i], buf.as_mut_ptr() as _, buf.len(), 0);
            if n > 0 && n <= buf.len() {
                for &b in &buf[..n] {
                    terms[i].feed(&mut pages[i].0, b, fds[i]);
                }
                if i == active {
                    continue 'render;
                }
                // Background output changes its own grid only.
                pages[i].0.trim();
                event = c.wait(ep);
                continue;
            }
            closed = Some(i);
            break [0; 32];
        };
        let key = if e[0] == 2 { c.key(&e) } else { 0 };
        let mut switch = None;
        if e[28] & 4 != 0 && key != 0 {
            if e[28] & 1 != 0 && matches!(key, 84 | 116) {
                if let Some(i) = fds.iter().position(|&f| f == usize::MAX) {
                    fds[i] = unsafe { open_tab(stack) };
                    monitor(ep, fds[i], i);
                    switch = Some(i);
                } else {
                    continue;
                }
            } else if e[28] & 1 != 0 && matches!(key, 87 | 119) {
                closed = Some(active)
            } else if matches!(key, 0xff55 | 0xff56) {
                let delta = if key == 0xff55 { TABS - 1 } else { 1 };
                switch = (1..=TABS)
                    .map(|n| (active + delta * n) % TABS)
                    .find(|&i| fds[i] != usize::MAX);
            }
        }
        if e[0] == 4 && e[1] == 1 && u16at(&e, 26) < 8 {
            switch = fds
                .iter()
                .enumerate()
                .filter(|(_, f)| **f != usize::MAX)
                .nth(u16at(&e, 24).saturating_sub(8) as usize / 44)
                .map(|(i, _)| i);
        }
        if let Some(i) = closed {
            close(fds[i]);
            fds[i] = usize::MAX;
            terms[i] = blank();
            let base = &mut pages[i] as *mut Page as usize;
            sys(28, base, core::mem::size_of::<Page>(), 4, 0);
            switch = if active == i {
                fds.iter().position(|&f| f != usize::MAX)
            } else {
                Some(active)
            };
            if switch.is_none() {
                exit(0)
            }
        }
        if let Some(i) = switch {
            active = i;
            selection = None;
            previous = None;
            let t = &mut terms[i];
            let nw = ((w - 16) / 9).clamp(1, W as i32) as usize;
            let nh = ((h - 16) / 16).clamp(1, 100) as usize;
            if (t.w, t.h) != (nw, nh) {
                t.w = nw;
                t.h = nh;
                t.x = t.x.min(nw - 1);
                t.y = t.y.min(nh - 1);
                t.end = nh;
                t.top = 0;
                size(fds[i], nw, nh)
            }
            continue;
        }
        let t = &mut terms[active];
        let a = &mut pages[active].0;
        let (alternate, base, view) = (t.alt, t.base, t.view);
        let row = |y: usize| {
            if alternate {
                N + y
            } else {
                (base + N + y - view) % N
            }
        };
        let pos = || {
            let val = |i| u16at(&e, i) as i16 as i32;
            ((val(26) - 8).max(0) as usize / 16).min(t.h - 1) * W
                + ((val(24) - 8).max(0) as usize / 9).min(t.w - 1)
        };
        let mut copy = false;
        match e[0] {
            12 => restore = true,
            22 => {
                restore = true;
                w = u16at(&e, 20) as i32;
                h = u16at(&e, 22) as i32;
                let nw = ((w - 16) / 9).clamp(1, W as i32) as usize;
                let nh = ((h - 16) / 16).clamp(1, 100) as usize;
                if nw != t.w || nh != t.h {
                    while t.y >= nh {
                        t.top = 0;
                        t.end = t.h;
                        t.scroll(a, false);
                        t.y -= 1
                    }
                    t.h = nh;
                    t.w = nw;
                    t.x = t.x.min(nw - 1);
                    t.end = nh;
                    t.top = 0;
                    size(fd, nw, nh);
                    selection = None
                }
            }
            4 => match e[1] {
                1 => selection = Some((pos(), pos())),
                2 => c.paste(),
                4 if !t.alt => t.view = (t.view + 3).min(t.history),
                5 => t.view = t.view.saturating_sub(3),
                _ => (),
            },
            6 | 5 => {
                if let Some((l, _)) = selection {
                    selection = Some((l, pos()))
                }
            }
            2 => {
                let key = c.key(&e);
                let shift = e[28] & 1 != 0;
                let ctrl = e[28] & 4 != 0;
                if ctrl && shift && matches!(key, 67 | 99) {
                    copy = true
                } else if ctrl && shift && matches!(key, 86 | 118) {
                    c.paste()
                } else if shift && key == 0xff55 && !t.alt {
                    t.view = (t.view + t.h).min(t.history)
                } else if shift && key == 0xff56 {
                    t.view = t.view.saturating_sub(t.h)
                } else {
                    let mut b = [0; 8];
                    let s: &[u8] = match key {
                        0xff0d | 0xff8d => b"\r",
                        0xff08 => b"\x7f",
                        0xff1b => b"\x1b",
                        0xff09 => b"\t",
                        0xfe20 => b"\x1b[Z",
                        0xff51..=0xff54 => {
                            b[0] = 27;
                            b[1] = if t.app { 79 } else { 91 };
                            b[2] = b"DACB"[key as usize - 0xff51];
                            &b[..3]
                        }
                        0xff50 => b"\x1b[H",
                        0xff57 => b"\x1b[F",
                        0xffff => b"\x1b[3~",
                        0xff63 => b"\x1b[2~",
                        0xff55 => b"\x1b[5~",
                        0xff56 => b"\x1b[6~",
                        0xffc2..=0xffc9 => {
                            let n = [15u8, 17, 18, 19, 20, 21, 23, 24][(key - 0xffc2) as usize];
                            b[..5].copy_from_slice(&[27, 91, 48 + n / 10, 48 + n % 10, 126]);
                            &b[..5]
                        }
                        0xffbe..=0xffc1 => {
                            b[0] = 27;
                            b[1] = 79;
                            b[2] = 80 + (key - 0xffbe) as u8;
                            &b[..3]
                        }
                        32..=255 => {
                            let mut v = key as u8;
                            if e[28] & 2 != 0 && v.is_ascii_alphabetic() {
                                v ^= 32
                            }
                            if ctrl {
                                b[0] = v & 31;
                                &b[..1]
                            } else {
                                (v as char).encode_utf8(&mut b).as_bytes()
                            }
                        }
                        _ => continue,
                    };
                    t.view = 0;
                    selection = None;
                    if e[28] & 8 != 0 {
                        send(fd, b"\x1b")
                    }
                    send(fd, s)
                }
            }
            1 | 30 | 159 => c.selection(&e, &clip[..used], fd, t.bracket),
            _ => (),
        }
        if copy {
            if let Some((l, r)) = selection {
                let (lo, hi) = (l.min(r), l.max(r));
                clip = if (hi - lo + 1) * 2 + (hi / W - lo / W) <= small.len() {
                    &mut small
                } else {
                    large
                };
                used = 0;
                for y in lo / W..=hi / W {
                    if y > lo / W && used < clip.len() {
                        clip[used] = 10;
                        used += 1
                    }
                    let mut last = used;
                    for x in 0..t.w {
                        if selected(y * W + x) && used + 2 <= clip.len() {
                            let v = (a.read(row(y))[x] as u8).max(32);
                            used += (v as char).encode_utf8(&mut clip[used..]).len();
                            if v != 32 {
                                last = used
                            }
                        }
                    }
                    used = last
                }
                if used > 0 {
                    c.copy()
                }
            }
        }
    }
}
