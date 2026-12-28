//! Native PowerPoint automation. Keep all COM objects on their owning STA thread.
use windows::{core::{GUID, PCWSTR, Result, VARIANT, BSTR, IUnknown, Interface}, Win32::System::Com::{
    CoInitializeEx, CoUninitialize, CLSIDFromProgID, CoCreateInstance,
    IDispatch, DISPPARAMS, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_FLAGS, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED,
}};

pub struct PowerPoint {
    application: Option<IDispatch>,
    presentation: Option<IDispatch>,
    view: Option<IDispatch>,
    window: Option<IDispatch>,
}
impl PowerPoint {
    pub fn connect() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let mut session = Self { application: None, presentation: None, view: None, window: None };
            let clsid: GUID = CLSIDFromProgID(PCWSTR(windows::core::w!("PowerPoint.Application").as_ptr()))?;
            let application: IDispatch = CoCreateInstance(&clsid, None, CLSCTX_LOCAL_SERVER)?;
            session.application = Some(application);
            Ok(session)
        }
    }
    pub fn open(&mut self, path: &std::path::Path) -> Result<()> {
        let app = self.application.as_ref().unwrap();
        let presentations = object(app, "Presentations", DISPATCH_PROPERTYGET, vec![])?;
        // COM positional arguments are reversed: WithWindow, Untitled, ReadOnly, FileName.
        let presentation = object(&presentations, "Open", DISPATCH_METHOD, vec![
            VARIANT::from(0i32), VARIANT::from(0i32), VARIANT::from(-1i32),
            VARIANT::from(BSTR::from(path.to_string_lossy().as_ref())),
        ])?;
        self.presentation = Some(presentation);
        Ok(())
    }
    pub fn run(&mut self) -> Result<()> {
        let presentation = self.presentation.as_ref().unwrap();
        let settings = object(presentation, "SlideShowSettings", DISPATCH_PROPERTYGET, vec![])?;
        let window = object(&settings, "Run", DISPATCH_METHOD, vec![])?;
        self.view = Some(object(&window, "View", DISPATCH_PROPERTYGET, vec![])?);
        self.window = Some(window);
        Ok(())
    }
    pub fn place(&self,x:i32,y:i32,w:i32,h:i32)->Result<()> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos, IsWindow, SWP_NOACTIVATE, SWP_NOZORDER};
        let error=||windows::core::Error::from_hresult(windows::core::HRESULT(0x80004005u32 as i32));
        let window=self.window.as_ref().ok_or_else(error)?;
        let value=invoke(window,"HWND",DISPATCH_PROPERTYGET,vec![])?;
        let raw=i64::try_from(&value).or_else(|_|i32::try_from(&value).map(i64::from))?;
        let hwnd=raw as usize as windows_sys::Win32::Foundation::HWND;
        unsafe {
            if IsWindow(hwnd)==0 || SetWindowPos(hwnd,std::ptr::null_mut(),x,y,w,h,SWP_NOACTIVATE|SWP_NOZORDER)==0 {return Err(error());}
        }
        Ok(())
    }
    pub fn hwnd(&self)->Result<usize>{
        let window=self.window.as_ref().ok_or_else(||windows::core::Error::from_hresult(windows::core::HRESULT(0x80004005u32 as i32)))?;
        let value=invoke(window,"HWND",DISPATCH_PROPERTYGET,vec![])?;
        Ok(i64::try_from(&value).or_else(|_|i32::try_from(&value).map(i64::from))? as usize)
    }
    pub fn slide_info(&self)->Result<(i32,i32)>{
        let view=self.view.as_ref().ok_or_else(||windows::core::Error::from_hresult(windows::core::HRESULT(0x80004005u32 as i32)))?;
        let presentation=self.presentation.as_ref().ok_or_else(||windows::core::Error::from_hresult(windows::core::HRESULT(0x80004005u32 as i32)))?;
        let slides=object(presentation,"Slides",DISPATCH_PROPERTYGET,vec![])?;
        let slide=object(view,"Slide",DISPATCH_PROPERTYGET,vec![])?;
        Ok((i32::try_from(&invoke(&slide,"SlideIndex",DISPATCH_PROPERTYGET,vec![])?)?,i32::try_from(&invoke(&slides,"Count",DISPATCH_PROPERTYGET,vec![])?)?))
    }
    pub fn goto(&self,index:i32)->Result<()>{
        if let Some(view)=&self.view{invoke(view,"GotoSlide",DISPATCH_METHOD,vec![VARIANT::from(-1i32),VARIANT::from(index)])?;}Ok(())
    }
    pub fn blackout(&self,black:bool)->Result<()>{
        use windows::Win32::System::Com::DISPATCH_PROPERTYPUT;
        if let Some(view)=&self.view{
            let name:Vec<u16>="State".encode_utf16().chain(Some(0)).collect();
            let ptr=PCWSTR(name.as_ptr());let mut id=0;let mut named=-3i32;
            let mut value=VARIANT::from(if black{3i32}else{1i32});
            unsafe{
                view.GetIDsOfNames(&GUID::zeroed(),&ptr,1,0x0409,&mut id)?;
                let params=DISPPARAMS{rgvarg:&mut value,rgdispidNamedArgs:&mut named,cArgs:1,cNamedArgs:1};
                view.Invoke(id,&GUID::zeroed(),0x0409,DISPATCH_PROPERTYPUT,&params,None,None,None)?;
            }
        }Ok(())
    }
    pub fn next(&self) -> Result<()> { self.command("Next") }
    pub fn previous(&self) -> Result<()> { self.command("Previous") }
    fn command(&self, name: &str) -> Result<()> {
        if let Some(view) = &self.view { invoke(view,name,DISPATCH_METHOD,vec![])?; }
        Ok(())
    }
    // Retained for future PowerPoint COM integration.
    #[allow(dead_code)]
    pub fn application(&self) -> Option<&IDispatch> {
        self.application.as_ref()
    }
}
impl Drop for PowerPoint {
    fn drop(&mut self) {
        let _ = self.command("Exit");
        self.view.take();
        self.window.take();
        if let Some(p) = self.presentation.take() { let _ = invoke(&p,"Close",DISPATCH_METHOD,vec![]); }
        self.application.take();
        unsafe { CoUninitialize(); }
    }
}

fn invoke(target:&IDispatch,name:&str,flags:DISPATCH_FLAGS,mut args:Vec<VARIANT>)->Result<VARIANT>{
    let name:Vec<u16>=name.encode_utf16().chain(Some(0)).collect();
    let ptr=PCWSTR(name.as_ptr());
    let mut id=0;
    let mut result=VARIANT::default();
    unsafe {
        target.GetIDsOfNames(&GUID::zeroed(),&ptr,1,0x0409,&mut id)?;
        let params=DISPPARAMS{rgvarg:args.as_mut_ptr(),rgdispidNamedArgs:std::ptr::null_mut(),cArgs:args.len() as u32,cNamedArgs:0};
        target.Invoke(id,&GUID::zeroed(),0x0409,flags,&params,Some(&mut result),None,None)?;
    }
    Ok(result)
}
fn object(target:&IDispatch,name:&str,flags:DISPATCH_FLAGS,args:Vec<VARIANT>)->Result<IDispatch>{
    let value=invoke(target,name,flags,args)?;
    let unknown=IUnknown::try_from(&value)?;
    unknown.cast()
}

pub struct Thumbnail {rx:std::sync::mpsc::Receiver<Option<eframe::egui::ColorImage>>}
impl Thumbnail {
 pub fn start(path:std::path::PathBuf)->Self{
  let (tx,rx)=std::sync::mpsc::sync_channel(1);
  std::thread::spawn(move||{
   static SERIAL:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
   let temp=std::env::temp_dir().join(format!("hunia-ppt-{}-{}.png",std::process::id(),SERIAL.fetch_add(1,std::sync::atomic::Ordering::Relaxed)));
   let result=(||->Option<eframe::egui::ColorImage>{
    let mut session=PowerPoint::connect().ok()?;
    // Open an untitled copy, never the live presentation itself.
    let presentations=object(session.application.as_ref()?,"Presentations",DISPATCH_PROPERTYGET,vec![]).ok()?;
    session.presentation=Some(object(&presentations,"Open",DISPATCH_METHOD,vec![VARIANT::from(0i32),VARIANT::from(-1i32),VARIANT::from(-1i32),VARIANT::from(BSTR::from(path.to_string_lossy().as_ref()))]).ok()?);
    let slides=object(session.presentation.as_ref()?,"Slides",DISPATCH_PROPERTYGET,vec![]).ok()?;
    let slide=object(&slides,"Item",DISPATCH_METHOD|DISPATCH_PROPERTYGET,vec![VARIANT::from(1i32)]).ok()?;
    invoke(&slide,"Export",DISPATCH_METHOD,vec![VARIANT::from(640i32),VARIANT::from(BSTR::from("PNG")),VARIANT::from(BSTR::from(temp.to_string_lossy().as_ref()))]).ok()?;
    let img=image::open(&temp).ok()?.thumbnail(640,480).to_rgba8();
    Some(eframe::egui::ColorImage::from_rgba_unmultiplied([img.width() as usize,img.height() as usize],img.as_raw()))
   })();
   let _=std::fs::remove_file(temp);let _=tx.send(result);
  });Self{rx}
 }
 pub fn poll(&self)->Option<Option<eframe::egui::ColorImage>>{match self.rx.try_recv(){Ok(v)=>Some(v),Err(std::sync::mpsc::TryRecvError::Disconnected)=>Some(None),_=>None}}
}
