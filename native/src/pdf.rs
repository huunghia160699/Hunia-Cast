use std::{path::PathBuf,sync::mpsc::{self,Receiver}};
use windows::{core::{HSTRING,Result},Data::Pdf::{PdfDocument,PdfPageRenderOptions},Storage::{StorageFile,Streams::{InMemoryRandomAccessStream,DataReader}}};
pub struct Page {pub index:u32,pub count:u32,pub image:egui::ColorImage}
pub struct Pdf {rx:Receiver<std::result::Result<Page,String>>}
impl Pdf {
 pub fn render(path:PathBuf,index:u32)->Self{
  let (tx,rx)=mpsc::sync_channel(1);
  std::thread::spawn(move||{
   let result=render_page(path,index).map_err(|e|e.to_string());
   let _=tx.send(result);
  });
  Self{rx}
 }
 pub fn poll(&self)->Option<std::result::Result<Page,String>>{
  match self.rx.try_recv(){Ok(v)=>Some(v),Err(mpsc::TryRecvError::Empty)=>None,Err(mpsc::TryRecvError::Disconnected)=>Some(Err("PDF worker stopped".into()))}
 }
}
fn render_page(path:PathBuf,index:u32)->Result<Page>{
 let file=StorageFile::GetFileFromPathAsync(&HSTRING::from(path.to_string_lossy().as_ref()))?.get()?;
 let doc=PdfDocument::LoadFromFileAsync(&file)?.get()?;
 let count=doc.PageCount()?;
 if count==0{return Err(windows::core::Error::from_hresult(windows::core::HRESULT(0x80004005u32 as i32)));}
 let index=index.min(count-1);
 let page=doc.GetPage(index)?;
 let size=page.Size()?;
 let scale=(1920.0/size.Width).min(1080.0/size.Height);
 let opts=PdfPageRenderOptions::new()?;
 opts.SetDestinationWidth((size.Width*scale).max(1.0) as u32)?;
 opts.SetDestinationHeight((size.Height*scale).max(1.0) as u32)?;
 let stream=InMemoryRandomAccessStream::new()?;
 page.RenderWithOptionsToStreamAsync(&stream,&opts)?.get()?;
 let len=stream.Size()?;
 if len>64*1024*1024{return Err(windows::core::Error::from_hresult(windows::core::HRESULT(0x8007000Eu32 as i32)));}
 let input=stream.GetInputStreamAt(0)?;
 let reader=DataReader::CreateDataReader(&input)?;
 reader.LoadAsync(len as u32)?.get()?;
 let mut bytes=vec![0u8;len as usize];reader.ReadBytes(&mut bytes)?;
 let img=image::load_from_memory(&bytes).map_err(|e|windows::core::Error::new(windows::core::HRESULT(0x80004005u32 as i32),e.to_string()))?.to_rgba8();
 Ok(Page{index,count,image:egui::ColorImage::from_rgba_unmultiplied([img.width() as usize,img.height() as usize],img.as_raw())})
}
use eframe::egui;
