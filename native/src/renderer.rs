use windows::Win32::Graphics::{
 Direct3D::{D3D_DRIVER_TYPE,D3D_DRIVER_TYPE_HARDWARE,D3D_DRIVER_TYPE_WARP,D3D_FEATURE_LEVEL},
 Direct3D11::{D3D11CreateDevice,ID3D11Device,ID3D11DeviceContext,D3D11_CREATE_DEVICE_BGRA_SUPPORT,D3D11_SDK_VERSION},
};
use windows::Win32::Foundation::HMODULE;
pub struct RendererDevice{
 pub device:ID3D11Device,
 pub context:ID3D11DeviceContext,
 pub feature_level:D3D_FEATURE_LEVEL,
 pub hardware:bool,
}
impl RendererDevice{
 fn create(driver:D3D_DRIVER_TYPE,hardware:bool)->windows::core::Result<Self>{
  let mut device=None;let mut context=None;let mut level=D3D_FEATURE_LEVEL(0);
  unsafe{D3D11CreateDevice(None,driver,HMODULE::default(),D3D11_CREATE_DEVICE_BGRA_SUPPORT,None,D3D11_SDK_VERSION,Some(&mut device),Some(&mut level),Some(&mut context))?;}
  let missing=||windows::core::Error::from_hresult(windows::core::HRESULT(0x80004005u32 as i32));
  Ok(Self{device:device.ok_or_else(missing)?,context:context.ok_or_else(missing)?,feature_level:level,hardware})
 }
 pub fn new()->windows::core::Result<Self>{
  Self::create(D3D_DRIVER_TYPE_HARDWARE,true).or_else(|_|Self::create(D3D_DRIVER_TYPE_WARP,false))
 }
 pub fn describe(&self)->String{
  format!("Direct3D 11 · {} · Feature level {:x}",if self.hardware{"GPU phần cứng"}else{"WARP phần mềm"},self.feature_level.0)
 }
}
