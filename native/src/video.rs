use windows::{core::{HSTRING, Result}, Win32::{Media::MediaFoundation::*, System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED}}};

pub struct VideoReader {
 reader: Option<IMFSourceReader>,
 pub width: u32,
 pub height: u32,
 pub duration: i64,
}
impl VideoReader {
 pub fn open(path: &std::path::Path) -> Result<Self> {
  unsafe {
   CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
   if let Err(e)=MFStartup(MF_VERSION, MFSTARTUP_FULL) { CoUninitialize(); return Err(e); }
   let mut video=Self{reader:None,width:0,height:0,duration:0};
   let attributes= {
    let mut a=None;
    MFCreateAttributes(&mut a,1)?;
    a.unwrap()
   };
   attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING,1)?;
   let reader=MFCreateSourceReaderFromURL(&HSTRING::from(path.to_string_lossy().as_ref()),&attributes)?;
   reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32,false)?;
   let stream=MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
   reader.SetStreamSelection(stream,true)?;
   let ty=MFCreateMediaType()?;
   ty.SetGUID(&MF_MT_MAJOR_TYPE,&MFMediaType_Video)?;
   ty.SetGUID(&MF_MT_SUBTYPE,&MFVideoFormat_RGB32)?;
   reader.SetCurrentMediaType(stream,None,&ty)?;
   let current=reader.GetCurrentMediaType(stream)?;
   let size=current.GetUINT64(&MF_MT_FRAME_SIZE)?;
   video.width=(size>>32) as u32;video.height=size as u32;
   video.duration=reader.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32,&MF_PD_DURATION).ok().and_then(|v|u64::try_from(&v).ok()).unwrap_or(0) as i64;
   video.reader=Some(reader);
   Ok(video)
  }
 }
 pub fn seek(&self, timestamp:i64)->Result<()> {
  unsafe { if let Some(reader)=&self.reader { let value=windows::Win32::System::Com::StructuredStorage::PROPVARIANT::from(timestamp); reader.SetCurrentPosition(&windows::core::GUID::zeroed(),&value)?; } } Ok(())
 }
 pub fn read(&self)->Result<Option<(i64,Vec<u8>)>>{
  unsafe{
   let Some(reader)=&self.reader else{return Ok(None)};
   let mut sample=None;let mut flags=0;let mut timestamp=0;
   reader.ReadSample(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,0,None,Some(&mut flags),Some(&mut timestamp),Some(&mut sample))?;
   if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0{return Ok(None);}
   let Some(sample)=sample else{return Ok(Some((timestamp,Vec::new())))};
   let buffer=sample.ConvertToContiguousBuffer()?;
   let mut ptr=std::ptr::null_mut();let mut len=0;
   buffer.Lock(&mut ptr,None,Some(&mut len))?;
   let bytes=std::slice::from_raw_parts(ptr,len as usize).to_vec();
   buffer.Unlock()?;
   Ok(Some((timestamp,bytes)))
  }
 }
}
impl Drop for VideoReader{
 fn drop(&mut self){self.reader.take();unsafe{let _=MFShutdown();CoUninitialize();}}
}

use eframe::egui;
use std::{sync::{Arc,atomic::{AtomicBool,Ordering},mpsc},time::{Duration,Instant}};
enum Event { Frame(u32,u32,i64,Vec<u8>), Duration(i64), End, Error(String) }
pub struct Playback {
 rx:mpsc::Receiver<Event>, stop:Arc<AtomicBool>, pause:Arc<AtomicBool>,
 pub paused:bool,pub status:String,pub position:f64,pub duration:f64, seek:Arc<std::sync::atomic::AtomicI64>, texture:Option<egui::TextureHandle>
}
impl Playback {
 pub fn start(path:std::path::PathBuf)->Self{
  let (tx,rx)=mpsc::sync_channel(2);
  let stop=Arc::new(AtomicBool::new(false));let pause=Arc::new(AtomicBool::new(false));
  let s=stop.clone();let p=pause.clone();let seek=Arc::new(std::sync::atomic::AtomicI64::new(-1));let target=seek.clone();
  std::thread::spawn(move||{
   let run=||->Result<()>{
    let reader=VideoReader::open(&path)?;
    let _=tx.send(Event::Duration(reader.duration));
    let mut previous:Option<i64>=None;
    while !s.load(Ordering::Relaxed){
     while p.load(Ordering::Relaxed)&&!s.load(Ordering::Relaxed)&&target.load(Ordering::Relaxed)<0{std::thread::sleep(Duration::from_millis(15));}
     if s.load(Ordering::Relaxed){break;}
     let requested=target.swap(-1,Ordering::Relaxed);if requested>=0{reader.seek(requested)?;previous=None;}
     let Some((ts,bytes))=reader.read()? else{let _=tx.try_send(Event::End);break;};
     if bytes.is_empty(){continue;}
     if let Some(last)=previous {
      let wait=Duration::from_nanos(((ts-last).max(0) as u64).saturating_mul(100)).min(Duration::from_secs(1));
      let start=Instant::now();
      while start.elapsed()<wait&&!s.load(Ordering::Relaxed){std::thread::sleep(Duration::from_millis(2));}
     }
     previous=Some(ts);
     let w=reader.width as usize;let h=reader.height as usize;
     if w==0||h==0||bytes.len()!=w*h*4{continue;}
     let mut rgba=Vec::with_capacity(bytes.len());
     for row in bytes.chunks_exact(w*4).rev(){for px in row.chunks_exact(4){rgba.extend_from_slice(&[px[2],px[1],px[0],255]);}}
     let mut event=Event::Frame(reader.width,reader.height,ts,rgba);
     loop {match tx.try_send(event){Ok(())=>break,Err(mpsc::TrySendError::Full(e))=>{if s.load(Ordering::Relaxed){return Ok(());}if target.load(Ordering::Relaxed)>=0{break;}event=e;std::thread::sleep(Duration::from_millis(5));},Err(mpsc::TrySendError::Disconnected(_))=>return Ok(())}}
    }
    Ok(())
   };
   if let Err(e)=run(){let _=tx.try_send(Event::Error(e.to_string()));}
  });
  Self{rx,stop,pause,paused:false,position:0.0,duration:0.0,seek,status:"Đang phát video (chưa có âm thanh)".into(),texture:None}
 }
 pub fn seek_to(&mut self, seconds:f64){self.position=seconds;while self.rx.try_recv().is_ok(){} self.seek.store((seconds*10_000_000.0) as i64,Ordering::Relaxed);}
 pub fn toggle(&mut self){self.paused=!self.paused;self.pause.store(self.paused,Ordering::Relaxed);}
 pub fn poll(&mut self,ctx:&egui::Context)->Option<egui::TextureHandle>{
  ctx.request_repaint_after(Duration::from_millis(10));
  if self.paused{return None;}
  match self.rx.try_recv(){
   Ok(Event::Duration(d))=>{self.duration=d as f64/10_000_000.0;None},
   Ok(Event::Frame(w,h,ts,data))=>{self.position=ts as f64/10_000_000.0;
    let image=egui::ColorImage::from_rgba_unmultiplied([w as usize,h as usize],&data);
    if let Some(t)=&mut self.texture{t.set(image,egui::TextureOptions::LINEAR);}else{self.texture=Some(ctx.load_texture("video-live",image,egui::TextureOptions::LINEAR));}
    self.texture.clone()
   },
   Ok(Event::End)=>{self.status="Video đã kết thúc".into();None},
   Ok(Event::Error(e))=>{self.status=format!("Lỗi video: {e}");None},
   _=>None
  }
 }
}
impl Drop for Playback{fn drop(&mut self){self.stop.store(true,Ordering::Relaxed);}}
