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
    pub fn next(&self) -> Result<()> { self.command("Next") }
    pub fn previous(&self) -> Result<()> { self.command("Previous") }
    fn command(&self, name: &str) -> Result<()> {
        if let Some(view) = &self.view { invoke(view,name,DISPATCH_METHOD,vec![])?; }
        Ok(())
    }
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
