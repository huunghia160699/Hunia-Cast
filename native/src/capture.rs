use windows_sys::Win32::{Foundation::{HWND, LPARAM, BOOL}, UI::WindowsAndMessaging::{EnumWindows, IsWindowVisible, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic}};
#[derive(Clone, Debug)]
pub struct WindowSource {
    pub handle: usize,
    pub title: String,
    pub minimized: bool,
}
pub fn windows() -> Vec<WindowSource> {
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd)==0 { return 1; }
        let mut pid=0;
        GetWindowThreadProcessId(hwnd,&mut pid);
        if pid==std::process::id() {return 1;}
        let len=GetWindowTextLengthW(hwnd);
        if len<=0 {return 1;}
        let mut buf=vec![0u16;len as usize+1];
        let n=GetWindowTextW(hwnd,buf.as_mut_ptr(),buf.len() as i32);
        if n>0 {
            let title=String::from_utf16_lossy(&buf[..n as usize]);
            if !title.trim().is_empty() {
                let list=&mut *(data as *mut Vec<WindowSource>);
                list.push(WindowSource{handle:hwnd as usize,title,minimized:IsIconic(hwnd)!=0});
            }
        }
        1
    }
    let mut list=Vec::new();
    unsafe { EnumWindows(Some(visit),&mut list as *mut Vec<WindowSource> as LPARAM); }
    list.sort_by_key(|w|w.title.to_lowercase());
    list
}
