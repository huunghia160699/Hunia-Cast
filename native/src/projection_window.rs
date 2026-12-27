use std::{sync::{Arc,atomic::{AtomicBool,Ordering},mpsc},time::Duration};
use windows_sys::Win32::{Foundation::{HWND,LPARAM,LRESULT,WPARAM},UI::WindowsAndMessaging::*};
use crate::renderer::SwapOutput;
pub struct ProjectionWindow{stop:Arc<AtomicBool>,pub status:mpsc::Receiver<Result<(),String>>}
unsafe extern "system" fn wndproc(hwnd:HWND,msg:u32,w:WPARAM,l:LPARAM)->LRESULT{
 match msg{
  WM_CLOSE=>{DestroyWindow(hwnd);0},
  WM_DESTROY=>{PostQuitMessage(0);0},
  WM_KEYDOWN if w==27=>{DestroyWindow(hwnd);0},
  _=>DefWindowProcW(hwnd,msg,w,l),
 }
}
impl ProjectionWindow{
 pub fn start(x:i32,y:i32,width:i32,height:i32)->Self{
  let stop=Arc::new(AtomicBool::new(false));let cancel=stop.clone();let(tx,status)=mpsc::channel();
  std::thread::spawn(move||unsafe{
   let class:Vec<u16>="HuniaCastNativeProjection\0".encode_utf16().collect();
   let title:Vec<u16>="Hunia Cast - D3D11 Test\0".encode_utf16().collect();
   let wc=WNDCLASSW{lpfnWndProc:Some(wndproc),lpszClassName:class.as_ptr(),..std::mem::zeroed()};
   if RegisterClassW(&wc)==0 && windows_sys::Win32::Foundation::GetLastError()!=1410{let _=tx.send(Err("Không đăng ký được lớp cửa sổ".into()));return;}
   let hwnd=CreateWindowExW(WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE,class.as_ptr(),title.as_ptr(),WS_POPUP,x,y,width.max(1),height.max(1),std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null());
   if hwnd.is_null(){let _=tx.send(Err("Không tạo được cửa sổ Win32".into()));return;}
   let result=(||->Result<(),String>{
    let output=SwapOutput::new(windows::Win32::Foundation::HWND(hwnd),width.max(1) as u32,height.max(1) as u32).map_err(|e|e.to_string())?;
    ShowWindow(hwnd,SW_SHOWNOACTIVATE);
    output.clear_and_present([0.0,0.0,0.0,1.0],true).map_err(|e|e.to_string())?;
    let _=tx.send(Ok(()));
    let mut msg:MSG=std::mem::zeroed();
    while !cancel.load(Ordering::Relaxed){
     while PeekMessageW(&mut msg,std::ptr::null_mut(),0,0,PM_REMOVE)!=0{
      if msg.message==WM_QUIT{return Ok(());}
      TranslateMessage(&msg);DispatchMessageW(&msg);
     }
     std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
   })();
   if IsWindow(hwnd)!=0{DestroyWindow(hwnd);}
   if let Err(e)=result{let _=tx.send(Err(e));}
  });
  Self{stop,status}
 }
}
impl Drop for ProjectionWindow{fn drop(&mut self){self.stop.store(true,Ordering::Relaxed);}}
