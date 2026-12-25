// A native, owned top-level website window is aligned over the local preview.
// It is never reparented as a child, so the existing WGC source HWND survives.
use serde::Deserialize;
use tauri::{AppHandle,WebviewWindow};

#[derive(Clone,Copy,Deserialize,Debug)]
pub struct DockRect {x:i32,y:i32,width:i32,height:i32}
impl DockRect {
    fn inside(self,width:i32,height:i32)->bool {
        self.x>=0 && self.y>=0 && self.width>=80 && self.height>=60 &&
            self.x.checked_add(self.width).is_some_and(|v|v<=width) &&
            self.y.checked_add(self.height).is_some_and(|v|v<=height)
    }
}
#[cfg(windows)]
mod platform {
    use super::*;
    use std::{collections::HashMap,sync::Mutex};
    use tauri::Manager;
    use windows_sys::Win32::Foundation::{HWND,POINT,RECT,SetLastError,GetLastError};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClientRect,GetWindowRect,GetWindowLongPtrW,SetWindowLongPtrW,SetWindowPos,IsWindow,
        GWL_STYLE,GWLP_HWNDPARENT,WS_CAPTION,WS_THICKFRAME,WS_SYSMENU,WS_MINIMIZEBOX,WS_MAXIMIZEBOX,
        SWP_FRAMECHANGED,SWP_NOACTIVATE,SWP_NOOWNERZORDER,SWP_NOMOVE,SWP_NOSIZE,HWND_TOP,HWND_BOTTOM
    };
    #[derive(Clone,Copy)]
    struct Original {hwnd:usize,style:isize,owner:isize,x:i32,y:i32,w:i32,h:i32}
    #[derive(Default)]
    pub struct DockStore(Mutex<HashMap<String,Original>>);
    fn set_long(hwnd:HWND,index:i32,value:isize)->Result<(),String>{
        unsafe{
            SetLastError(0);
            if SetWindowLongPtrW(hwnd,index,value)==0 && GetLastError()!=0{return Err("Không thay đổi được cửa sổ website.".into());}
        }
        Ok(())
    }
    fn restore(old:Original,behind:HWND)->Result<(),String>{
        let hwnd=old.hwnd as HWND;
        if unsafe{IsWindow(hwnd)}==0{return Ok(());}
        set_long(hwnd,GWLP_HWNDPARENT,old.owner)?;
        set_long(hwnd,GWL_STYLE,old.style)?;
        if unsafe{SetWindowPos(hwnd,behind,old.x,old.y,old.w,old.h,SWP_FRAMECHANGED|SWP_NOACTIVATE|SWP_NOOWNERZORDER)}==0 {
            return Err("Không khôi phục được vị trí website.".into());
        }
        Ok(())
    }
    // Keep the browser viewport exactly the same on view-only mode; changing
    // the owner/z-order must not trigger responsive layout or reload the page.
    fn undock(old:Original,behind:HWND)->Result<(),String>{
        let hwnd=old.hwnd as HWND;
        if unsafe{IsWindow(hwnd)}==0{return Ok(());}
        set_long(hwnd,GWLP_HWNDPARENT,old.owner)?;
        if unsafe{SetWindowPos(hwnd,behind,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE|SWP_NOOWNERZORDER)}==0{
            return Err("Không đưa được website về chế độ chỉ xem.".into());
        }
        Ok(())
    }
    pub fn dock(app:&AppHandle,main:&WebviewWindow,id:&str,rect:Option<DockRect>)->Result<(),String>{
        let label=format!("website-{id}");
        let main_hwnd=main.hwnd().map_err(|e|e.to_string())?.0 as HWND;
        let state=app.state::<DockStore>();
        let mut store=state.0.lock().map_err(|_|"Website dock unavailable")?;
        if rect.is_none(){
            if let Some(old)=store.get(&label).copied(){undock(old,main_hwnd)?;store.remove(&label);}
            return Ok(());
        }
        let rect=rect.unwrap();
        let source=app.get_webview_window(&label).ok_or("Website đã đóng. Mở lại nguồn.")?;
        let hwnd=source.hwnd().map_err(|e|e.to_string())?.0 as HWND;
        let mut client:RECT=unsafe{std::mem::zeroed()};
        if unsafe{GetClientRect(main_hwnd,&mut client)}==0 || !rect.inside(client.right-client.left,client.bottom-client.top) {
            return Err("Vùng tương tác không nằm trong cửa sổ điều khiển.".into());
        }
        let mut origin=POINT{x:rect.x,y:rect.y};
        if unsafe{ClientToScreen(main_hwnd,&mut origin)}==0{return Err("Không xác định được vùng tương tác.".into());}
        // Never allow the native interaction surface onto the audience display.
        let monitor=app.primary_monitor().map_err(|e|e.to_string())?.ok_or("Không xác định màn hình chính")?;
        let p=monitor.position();let s=monitor.size();
        if (origin.x as i64)<p.x as i64 || (origin.y as i64)<p.y as i64 ||
            origin.x as i64+rect.width as i64>p.x as i64+s.width as i64 ||
            origin.y as i64+rect.height as i64>p.y as i64+s.height as i64 {
            return Err("Đưa cửa sổ điều khiển về màn hình chính để tương tác web.".into());
        }
        // Restore a previously docked source before aligning a new one.
        let other:Vec<_>=store.keys().filter(|k|*k!=&label).cloned().collect();
        for key in other {if let Some(old)=store.get(&key).copied(){undock(old,main_hwnd)?;store.remove(&key);}}
        if !store.contains_key(&label){
            let mut r:RECT=unsafe{std::mem::zeroed()};
            if unsafe{GetWindowRect(hwnd,&mut r)}==0{return Err("Không đọc được kích thước website.".into());}
            let style=unsafe{GetWindowLongPtrW(hwnd,GWL_STYLE)};
            let owner=unsafe{GetWindowLongPtrW(hwnd,GWLP_HWNDPARENT)};
            let old=Original{hwnd:hwnd as usize,style,owner,x:r.left,y:r.top,w:r.right-r.left,h:r.bottom-r.top};
            let stripped=style & !((WS_CAPTION|WS_THICKFRAME|WS_SYSMENU|WS_MINIMIZEBOX|WS_MAXIMIZEBOX) as isize);
            if let Err(e)=set_long(hwnd,GWLP_HWNDPARENT,main_hwnd as isize).and_then(|_|set_long(hwnd,GWL_STYLE,stripped)){
                let _=restore(old,main_hwnd);return Err(e);
            }
            store.insert(label.clone(),old);
        }
        if unsafe{SetWindowPos(hwnd,HWND_TOP,origin.x,origin.y,rect.width,rect.height,SWP_FRAMECHANGED|SWP_NOACTIVATE|SWP_NOOWNERZORDER)}==0{
            if let Some(old)=store.remove(&label){let _=restore(old,main_hwnd);}
            return Err("Không đặt được website vào vùng tương tác.".into());
        }
        Ok(())
    }
    pub fn lower(source:&WebviewWindow){
        if let Ok(h)=source.hwnd(){unsafe{SetWindowPos(h.0 as HWND,HWND_BOTTOM,0,0,0,0,SWP_NOACTIVATE|SWP_NOOWNERZORDER|SWP_NOMOVE|SWP_NOSIZE);}}
    }
    pub fn forget(app:&AppHandle,label:&str){
        if let Ok(mut store)=app.state::<DockStore>().0.lock(){store.remove(label);}
    }
}
#[cfg(windows)]
pub use platform::{DockStore,lower,forget};
#[cfg(not(windows))]
#[derive(Default)]
pub struct DockStore;
#[cfg(not(windows))]
pub fn forget(_: &AppHandle,_:&str){}

#[tauri::command]
pub async fn website_dock(app:AppHandle,window:WebviewWindow,id:String,rect:Option<DockRect>)->Result<(),String>{
    if window.label()!="main" || !crate::video::valid_id(&id){return Err("Invalid website dock request".into());}
    #[cfg(windows)]
    {
        // All HWND style and ownership mutations are serialized on the UI thread.
        let (tx,rx)=std::sync::mpsc::sync_channel(1);
        let handle=app.clone();
        app.run_on_main_thread(move||{let _=tx.send(platform::dock(&handle,&window,&id,rect));}).map_err(|e|e.to_string())?;
        tauri::async_runtime::spawn_blocking(move||rx.recv_timeout(std::time::Duration::from_secs(5)).map_err(|e|e.to_string())?).await.map_err(|e|e.to_string())?
    }
    #[cfg(not(windows))]
    {let _=(app,rect);Err("Website docking requires Windows.".into())}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn dock_bounds(){
        assert!(DockRect{x:20,y:30,width:500,height:300}.inside(800,600));
        assert!(!DockRect{x:20,y:30,width:900,height:300}.inside(800,600));
        assert!(!DockRect{x:-1,y:0,width:200,height:100}.inside(800,600));
        assert!(!DockRect{x:i32::MAX,y:0,width:100,height:100}.inside(800,600));
    }
}
