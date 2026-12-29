//! Isolate slow thumbnail providers from the file list. Never invoke the file verb.
use std::{
    io::Read,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::Win32::{Graphics::Gdi::*, UI::WindowsAndMessaging::*};

pub fn open(p: &Path) {
    if !p.to_string_lossy().starts_with(r"\\")
        && (crate::actions::is_pic(p)
            || matches!(
                p.extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_ascii_lowercase()
                    .as_str(),
                "ico" | "jxr" | "wdp"
            ))
        && p.symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.file_attributes() & 0x00441400 == 0)
    {
        if let Some(viewer) = crate::actions::tool("photoview") {
            if winrust_common::launch::executable_args(&viewer,&[&p.to_string_lossy(),"--dock-preview"])
            {
                return;
            }
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let _ = winrust_common::launch::executable_args(&exe,&["--dock-preview",&p.to_string_lossy()]);
    }
}

fn decode(bytes: &[u8]) -> String {
    if bytes.starts_with(&[255, 254]) {
        let units: Vec<_> = bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&units).replace('\0', " ");
    }
    if !bytes.contains(&0) && !bytes.iter().any(|&v| v < 8 || (14..32).contains(&v)) {
        if let Ok(text) = std::str::from_utf8(bytes).or_else(|e| {
            if e.error_len().is_none() {
                std::str::from_utf8(&bytes[..e.valid_up_to()])
            } else {
                Err(e)
            }
        }) {
            return text
                .trim_start_matches('\u{feff}')
                .replace("\r\n", "\n")
                .replace('\n', "\r\n");
        }
    }
    if bytes.starts_with(&[254, 255]) {
        return String::from_utf16_lossy(
            &bytes[2..]
                .chunks_exact(2)
                .map(|b| u16::from_be_bytes([b[0], b[1]]))
                .collect::<Vec<_>>(),
        );
    }
    if !bytes.contains(&0) && !bytes.iter().any(|&v| v < 8 || (14..32).contains(&v)) {
        let (text, _, bad) = encoding_rs::GBK.decode(bytes);
        if !bad {
            return text.into_owned();
        }
    }
    let hex: String = bytes
        .iter()
        .take(256)
        .enumerate()
        .map(|(i, b)| format!("{b:02X}{}", if i % 16 == 15 { "\r\n" } else { " " }))
        .collect();
    format!("二进制内容 · 前 {} 字节\n\n{}", bytes.len().min(256), hex)
}

mod docs;
mod page;
use page::VIEW;
use std::sync::mpsc;
use windows_sys::Win32::{Foundation::HWND, UI::Input::KeyboardAndMouse::*};
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
const READY: u32 = WM_APP + 12;
enum Content {
    Text(String),
    Pdf(page::Page),
}
#[link(name = "winmm")]
unsafe extern "system" {
    fn mciSendStringW(cmd: *const u16, ret: *mut u16, n: u32, callback: HWND) -> u32;
}
fn media(cmd: &str) -> bool {
    unsafe { mciSendStringW(w(cmd).as_ptr(), null_mut(), 0, null_mut()) == 0 }
}
thread_local! {static MEDIA:std::cell::Cell<bool>=const { std::cell::Cell::new(false) };}
unsafe extern "system" fn proc(h: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    unsafe {
        match msg {
            WM_CLOSE => {
                DestroyWindow(h);
                return 0;
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return 0;
            }
            WM_SIZE if wp != SIZE_MINIMIZED as usize => {
                let child = GetDlgItem(h, 101);
                let (x, y) = (lp as i32 & 65535, (lp as i32 >> 16) & 65535);
                if !child.is_null() {
                    MoveWindow(child, 0, 0, x, y, 1);
                }
                if MEDIA.get() {
                    media(&format!("put dockclip window at 0 0 {x} {y}"));
                }
                InvalidateRect(h, null_mut(), 0);
                return 0;
            }
            WM_ERASEBKGND => return 1,
            WM_PAINT if VIEW.with_borrow(|v| v.page.is_some()) => {
                page::draw(h);
                return 0;
            }
            WM_LBUTTONDOWN if VIEW.with_borrow(|v| v.page.is_some()) => {
                SetCapture(h);
                VIEW.with_borrow_mut(|v| v.drag = Some(point(lp)));
                return 0;
            }
            WM_MOUSEMOVE if wp & 1 != 0 => {
                VIEW.with_borrow_mut(|v| {
                    if let Some((a, b)) = v.drag {
                        let (x, y) = point(lp);
                        v.offset.0 += x - a;
                        v.offset.1 += y - b;
                        v.drag = Some((x, y));
                        InvalidateRect(h, null_mut(), 0);
                    }
                });
            }
            WM_LBUTTONUP => {
                ReleaseCapture();
                VIEW.with_borrow_mut(|v| v.drag = None);
            }
            _ => (),
        }
        DefWindowProcW(h, msg, wp, lp)
    }
}
fn point(lp: isize) -> (i32, i32) {
    (lp as i16 as i32, (lp >> 16) as i16 as i32)
}
fn worker(p: PathBuf, ext: String, hwnd: usize, tx: mpsc::Sender<Content>, rx: mpsc::Receiver<u32>) {
    let send = |value| {
        if tx.send(value).is_ok() {
            unsafe {
                PostMessageW(hwnd as HWND, READY, 0, 0);
            }
        }
    };
    let read = || -> Result<Option<String>, String> {
        let m = p.symlink_metadata().map_err(|e| e.to_string())?;
        if m.file_attributes() & 0x00441400 != 0 {
            return Err("链接或云端占位文件不自动读取".into());
        }
        if m.is_dir() {
            let mut lines=Vec::new();
            let mut total=0u64;
            for entry in std::fs::read_dir(&p).map_err(|e|e.to_string())?.take(1501) {
                let Ok(item)=entry else{continue};
                let directory=item.file_type().is_ok_and(|k|k.is_dir());
                let size=if directory{String::new()}else{
                    item.metadata().map(|m|{total=total.saturating_add(m.len());format!("  {} B",m.len())}).unwrap_or_default()
                };
                lines.push((!directory,format!("{} {}{}",if directory{"[目录]"}else{"      "},item.file_name().to_string_lossy(),size)));
            }
            let truncated=lines.len()>1500;
            lines.sort();
            let count=lines.len().min(1500);
            let list=lines.into_iter().take(1500).map(|(_,line)|line).collect::<Vec<_>>().join("\n");
            return Ok(Some(format!("文件夹  {}\n{}{} 项    已读取的直属文件合计 {} B\n\n{}",p.display(),if truncated{"仅列出前 "}else{""},count,total,list)));
        }
        if !m.is_file() {
            return Err("此项目不是本地文件".into());
        }
        let mut head = [0u8; 5];
        let _ = std::fs::File::open(&p).and_then(|mut f| f.read_exact(&mut head));
        if ext == "pdf" || head == *b"%PDF-" {
            page::read(&p, rx, |pg| send(Content::Pdf(pg))).map_err(|e| format!("PDF 无法解码，可能已加密或损坏。\n{e}"))?;
            return Ok(None);
        }
        if crate::actions::is_pic(&p)
            || matches!(
                ext.as_str(),
                "ico" | "wdp" | "jxr" | "dng" | "heif" | "jfif" | "cr2" | "nef" | "arw" | "raf" | "rw2"
            )
            || head.starts_with(b"\x89PNG")
            || head.starts_with(&[255, 216, 255])
        {
            let img = page::image(&p).map_err(|e| format!("系统图像解码器无法读取此图像。{e}"))?;
            send(Content::Pdf(img));
            return Ok(None);
        }
        docs::read(&p, &ext)
            .map(|text|Some(if crate::jobs::is_archive(&p) {format!("压缩包  {}    {} B\n\n{}",p.display(),m.len(),text)} else {text}))
            .map_err(|e| format!("无法解析此文件，可能已加密或格式不受支持。\n{e}"))
    };
    let output = std::panic::catch_unwind(std::panic::AssertUnwindSafe(read))
        .unwrap_or_else(|_| Err("文件读取失败".into()))
        .unwrap_or_else(|e| Some(e));
    if let Some(output) = output {
        send(Content::Text(output));
    }
}
pub fn run(p: PathBuf) {
    let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
    let ext = p.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    let title = format!("{name}   ·   空格 / Esc 关闭    Ctrl + 滚轮缩放");
    unsafe {
        let width = (GetSystemMetrics(SM_CXSCREEN)*72/100).min(1900);
        let height = (GetSystemMetrics(SM_CYSCREEN)*78/100).min(1440);
        let inst = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null_mut());
        let class = w("WinRustDockPreview");
        let mut icon = LoadIconW(inst, 1 as _);
        if icon.is_null() {
            icon = LoadIconW(null_mut(), IDI_APPLICATION);
        }
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: inst,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: icon,
            ..std::mem::zeroed()
        });
        let h = CreateWindowExW(
            WS_EX_APPWINDOW,
            class.as_ptr(),
            w(&title).as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            (GetSystemMetrics(SM_CXSCREEN) - width) / 2,
            (GetSystemMetrics(SM_CYSCREEN) - height) / 2,
            width,
            height,
            null_mut(),
            null_mut(),
            inst,
            null_mut(),
        );
        if h.is_null() {
            return;
        }
        let mut r = std::mem::zeroed();
        GetClientRect(h, &mut r);
        let rich = windows_sys::Win32::System::LibraryLoader::LoadLibraryExW(w("Msftedit.dll").as_ptr(), null_mut(), 0x800);
        let child = CreateWindowExW(
            0,
            w(if rich.is_null(){"EDIT"}else{"RICHEDIT50W"}).as_ptr(),
            w("正在读取…").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_VSCROLL | WS_HSCROLL | 0x804 | 0x40 | 0x80,
            0,
            0,
            r.right,
            r.bottom,
            h,
            101 as _,
            inst,
            null_mut(),
        );
        if child.is_null() {
            MessageBoxW(h,w("无法创建文本预览控件").as_ptr(),w(&name).as_ptr(),MB_ICONERROR);
            DestroyWindow(h);
            return;
        }
        SendMessageW(child,0x00c5,4_194_304,0);
        let mut zoom = 19;
        let set_size = |px: i32| {
            let f = CreateFontW(-px, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, w("Consolas").as_ptr());
            if !f.is_null() {
                SendMessageW(child, WM_SETFONT, f as usize, 1);
            }
            f
        };
        let mut font = set_size(zoom);
        SendMessageW(child, 0x00d3, 3, 16 + (16 << 16));
        // Show fast files with their first frame. Slow reads keep a responsive loading window.
        let mut shown = false;
        let mut waiting = false;
        let (tx, rx) = mpsc::channel();
        let (request, requests) = mpsc::channel();
        let hwnd = h as usize;
        let mut paused = false;
        if p.to_string_lossy().starts_with(r"\\") {
            SetWindowTextW(child, w("网络路径不自动读取").as_ptr());
        } else if matches!(
            ext.as_str(),
            "mp3" | "wav" | "m4a" | "aac" | "wma" | "mp4" | "avi" | "wmv" | "mov" | "m4v" | "mkv" | "flac" | "webm" | "mpeg" | "mpg" | "ogg" | "opus" | "m2ts" | "3gp"
        ) && p
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.file_attributes() & 0x00441400 == 0)
            && !p.to_string_lossy().contains('"')
        {
            let audio = matches!(ext.as_str(), "mp3" | "wav" | "m4a" | "aac" | "wma" | "flac");
            let style = if audio {
                String::new()
            } else {
                format!(" parent {hwnd} style child")
            };
            if media(&format!("open \"{}\" type mpegvideo alias dockclip{style}", p.display())) && media("play dockclip") {
                MEDIA.set(true);
                if !audio {
                    ShowWindow(child, SW_HIDE);
                    media(&format!("put dockclip window at 0 0 {} {}", r.right, r.bottom));
                }
                SetWindowTextW(child, w(&format!("正在播放  {name}    P 暂停或继续")).as_ptr());
                SetWindowTextW(h, w(&format!("{name}   ·   P 暂停或继续    空格 / Esc 关闭")).as_ptr());
            } else {
                SetWindowTextW(child, w("系统解码器无法播放此媒体。").as_ptr());
            }
        } else {
            waiting = true;
            std::thread::spawn(move || worker(p, ext, hwnd, tx, requests));
        }
        let reveal = || {
            ShowWindow(h, SW_SHOW);
            SetForegroundWindow(h);
            if IsWindowVisible(child) != 0 {
                SetFocus(child);
            } else {
                SetFocus(h);
            }
            UpdateWindow(h);
        };
        if !waiting || SetTimer(h, 107, 32, None) == 0 {
            reveal();
            shown = true;
        }
        let mut count = 0;
        let mut target = 0u32;
        let mut msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_TIMER && msg.hwnd == h && msg.wParam == 107 {
                KillTimer(h, 107);
                if !shown {
                    reveal();
                    shown = true;
                }
                continue;
            }
            if msg.message == READY {
                while let Ok(content) = rx.try_recv() {
                    match content {
                        Content::Text(text) => {
                            VIEW.with_borrow_mut(|v| v.page = None);
                            ShowWindow(child, SW_SHOW);
                            let text = text
                                .replace('\0', " ")
                                .replace("\r\n", "\n")
                                .replace('\r', "\n")
                                .replace('\n', "\r\n");
                            SendMessageW(child, WM_SETREDRAW,0,0);
                            SetWindowTextW(child, w(&text).as_ptr());
                            SendMessageW(child,0x00b1,0,0);
                            SendMessageW(child,WM_SETREDRAW,1,0);
                            InvalidateRect(child,null_mut(),1);
                            UpdateWindow(child);
                            if shown {
                                SetFocus(child);
                            }
                        }
                        Content::Pdf(pg) => {
                            count = pg.count;
                            if pg.number != target {
                                continue;
                            }
                            SetWindowTextW(
                                h,
                                w(&format!(
                                    "{name}    {}/{}   ·   滚轮翻页   Ctrl + 滚轮缩放   拖动平移   空格关闭",
                                    pg.number + 1,
                                    count
                                ))
                                .as_ptr(),
                            );
                            if VIEW.with_borrow(|v| v.page.is_none()) {
                                ShowWindow(child, SW_HIDE);
                                if shown {
                                    SetFocus(h);
                                }
                            }
                            VIEW.with_borrow_mut(|v| {
                                v.page = Some(pg);
                                if v.zoom == 0.0 {
                                    v.zoom = 1.0;
                                }
                                v.offset = (0, 0);
                            });
                            InvalidateRect(h, null_mut(), 0);
                        }
                    }
                }
                if !shown {
                    KillTimer(h, 107);
                    reveal();
                    shown = true;
                }
                continue;
            }
            let key = if msg.message == WM_KEYDOWN { msg.wParam } else { 0 };
            if matches!(key, 27 | 32) {
                if msg.lParam & (1 << 30) == 0 {
                    DestroyWindow(h);
                }
                continue;
            }
            if key == 80 && MEDIA.get() {
                if media(if paused { "resume dockclip" } else { "pause dockclip" }) {
                    paused = !paused
                }
                continue;
            }
            let wheel = if msg.message == WM_MOUSEWHEEL {
                ((msg.wParam >> 16) as i16).signum() as i32
            } else {
                0
            };
            let step = if wheel != 0 && msg.wParam & 8 != 0 {
                wheel
            } else {
                match key {
                    187 | 107 => 1,
                    189 | 109 => -1,
                    _ => 0,
                }
            };
            if step != 0 {
                if count > 0 {
                    VIEW.with_borrow_mut(|v| {
                        v.zoom = (v.zoom * 1.2f32.powi(step)).clamp(0.5, 6.0);
                        v.offset = (0, 0);
                    });
                    InvalidateRect(h, null_mut(), 0);
                } else {
                    zoom = (zoom + 2 * step).clamp(10, 64);
                    let f = set_size(zoom);
                    if !f.is_null() {
                        DeleteObject(font);
                        font = f;
                    }
                }
                continue;
            }
            if count > 0 {
                let next = match key {
                    36 => 0,
                    35 => count - 1,
                    33 | 37 | 38 => target.saturating_sub(1),
                    34 | 39 | 40 => target + 1,
                    _ => target.saturating_add_signed(-wheel),
                }
                .min(count - 1);
                if next != target {
                    target = next;
                    let _ = request.send(target);
                    continue;
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if MEDIA.get() {
            media("close dockclip");
        }
        if !font.is_null() {
            DeleteObject(font);
        }
    }
}
#[test]
fn bounded_preview() {
    assert_eq!(decode(b"a\r\nb\nc"), "a\r\nb\r\nc");
    assert_eq!(decode(&[255, 254, 65, 0]), "A");
    assert!(decode(&[0; 65536]).len() < 1024);
}
