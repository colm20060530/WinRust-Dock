//! Read-only directory listing for non-ZIP archives opened by double click.
use std::path::Path;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub fn open(path: &Path) {
    let path = path.to_owned();
    std::thread::spawn(move || unsafe {
        let text = crate::jobs::tar_rar::entries_text(&path)
            .map(|s| archive_tree(&s)).unwrap_or_else(|err| format!("无法读取压缩包\r\n{err}"));
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
        let title = wide(&format!("{}  ·  压缩包目录（只读）", path.display()));
        let class = wide("WinRustArchiveList");
        let inst = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
        RegisterClassW(&WNDCLASSW { lpfnWndProc:Some(window), hInstance:inst, lpszClassName:class.as_ptr(),
            hCursor:LoadCursorW(std::ptr::null_mut(),IDC_ARROW), ..std::mem::zeroed() });
        let h = CreateWindowExW(0,class.as_ptr(),title.as_ptr(),WS_OVERLAPPEDWINDOW,CW_USEDEFAULT,CW_USEDEFAULT,
            880,640,std::ptr::null_mut(),std::ptr::null_mut(),inst,std::ptr::null());
        if h.is_null() {return}
        let edit = CreateWindowExW(0,windows_sys::core::w!("EDIT"),wide(&text.replace('\n',"\r\n")).as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_VSCROLL | WS_HSCROLL | (ES_MULTILINE | ES_READONLY) as u32,
            0,0,1,1,h,1 as _,inst,std::ptr::null());
        if edit.is_null() { DestroyWindow(h); return }
        let mut r=std::mem::zeroed();
        GetClientRect(h,&mut r);
        MoveWindow(edit,0,0,r.right,r.bottom,1);
        ShowWindow(h,SW_SHOW);
        let mut msg=std::mem::zeroed();
        while GetMessageW(&mut msg,std::ptr::null_mut(),0,0)>0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

unsafe extern "system" fn window(h: windows_sys::Win32::Foundation::HWND,msg:u32,wp:usize,lp:isize)->isize {
    unsafe {
        match msg {
            WM_SIZE => { MoveWindow(GetDlgItem(h,1),0,0,(lp&65535) as i32,((lp>>16)&65535) as i32,1); 0 }
            WM_DESTROY => { PostQuitMessage(0); 0 }
            _ => DefWindowProcW(h,msg,wp,lp),
        }
    }
}
fn archive_tree(raw:&str)->String {
    let mut rows:Vec<_>=raw.lines().take(3000).map(|s|s.replace('\\',"/")).collect();
    rows.sort_unstable();
    let mut out=format!("{} 条目录记录{}\n\n",rows.len(),if rows.len()==3000{"（已达到显示上限）"}else{""});
    let mut prev=Vec::new();
    for path in &rows {
        let parts=path.split('/').filter(|s|!s.is_empty()&&*s!=".").take(32).collect::<Vec<_>>();
        let common=parts.iter().zip(&prev).take_while(|(a,b)|a==b).count();
        for (idx,part) in parts.iter().enumerate().skip(common){
            if out.len()>750000 {out.push_str("…");return out}
            out.push_str(&"    ".repeat(idx));
            out.push_str(part);
            if idx+1<parts.len()||path.ends_with('/') {out.push('/')}
            out.push('\n');
        }
        prev=parts;
    }
    out
}
#[test]
fn archive_nested_entries(){
    let s=archive_tree("src/main.rs\nsrc/lib.rs\nres\\files\\a.txt\n");
    assert!(s.contains("src/\n    lib.rs\n    main.rs"));
    assert!(s.contains("res/\n    files/\n        a.txt"));
}
