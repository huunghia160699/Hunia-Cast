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

use windows::{core::Interface,Win32::{Foundation::HWND,Graphics::{
 Direct3D11::{ID3D11Texture2D,ID3D11RenderTargetView},
 Dxgi::{IDXGIDevice,IDXGIFactory2,IDXGISwapChain1,DXGI_SWAP_CHAIN_DESC1,DXGI_USAGE_RENDER_TARGET_OUTPUT,DXGI_SCALING_STRETCH,DXGI_SWAP_EFFECT_FLIP_DISCARD,DXGI_PRESENT,DXGI_SWAP_CHAIN_FLAG},
 Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM,DXGI_SAMPLE_DESC,DXGI_ALPHA_MODE_IGNORE},
}}};
/// Owns the swap chain for a caller-managed HWND. Use only on its render thread.
pub struct SwapOutput{
 renderer:RendererDevice,
 chain:IDXGISwapChain1,
 target:Option<ID3D11RenderTargetView>,
}
impl SwapOutput{
 pub fn new(hwnd:HWND,width:u32,height:u32)->windows::core::Result<Self>{
  let renderer=RendererDevice::new()?;
  unsafe{
   let dxgi:IDXGIDevice=renderer.device.cast()?;
   let adapter=dxgi.GetAdapter()?;
   let factory:IDXGIFactory2=adapter.GetParent()?;
   let desc=DXGI_SWAP_CHAIN_DESC1{Width:width.max(1),Height:height.max(1),Format:DXGI_FORMAT_B8G8R8A8_UNORM,SampleDesc:DXGI_SAMPLE_DESC{Count:1,Quality:0},BufferUsage:DXGI_USAGE_RENDER_TARGET_OUTPUT,BufferCount:2,Scaling:DXGI_SCALING_STRETCH,SwapEffect:DXGI_SWAP_EFFECT_FLIP_DISCARD,AlphaMode:DXGI_ALPHA_MODE_IGNORE,..Default::default()};
   let chain=factory.CreateSwapChainForHwnd(&renderer.device,hwnd,&desc,None,None)?;
   let mut output=Self{renderer,chain,target:None};
   output.rebuild_target()?;Ok(output)
  }
 }
 fn rebuild_target(&mut self)->windows::core::Result<()>{
  unsafe{
   let buffer:ID3D11Texture2D=self.chain.GetBuffer(0)?;
   let mut target=None;
   self.renderer.device.CreateRenderTargetView(&buffer,None,Some(&mut target))?;
   self.target=target;Ok(())
  }
 }
 // Reserved for the planned native D3D11 presentation path.
 #[allow(dead_code)]
 pub fn resize(&mut self,width:u32,height:u32)->windows::core::Result<()>{
  if width==0||height==0{return Ok(());}
  self.target=None;
  unsafe{
   self.renderer.context.ClearState();
   self.renderer.context.Flush();
   self.chain.ResizeBuffers(0,width,height,DXGI_FORMAT_B8G8R8A8_UNORM,DXGI_SWAP_CHAIN_FLAG(0))?;
  }
  self.rebuild_target()
 }
 pub fn clear_and_present(&self,rgba:[f32;4],vsync:bool)->windows::core::Result<()>{
  if let Some(target)=&self.target{
   unsafe{self.renderer.context.ClearRenderTargetView(target,&rgba);self.chain.Present(if vsync{1}else{0},DXGI_PRESENT(0)).ok()?;}
  }
  Ok(())
 }
}

impl SwapOutput{
 /// Upload an exact-size BGRA frame to the current swap-chain back buffer.
 /// Scaling and shader sampling are deliberately separate from this upload path.
 #[allow(dead_code)] // Reserved until the D3D11 frame upload path is connected.
 pub fn present_bgra(&self,width:u32,height:u32,pixels:&[u8],vsync:bool)->windows::core::Result<()>{
  let invalid=||windows::core::Error::from_hresult(windows::core::HRESULT(0x80070057u32 as i32));
  let pitch=width.checked_mul(4).ok_or_else(invalid)?;
  let size=(pitch as usize).checked_mul(height as usize).ok_or_else(invalid)?;
  if width==0||height==0||pixels.len()!=size{return Err(invalid());}
  unsafe{
   let buffer:ID3D11Texture2D=self.chain.GetBuffer(0)?;
   let mut desc=windows::Win32::Graphics::Direct3D11::D3D11_TEXTURE2D_DESC::default();
   buffer.GetDesc(&mut desc);
   if desc.Width!=width||desc.Height!=height{return Err(invalid());}
   self.renderer.context.UpdateSubresource(&buffer,0,None,pixels.as_ptr().cast(),pitch,0);
   self.chain.Present(if vsync{1}else{0},DXGI_PRESENT(0)).ok()?;
  }
  Ok(())
 }
}
