use std::{
    ffi::{c_char, c_void, CStr, CString},
    os::unix::ffi::OsStrExt,
    ptr::{null, null_mut},
};
type Ptr = *mut c_void;
type Str = *const c_char;
struct App {
    window: Ptr,
    book: Ptr,
    dir: CString,
}
#[link(name = "libgtk-3.so.0", kind = "dylib", modifiers = "+verbatim")]
#[link(name = "libgdk-3.so.0", kind = "dylib", modifiers = "+verbatim")]
#[link(name = "libgobject-2.0.so.0", kind = "dylib", modifiers = "+verbatim")]
#[link(name = "libvte-2.91.so.0", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn gtk_init(a: Ptr, b: Ptr);
    fn gtk_window_new(t: i32) -> Ptr;
    fn gtk_window_set_title(w: Ptr, t: Str);
    fn gtk_window_set_default_size(w: Ptr, x: i32, y: i32);
    fn gtk_container_add(w: Ptr, c: Ptr);
    fn gtk_widget_show_all(w: Ptr);
    fn gtk_widget_grab_focus(w: Ptr);
    fn gtk_label_new(s: Str) -> Ptr;
    fn gtk_label_set_text(l: Ptr, t: Str);
    fn gtk_main();
    fn gtk_main_quit();
    fn gtk_notebook_new() -> Ptr;
    fn gtk_notebook_set_scrollable(b: Ptr, v: i32);
    fn gtk_notebook_append_page(b: Ptr, w: Ptr, l: Ptr) -> i32;
    fn gtk_notebook_set_tab_reorderable(b: Ptr, w: Ptr, v: i32);
    fn gtk_notebook_get_current_page(b: Ptr) -> i32;
    fn gtk_notebook_get_nth_page(b: Ptr, i: i32) -> Ptr;
    fn gtk_notebook_get_n_pages(b: Ptr) -> i32;
    fn gtk_notebook_page_num(b: Ptr, w: Ptr) -> i32;
    fn gtk_notebook_remove_page(b: Ptr, i: i32);
    fn gtk_notebook_set_current_page(b: Ptr, i: i32);
    fn g_signal_connect_data(w: Ptr, n: Str, f: *const (), d: Ptr, g: Ptr, flags: u32) -> usize;
    fn gdk_event_get_keyval(e: Ptr, key: *mut u32) -> i32;
    fn gdk_event_get_state(e: Ptr, state: *mut u32) -> i32;
    fn vte_terminal_new() -> Ptr;
    fn vte_terminal_set_scrollback_lines(t: Ptr, n: i64);
    fn vte_terminal_set_allow_hyperlink(t: Ptr, v: i32);
    fn vte_terminal_get_window_title(t: Ptr) -> Str;
    fn vte_terminal_copy_clipboard_format(t: Ptr, fmt: i32);
    fn vte_terminal_paste_clipboard(t: Ptr);
    fn vte_terminal_spawn_async(
        t: Ptr,
        pty: u32,
        dir: Str,
        argv: *const Str,
        env: *const Str,
        flags: u32,
        setup: Ptr,
        data: Ptr,
        destroy: Ptr,
        timeout: i32,
        cancel: Ptr,
        cb: unsafe extern "C" fn(Ptr, i32, Ptr, Ptr),
        user: Ptr,
    );
}
unsafe fn connect(w: Ptr, name: &CStr, cb: *const (), data: Ptr) {
    g_signal_connect_data(w, name.as_ptr(), cb, data, null_mut(), 0);
}
unsafe extern "C" fn close(t: Ptr, _: i32, data: Ptr) {
    let b = (*data.cast::<App>()).book;
    let i = gtk_notebook_page_num(b, t);
    if i >= 0 {
        gtk_notebook_remove_page(b, i)
    }
    if gtk_notebook_get_n_pages(b) == 0 {
        gtk_main_quit()
    }
}
unsafe extern "C" fn ready(t: Ptr, _: i32, error: Ptr, data: Ptr) {
    if !t.is_null() && !error.is_null() {
        eprintln!("Falha ao iniciar o comando");
        close(t, 0, data)
    }
}
unsafe extern "C" fn rename(t: Ptr, l: Ptr) {
    let title = vte_terminal_get_window_title(t);
    if !title.is_null() {
        let s = CStr::from_ptr(title)
            .to_string_lossy()
            .chars()
            .take(28)
            .collect::<String>();
        let label = CString::new(s).unwrap_or_default();
        gtk_label_set_text(l, label.as_ptr())
    }
}
// The notebook owns each terminal and its label. Signal handlers run on the GTK thread.
unsafe fn tab(data: Ptr, mut cmd: Vec<CString>) {
    let a = &*data.cast::<App>();
    if cmd.is_empty() {
        cmd.push(
            CString::new(
                std::env::var("SHELL")
                    .ok()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "/bin/sh".into()),
            )
            .unwrap(),
        )
    }
    let argv: Vec<_> = cmd.iter().map(|s| s.as_ptr()).chain([null()]).collect();
    let t = vte_terminal_new();
    vte_terminal_set_scrollback_lines(t, 3000);
    vte_terminal_set_allow_hyperlink(t, 1);
    let l = gtk_label_new(c"Terminal".as_ptr());
    let i = gtk_notebook_append_page(a.book, t, l);
    gtk_notebook_set_tab_reorderable(a.book, t, 1);
    connect(t, c"window-title-changed", rename as *const (), l);
    connect(t, c"child-exited", close as *const (), data);
    gtk_widget_show_all(a.window);
    gtk_notebook_set_current_page(a.book, i);
    gtk_widget_grab_focus(t);
    vte_terminal_spawn_async(
        t,
        0,
        a.dir.as_ptr(),
        argv.as_ptr(),
        null(),
        4,
        null_mut(),
        null_mut(),
        null_mut(),
        -1,
        null_mut(),
        ready,
        data,
    )
}
unsafe extern "C" fn keys(_: Ptr, event: Ptr, data: Ptr) -> i32 {
    let mut k = 0;
    let mut state = 0;
    gdk_event_get_keyval(event, &mut k);
    gdk_event_get_state(event, &mut state);
    if state & 4 == 0 {
        return 0;
    }
    let b = (*data.cast::<App>()).book;
    let i = gtk_notebook_get_current_page(b);
    let t = gtk_notebook_get_nth_page(b, i);
    if t.is_null() {
        return 0;
    }
    match k {
        0xff55 | 0xff56 => gtk_notebook_set_current_page(
            b,
            (i + if k == 0xff56 { 1 } else { -1 }).rem_euclid(gtk_notebook_get_n_pages(b)),
        ),
        _ if state & 1 == 0 => return 0,
        84 => tab(data, vec![]),
        67 => vte_terminal_copy_clipboard_format(t, 1),
        86 => vte_terminal_paste_clipboard(t),
        87 => close(t, 0, data),
        _ => return 0,
    }
    1
}
unsafe extern "C" fn quit(_: Ptr, _: Ptr) {
    gtk_main_quit()
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let mut dir = std::env::current_dir()?.into_os_string();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("-w" | "--workdir") => dir = args.next().ok_or("Diretório ausente")?,
            Some("-e" | "--execute") => break,
            _ => return Err("Use -w pasta -e comando argumentos".into()),
        }
    }
    let cmd = args
        .map(|s| CString::new(s.as_bytes()))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    std::env::remove_var("LD_LIBRARY_PATH");
    std::env::remove_var("GI_TYPELIB_PATH");
    unsafe {
        gtk_init(null_mut(), null_mut());
        let mut app = App {
            window: gtk_window_new(0),
            book: gtk_notebook_new(),
            dir: CString::new(dir.as_bytes())?,
        };
        let data = std::ptr::addr_of_mut!(app).cast();
        gtk_window_set_title(app.window, c"NitroTerm • Abas".as_ptr());
        gtk_window_set_default_size(app.window, 830, 510);
        gtk_notebook_set_scrollable(app.book, 1);
        gtk_container_add(app.window, app.book);
        connect(app.window, c"destroy", quit as *const (), data);
        connect(app.window, c"key-press-event", keys as *const (), data);
        tab(data, cmd);
        gtk_main()
    }
    Ok(())
}
