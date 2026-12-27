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
struct Handler {latest:Latest,stop:Arc<AtomicBool>,last_frame:Option<std::time::Instant>}
impl GraphicsCaptureApiHandler for Handler {
 type Flags=(Latest,Arc<AtomicBool>);
 type Error=Box<dyn std::error::Error+Send+Sync>;
 fn new(ctx:Context<Self::Flags>)->Result<Self,Self::Error>{
  Ok(Self{latest:ctx.flags.0,stop:ctx.flags.1,last_frame:None})
 }
 fn on_frame_arrived(&mut self,frame:&mut Frame,control:InternalCaptureControl)->Result<(),Self::Error>{
  if self.stop.load(Ordering::Relaxed){control.stop();return Ok(());}
  if self.last_frame.is_some_and(|t|t.elapsed()<std::time::Duration::from_millis(FRAME_INTERVAL.load(Ordering::Relaxed))){return Ok(());}
  self.last_frame=Some(std::time::Instant::now());
  let width=frame.width();let height=frame.height();
  // Avoid GPU readback while the consumer still owns an unread frame.
  let Ok(mut slot)=self.latest.try_lock() else{return Ok(());};
  if slot.is_some(){return Ok(());}
  let Some(expected)=(width as usize).checked_mul(height as usize).and_then(|n|n.checked_mul(4)) else{return Ok(());};
  if expected==0||expected>128*1024*1024{return Ok(());}
  let mut buffer=frame.buffer()?;
  let bytes=buffer.as_nopadding_buffer()?;
  if bytes.len()==expected {*slot=Some(CapturedFrame{width,height,rgba:bytes.to_vec()});}
  Ok(())
 }
 fn on_closed(&mut self)->Result<(),Self::Error>{self.stop.store(true,Ordering::Relaxed);Ok(())}
}
pub struct Capture {
 latest:Latest,stop:Arc<AtomicBool>,error:Arc<Mutex<Option<String>>>,
}
impl Capture {
 pub fn start(handle:usize)->Self{
  let latest=Arc::new(Mutex::new(None));let stop=Arc::new(AtomicBool::new(false));let error=Arc::new(Mutex::new(None));
  let flags=(latest.clone(),stop.clone());let err=error.clone();let done=stop.clone();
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
 pub fn take_frame(&self)->Option<CapturedFrame>{self.latest.lock().ok()?.take()}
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
