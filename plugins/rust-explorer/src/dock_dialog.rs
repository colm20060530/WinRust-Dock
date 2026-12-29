//! Modal WinRust prompt. First tab stop is the name field or OK.
use windows_sys::Win32::{Foundation::*,UI::WindowsAndMessaging::*};
struct Fields<'a> { title:&'a str, body:&'a str, value:Option<String> }
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain([0]).collect()}
unsafe extern "system" fn dialog(h:HWND,msg:u32,wp:usize,lp:isize)->isize {
    unsafe {
        match msg {
            WM_INITDIALOG=>{
                let f=&*(lp as *const Fields);
                SetWindowLongPtrW(h,GWLP_USERDATA,lp);
                SetWindowTextW(h,wide(f.title).as_ptr());
                SetDlgItemTextW(h,100,wide(f.body).as_ptr());
                if let Some(s)=&f.value {
                    SetDlgItemTextW(h,101,wide(s).as_ptr());
                    SendDlgItemMessageW(h,101,0x00c5,36,0);
                    SendDlgItemMessageW(h,101,0x00b1,0,-1);
                }
                return 1;
            }
            WM_COMMAND=>match wp as u16 as i32 {
                IDOK=>{
                    let f=&mut *(GetWindowLongPtrW(h,GWLP_USERDATA) as *mut Fields);
                    if f.value.is_some(){
                        let mut buf=[0u16;80];
                        let n=GetDlgItemTextW(h,101,buf.as_mut_ptr(),80);
                        f.value=Some(String::from_utf16_lossy(&buf[..n as usize]).trim().to_string());
                    }
                    EndDialog(h,1);
                    return 1;
                }
                IDCANCEL=>{EndDialog(h,0);return 1;}
                _=>{}
            },
            WM_CLOSE=>{EndDialog(h,0);return 1;}
            _=>{}
        }
        0
    }
}
pub(crate) fn ask(owner:HWND,title:&str,body:&str,value:Option<String>)->Option<String>{
    let edit=value.is_some();
    let style=WS_POPUP|WS_CAPTION|WS_SYSMENU|DS_MODALFRAME as u32|DS_CENTER as u32|DS_SETFONT as u32;
    let mut data=vec![style as u16,(style>>16) as u16,0,0,if edit {4}else{3},0,0,268,108,0,0,0,10];
    data.extend(wide("Microsoft YaHei UI"));
    let mut item=|class:u16,id:u16,style:u32,rect:[u16;4],label:&str|{
        if data.len()%2==1{data.push(0);}
        let style=style|WS_CHILD|WS_VISIBLE;
        data.extend([style as u16,(style>>16) as u16,0,0]);
        data.extend(rect);
        data.extend([id,0xffff,class]);
        data.extend(wide(label));
        data.push(0);
    };
    item(0x82,100,0x80,[12,12,244,if edit{23}else{57}],"");
    if edit{item(0x81,101,WS_BORDER|WS_TABSTOP|0x80,[12,39,244,19],"");}
    item(0x80,1,WS_TABSTOP|1,[117,76,66,21],"确定");
    item(0x80,2,WS_TABSTOP,[190,76,66,21],"取消");
    let mut f=Fields{title,body,value};
    let mut aligned=vec![0u32;data.len().div_ceil(2)];
    unsafe {
        std::ptr::copy_nonoverlapping(data.as_ptr(),aligned.as_mut_ptr().cast(),data.len());
        let n=DialogBoxIndirectParamW(windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()),aligned.as_ptr().cast(),owner,Some(dialog),&mut f as *mut _ as isize);
        (n==1).then(||f.value.unwrap_or_default())
    }
}
