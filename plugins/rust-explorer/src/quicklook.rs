//! Isolate slow thumbnail providers from the file list. Never invoke the file verb.
use std::{path::{Path, PathBuf}, io::Read, os::windows::fs::MetadataExt, ptr::null_mut};
use windows_sys::Win32::{UI::WindowsAndMessaging::*, Graphics::Gdi::DeleteObject};

pub fn open(p: &Path) {
    if let Ok(exe) = std::env::current_exe() {
        let look = exe.with_file_name("rustyfiles.exe");
        if look.is_file() && std::process::Command::new(&look).arg("--directlook").arg(p).spawn().is_ok() {
            return;
        }
        let _ = std::process::Command::new(exe).arg("--dock-preview").arg(p).spawn();
    }
}

fn decode(bytes: &[u8]) -> String {
    if bytes.starts_with(&[255,254]) {
        let units: Vec<_> = bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0],c[1]])).collect();
        return String::from_utf16_lossy(&units).replace('\0'," ");
    }
    if !bytes.contains(&0) {
        if let Ok(text) = std::str::from_utf8(bytes).or_else(|e| {
            if e.error_len().is_none() { std::str::from_utf8(&bytes[..e.valid_up_to()]) } else { Err(e) }
        }) {
            return text.trim_start_matches('\u{feff}').replace("\r\n","\n").replace('\n',"\r\n");
        }
    }
    bytes.iter().take(256).enumerate().map(|(i,b)| format!("{b:02X}{}",if i%16==15 {"\r\n"} else {" "})).collect()
}

fn content(p:&PathBuf) -> std::io::Result<(String,Option<isize>)> {
    if p.to_string_lossy().starts_with(r"\\") {return Ok(("网络路径不自动读取".into(),None));}
    let m = p.symlink_metadata()?;
    if m.file_attributes() & 0x00441400 != 0 {return Ok(("链接或云端占位文件不自动读取".into(),None));}
    if m.is_dir() {
        return Ok((std::fs::read_dir(p)?.take(100).flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect::<Vec<_>>().join("\r\n"),None));
    }
    if !m.is_file(){return Ok(("不支持预览".into(),None));}
    let ext=p.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    if matches!(ext.as_str(),"jpg"|"jpeg"|"png"|"bmp"|"webp"|"heic"|"gif"|"tiff"|"mp4"|"avi"|"mov"|"mkv"|"pdf"|"docx"|"pptx"|"xlsx") {
        if let Some(b)=crate::sh::image(p,440){return Ok((String::new(),Some(b)));}
    }
    let mut bytes=Vec::new();
    std::fs::File::open(p)?.take(65536).read_to_end(&mut bytes)?;
    Ok((format!("{} bytes  ·  {}  \r\n\r\n{}", m.len(), if m.len()>65536 {"前 64 KiB"} else {"只读预览"},decode(&bytes)),None))
}

fn w(s:&str)->Vec<u16>{s.encode_utf16().chain([0]).collect()}
pub fn run(p:PathBuf) {
    let (text,bmp)=content(&p).unwrap_or_else(|e|(e.to_string(),None));
    let title=format!("{}   ·   空格 / Esc 关闭",p.file_name().unwrap_or_default().to_string_lossy());
    unsafe {
        let width=740.min(GetSystemMetrics(SM_CXSCREEN));
        let height=564.min(GetSystemMetrics(SM_CYSCREEN));
        let h=CreateWindowExW(0,w("STATIC").as_ptr(),w(&title).as_ptr(),WS_OVERLAPPEDWINDOW|WS_CLIPCHILDREN,
            (GetSystemMetrics(SM_CXSCREEN)-width)/2,(GetSystemMetrics(SM_CYSCREEN)-height)/2,width,height,
            null_mut(),null_mut(),null_mut(),null_mut());
        if !h.is_null() {
            let mut r=std::mem::zeroed();
            GetClientRect(h,&mut r);
            let (class,flags)=if bmp.is_some(){("STATIC",0x0e|0x200)}else{("EDIT",WS_VSCROLL|0x804|0x40)};
            let child=CreateWindowExW(0,w(class).as_ptr(),w(&text).as_ptr(),WS_CHILD|WS_VISIBLE|flags,
                0,0,r.right,r.bottom,h,null_mut(),null_mut(),null_mut());
            if let Some(b)=bmp {SendMessageW(child,0x172,0,b);}
            let ico = LoadIconW(windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null_mut()), 1 as _);
            for size in [0,1] { SendMessageW(h, WM_SETICON, size, ico as isize); }
            ShowWindow(h,SW_SHOW);
            SetForegroundWindow(h);
            let mut msg=std::mem::zeroed();
            while IsWindow(h)!=0 && GetMessageW(&mut msg,null_mut(),0,0)>0 {
                if msg.message==WM_KEYDOWN && matches!(msg.wParam,27|32) {DestroyWindow(h);break;}
                TranslateMessage(&msg); DispatchMessageW(&msg);
                if IsWindow(h) == 0 { break; }
                let mut now=std::mem::zeroed();
                GetClientRect(h,&mut now);
                if (now.right,now.bottom)!=(r.right,r.bottom) {
                    r=now;
                    MoveWindow(child,0,0,r.right,r.bottom,1);
                }
            }
        }
        if let Some(b)=bmp {DeleteObject(b as _);}
    }
}
#[test]
fn bounded_preview() {
    assert_eq!(decode(b"a\r\nb\nc"),"a\r\nb\r\nc");
    assert_eq!(decode(&[255,254,65,0]),"A");
    assert!(decode(&[0;65536]).len()<1024);
}
