//! Native PowerPoint automation. Keep all COM objects on their owning STA thread.
use windows::{core::{GUID, PCWSTR, Result}, Win32::System::Com::{
    CoInitializeEx, CoUninitialize, CLSIDFromProgID, CoCreateInstance,
    IDispatch, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED,
}};

pub struct PowerPoint {
    application: Option<IDispatch>,
}
impl PowerPoint {
    pub fn connect() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let mut session = Self { application: None };
            let clsid: GUID = CLSIDFromProgID(PCWSTR(windows::core::w!("PowerPoint.Application").as_ptr()))?;
            let application: IDispatch = CoCreateInstance(&clsid, None, CLSCTX_LOCAL_SERVER)?;
            session.application = Some(application);
            Ok(session)
        }
    }
    pub fn application(&self) -> Option<&IDispatch> {
        self.application.as_ref()
    }
}
impl Drop for PowerPoint {
    fn drop(&mut self) {
        self.application.take();
        unsafe { CoUninitialize(); }
    }
}
