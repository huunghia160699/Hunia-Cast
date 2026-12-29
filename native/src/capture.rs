use eframe::egui;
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
    let mut list:Vec<WindowSource>=Vec::new();
    unsafe { EnumWindows(Some(visit),&mut list as *mut Vec<WindowSource> as LPARAM); }
    list.sort_by_key(|w|w.title.to_lowercase());
    list
}

// Read the real caption/class icon without blocking the controller UI.
// Called from a worker thread; borrowed HICONs must not be destroyed.
pub fn window_icon(handle:usize)->Option<Vec<u8>>{
 use windows_sys::Win32::Graphics::Gdi::{
  CreateCompatibleDC,CreateDIBSection,SelectObject,DeleteObject,DeleteDC,GdiFlush,
  BITMAPINFO,BI_RGB,DIB_RGB_COLORS,
 };
 use windows_sys::Win32::UI::WindowsAndMessaging::{
  SendMessageTimeoutW,WM_GETICON,SMTO_ABORTIFHUNG,DrawIconEx,DI_NORMAL,
  GCLP_HICON,GCLP_HICONSM,HICON,
 };
 #[cfg(target_pointer_width="64")]
 use windows_sys::Win32::UI::WindowsAndMessaging::GetClassLongPtrW;
 #[cfg(target_pointer_width="32")]
 use windows_sys::Win32::UI::WindowsAndMessaging::GetClassLongW;
 const SIZE:usize=64;
 const BYTES:usize=SIZE*SIZE*4;
 let hwnd=handle as HWND;
 unsafe{
  let mut icon:usize=0;
  for kind in [1usize,2,0]{
   let mut result=0usize;
   if SendMessageTimeoutW(hwnd,WM_GETICON,kind,0,SMTO_ABORTIFHUNG,35,&mut result)!=0&&result!=0{
    icon=result;break;
   }
  }
  if icon==0{
   #[cfg(target_pointer_width="64")]
   {icon=GetClassLongPtrW(hwnd,GCLP_HICON);if icon==0{icon=GetClassLongPtrW(hwnd,GCLP_HICONSM);}}
   #[cfg(target_pointer_width="32")]
   {icon=GetClassLongW(hwnd,GCLP_HICON) as usize;if icon==0{icon=GetClassLongW(hwnd,GCLP_HICONSM) as usize;}}
  }
  if icon==0{return None;}
  let dc=CreateCompatibleDC(std::ptr::null_mut());
  if dc.is_null(){return None;}
  let mut info:BITMAPINFO=std::mem::zeroed();
  info.bmiHeader.biSize=std::mem::size_of_val(&info.bmiHeader) as u32;
  info.bmiHeader.biWidth=SIZE as i32;info.bmiHeader.biHeight=-(SIZE as i32);
  info.bmiHeader.biPlanes=1;info.bmiHeader.biBitCount=32;info.bmiHeader.biCompression=BI_RGB;
  let mut bits:*mut std::ffi::c_void=std::ptr::null_mut();
  let bitmap=CreateDIBSection(dc,&info,DIB_RGB_COLORS,&mut bits,std::ptr::null_mut(),0);
  if bitmap.is_null()||bits.is_null(){
   if !bitmap.is_null(){DeleteObject(bitmap);}
   DeleteDC(dc);return None;
  }
  let previous=SelectObject(dc,bitmap);
  if previous.is_null()||previous as isize == -1{
   DeleteObject(bitmap);DeleteDC(dc);return None;
  }
  let ptr=bits.cast::<u8>();
  // Draw on black and white to reconstruct transparency for both alpha
  // icons and legacy AND/XOR icons, without depending on DIB alpha writes.
  std::ptr::write_bytes(ptr,0,BYTES);
  let a=DrawIconEx(dc,0,0,icon as HICON,SIZE as i32,SIZE as i32,0,std::ptr::null_mut(),DI_NORMAL);
  GdiFlush();
  let black=std::slice::from_raw_parts(ptr,BYTES).to_vec();
  std::ptr::write_bytes(ptr,255,BYTES);
  let b=DrawIconEx(dc,0,0,icon as HICON,SIZE as i32,SIZE as i32,0,std::ptr::null_mut(),DI_NORMAL);
  GdiFlush();
  let white=std::slice::from_raw_parts(ptr,BYTES).to_vec();
  SelectObject(dc,previous);
  DeleteObject(bitmap);DeleteDC(dc);
  if a==0||b==0{return None;}
  let mut rgba=vec![0u8;BYTES];
  for (i,(dark,light)) in black.chunks_exact(4).zip(white.chunks_exact(4)).enumerate(){
   let difference=(0..3).map(|c|i32::from(light[c])-i32::from(dark[c])).sum::<i32>()/3;
   let alpha=(255-difference).clamp(0,255) as u32;
   if alpha!=0{
    for c in 0..3{rgba[i*4+c]=(u32::from(dark[2-c])*255/alpha).min(255) as u8;}
    rgba[i*4+3]=alpha as u8;
   }
  }
  if rgba.chunks_exact(4).all(|pixel|pixel[3]==0){None}else{Some(rgba)}
 }
}

use std::sync::{Arc,Mutex,atomic::{AtomicBool,AtomicU64,Ordering}};
static FRAME_INTERVAL:AtomicU64=AtomicU64::new(33);
pub fn set_fps(fps:u32){FRAME_INTERVAL.store(1000/u64::from(fps.clamp(15,60)),Ordering::Relaxed);}
use windows_capture::{
 capture::{Context,GraphicsCaptureApiHandler},
 frame::Frame,
 graphics_capture_api::InternalCaptureControl,
 settings::{Settings,CursorCaptureSettings,DrawBorderSettings,SecondaryWindowSettings,MinimumUpdateIntervalSettings,DirtyRegionSettings,ColorFormat},
 window::Window,
};
pub struct CapturedFrame {pub width:u32,pub height:u32,pub rgba:Vec<u8>}
type Latest=Arc<Mutex<Option<CapturedFrame>>>;
struct Handler {latest:Latest,stop:Arc<AtomicBool>,last_frame:Option<std::time::Instant>,preview:bool,ctx:egui::Context}
impl GraphicsCaptureApiHandler for Handler {
 type Flags=(Latest,Arc<AtomicBool>,bool,egui::Context);
 type Error=Box<dyn std::error::Error+Send+Sync>;
 fn new(ctx:Context<Self::Flags>)->Result<Self,Self::Error>{
  Ok(Self{latest:ctx.flags.0,stop:ctx.flags.1,last_frame:None,preview:ctx.flags.2,ctx:ctx.flags.3})
 }
 fn on_frame_arrived(&mut self,frame:&mut Frame,control:InternalCaptureControl)->Result<(),Self::Error>{
  if self.stop.load(Ordering::Relaxed){control.stop();return Ok(());}
  if self.last_frame.is_some_and(|t|t.elapsed()<std::time::Duration::from_millis(if self.preview{100}else{FRAME_INTERVAL.load(Ordering::Relaxed)})){return Ok(());}
  self.last_frame=Some(std::time::Instant::now());
  let width=frame.width();let height=frame.height();
  // Avoid GPU readback while the consumer still owns an unread frame.
  {let Ok(slot)=self.latest.try_lock() else{return Ok(());};
  if slot.is_some(){return Ok(());}}
  let Some(expected)=(width as usize).checked_mul(height as usize).and_then(|n|n.checked_mul(4)) else{return Ok(());};
  if expected==0||expected>128*1024*1024{return Ok(());}
  let mut buffer=frame.buffer()?;
  let bytes=buffer.as_nopadding_buffer()?;
  if bytes.len()==expected {
   let captured=if self.preview&&(width>640||height>480){
    let scale=(640.0/width as f32).min(480.0/height as f32);
    let w=(width as f32*scale).max(1.0) as u32;let h=(height as f32*scale).max(1.0) as u32;
    let mut rgba=Vec::with_capacity(w as usize*h as usize*4);
    for y in 0..h{for x in 0..w{let i=((y as u64*height as u64/h as u64)*width as u64+x as u64*width as u64/w as u64) as usize*4;rgba.extend_from_slice(&bytes[i..i+4]);}}
    CapturedFrame{width:w,height:h,rgba}
   }else{CapturedFrame{width,height,rgba:bytes.to_vec()}};
   if let Ok(mut slot)=self.latest.try_lock(){*slot=Some(captured);drop(slot);self.ctx.request_repaint();}
  }
  Ok(())
 }
 fn on_closed(&mut self)->Result<(),Self::Error>{self.stop.store(true,Ordering::Relaxed);Ok(())}
}
pub struct Capture {
 latest:Latest,stop:Arc<AtomicBool>,error:Arc<Mutex<Option<String>>>,
}
impl Capture {
 pub fn start(handle:usize,ctx:egui::Context,preview:bool)->Self{
  let latest=Arc::new(Mutex::new(None));let stop=Arc::new(AtomicBool::new(false));let error=Arc::new(Mutex::new(None));
  let flags=(latest.clone(),stop.clone(),preview,ctx);let err=error.clone();let done=stop.clone();
  std::thread::spawn(move||{
   let result=(||->Result<(),Box<dyn std::error::Error+Send+Sync>>{
    if done.load(Ordering::Relaxed){return Ok(());}
    if !windows().iter().any(|w|w.handle==handle){return Err(std::io::Error::new(std::io::ErrorKind::NotFound,"Cửa sổ nguồn đã đóng").into());}
    let window=Window::from_raw_hwnd(handle as *mut std::ffi::c_void);
    let settings=Settings::new(window,CursorCaptureSettings::WithoutCursor,DrawBorderSettings::Default,SecondaryWindowSettings::Default,MinimumUpdateIntervalSettings::Default,DirtyRegionSettings::Default,ColorFormat::Rgba8,flags);
    let control=Handler::start_free_threaded(settings)?;
    while !done.load(Ordering::Relaxed)&&unsafe{windows_sys::Win32::UI::WindowsAndMessaging::IsWindow(handle as HWND)}!=0&&!control.is_finished(){
     std::thread::sleep(std::time::Duration::from_millis(50));
    }
    control.stop()?;
    Ok(())
   })();
   if let Err(e)=result{if let Ok(mut slot)=err.lock(){*slot=Some(e.to_string());}}
   done.store(true,Ordering::Relaxed);
  });
  Self{latest,stop,error}
 }
 pub fn take_frame(&self)->Option<CapturedFrame>{self.latest.try_lock().ok()?.take()}
 pub fn error(&self)->Option<String>{self.error.lock().ok()?.clone()}
 pub fn ended(&self)->bool{self.stop.load(Ordering::Relaxed)}
}
impl Drop for Capture{fn drop(&mut self){self.stop.store(true,Ordering::Relaxed);}}

pub fn browser_command(handle:usize,command:&str)->Result<(),String>{
 use windows_sys::Win32::UI::WindowsAndMessaging::{IsWindow,GetClassNameW,PostMessageW,WM_KEYDOWN,WM_KEYUP,WM_SYSKEYDOWN,WM_SYSKEYUP,WM_CLOSE};
 let hwnd=handle as HWND;
 unsafe{
  if IsWindow(hwnd)==0{return Err("Cửa sổ đã đóng".into());}
  let mut class=[0u16;128];let n=GetClassNameW(hwnd,class.as_mut_ptr(),128);
  if n<=0||!String::from_utf16_lossy(&class[..n as usize]).starts_with("Chrome_WidgetWin_"){return Err("Nguồn không phải cửa sổ Chromium".into());}
  if command=="close"{if PostMessageW(hwnd,WM_CLOSE,0,0)==0{return Err("Không gửi được lệnh đóng".into());}return Ok(());}
  let (key,system)=match command{"reload"=>(0x74,false),"back"=>(0xA6,false),"forward"=>(0xA7,false),"up"=>(0x21,false),"down"=>(0x22,false),_=>return Err("Lệnh không hợp lệ".into())};
  let (down,up)=if system{(WM_SYSKEYDOWN,WM_SYSKEYUP)}else{(WM_KEYDOWN,WM_KEYUP)};
  if PostMessageW(hwnd,down,key,1)==0||PostMessageW(hwnd,up,key,0xC0000001u32 as i32 as isize)==0{return Err("Không gửi được lệnh".into());}
 }
 Ok(())
}

pub fn preview_click(handle:usize,x:f32,y:f32,double:bool)->Result<(),String>{
 use windows_sys::Win32::{Foundation::{RECT,POINT},UI::WindowsAndMessaging::{IsWindow,GetWindowRect,GetClientRect,PostMessageW,WM_LBUTTONDOWN,WM_LBUTTONUP,WM_LBUTTONDBLCLK},Graphics::Gdi::ScreenToClient};
 if !x.is_finite()||!y.is_finite()||!(0.0..=1.0).contains(&x)||!(0.0..=1.0).contains(&y){return Err("Ngoài vùng hình ảnh".into());}
 let hwnd=handle as HWND;
 unsafe{
  let mut rect:RECT=std::mem::zeroed();let mut client:RECT=std::mem::zeroed();
  if IsWindow(hwnd)==0||GetWindowRect(hwnd,&mut rect)==0||GetClientRect(hwnd,&mut client)==0{return Err("Nguồn không còn khả dụng".into());}
  let mut point=POINT{x:rect.left+((rect.right-rect.left) as f32*x) as i32,y:rect.top+((rect.bottom-rect.top) as f32*y) as i32};
  if ScreenToClient(hwnd,&mut point)==0||point.x<0||point.y<0||point.x>=client.right||point.y>=client.bottom{return Err("Ngoài vùng nội dung cửa sổ".into());}
  let lp=((point.x as u16 as u32)|((point.y as u16 as u32)<<16)) as isize;
  if PostMessageW(hwnd,if double{WM_LBUTTONDBLCLK}else{WM_LBUTTONDOWN},1,lp)==0||PostMessageW(hwnd,WM_LBUTTONUP,0,lp)==0{return Err("Không gửi được thao tác chuột".into());}
 }
 Ok(())
}
