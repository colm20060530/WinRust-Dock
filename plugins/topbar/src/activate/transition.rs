//! Keep the last composed frame over a maximized Chromium switch while the
//! incoming renderer recovers from occlusion. No bitmap, polling or animation.
use windows_sys::Win32::{Foundation::{HWND,RECT}, Graphics::{Dwm::*,Gdi::*}, UI::WindowsAndMessaging::*};
use std::{cell::Cell,ptr::{null,null_mut},mem::zeroed};

thread_local! {
    static ACTIVE: Cell<Option<(HWND,isize)>> = const { Cell::new(None) };
    static RECENT: std::cell::RefCell<Vec<(usize, std::time::Instant)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

pub(super) unsafe fn clear() {
    if let Some((host,id))=ACTIVE.take() {
        KillTimer(host,1);
        DwmUnregisterThumbnail(id);
        DestroyWindow(host);
    }
}

unsafe extern "system" fn expire(h:HWND,_:u32,_:usize,_:u32) {
    if ACTIVE.get().is_some_and(|(host,_)|host==h) { clear(); }
}

unsafe fn bounds(w:HWND)->Option<[i32;4]> {
    if IsZoomed(w)==0 || IsIconic(w)!=0 || IsWindowVisible(w)==0 {return None}
    let mut name=[0u16;64];
    let n=GetClassNameW(w,name.as_mut_ptr(),64);
    if n<=0 || !name[..n as usize].iter().copied().eq("Chrome_WidgetWin_1".encode_utf16()) {return None}
    let mut info:MONITORINFO=zeroed();
    info.cbSize=size_of::<MONITORINFO>() as u32;
    let mut r:RECT=zeroed();
    if GetMonitorInfoW(MonitorFromWindow(w,MONITOR_DEFAULTTONULL),&mut info)==0 ||
        DwmGetWindowAttribute(w,9,(&mut r as *mut RECT).cast(),size_of::<RECT>() as u32)!=0 {return None}
    let m=info.rcMonitor;
    if r.left<=m.left && r.top<=m.top && r.right>=m.right && r.bottom>=m.bottom {return None}
    Some([r.left,r.top,r.right,r.bottom])
}

// A Chromium renderer that was covered for several seconds may need
// substantially longer to resume video. Keep a bounded history, no timer
// or window enumeration between switches.
fn hold_ms(from: usize, to: usize, now: std::time::Instant) -> u32 {
    RECENT.with_borrow_mut(|items| {
        items.retain(|&(id, at)| id != from && now.duration_since(at).as_secs() < 5);
        let warm = items.iter().any(|&(id, _)| id == to);
        if items.len() >= 16 { items.remove(0); }
        items.push((from, now));
        if warm { 60 } else { 208 }
    })
}

#[test]
fn only_cold_switches_get_longer_composition() {
    use std::time::{Duration, Instant};
    let at = Instant::now();
    assert_eq!(hold_ms(1, 2, at), 208);
    assert_eq!(hold_ms(2, 1, at + Duration::from_secs(3)), 60);
    assert_eq!(hold_ms(1, 2, at + Duration::from_secs(8)), 208);
}

pub(super) unsafe fn begin(from:HWND,to:HWND) {
    if from.is_null() || from==to {return}
    let Some(area)=bounds(to) else{return};
    if bounds(from)!=Some(area) {return}
    let [x,y,right,bottom]=area;
    let (width,height)=(right-x,bottom-y);
    if width<=0 || height<=0 {return}
    let host=CreateWindowExW(WS_EX_NOACTIVATE|WS_EX_TOOLWINDOW|WS_EX_TOPMOST|WS_EX_TRANSPARENT|WS_EX_NOREDIRECTIONBITMAP,
        windows_sys::core::w!("STATIC"),null(),WS_POPUP,x,y,width,height,null_mut(),null_mut(),null_mut(),null());
    if host.is_null(){return}
    let mut id=0isize;
    if DwmRegisterThumbnail(host,from,&mut id)!=0 {
        DestroyWindow(host);
        return
    }
    ACTIVE.set(Some((host,id)));
    // Leave the incoming surface in the composition pass even during the hold.
    let props=DWM_THUMBNAIL_PROPERTIES {
        dwFlags:DWM_TNP_RECTDESTINATION|DWM_TNP_VISIBLE|DWM_TNP_OPACITY,
        rcDestination:RECT{left:0,top:0,right:width,bottom:height},
        rcSource:zeroed(),opacity:254,fVisible:1,fSourceClientAreaOnly:0,
    };
    if DwmUpdateThumbnailProperties(id,&props)!=0 ||
        SetTimer(host,1,hold_ms(from as usize, to as usize, std::time::Instant::now()),Some(expire))==0 ||
        SetWindowPos(host,HWND_TOPMOST,x,y,width,height,SWP_NOACTIVATE|SWP_SHOWWINDOW)==0 {
        clear()
    }
}
