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
    MFCreateAttributes(&mut a,2)?;
    a.unwrap()
   };
   attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING,1)?;
   attributes.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS,1)?;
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
  unsafe { if let Some(reader)=&self.reader { let value=windows::core::PROPVARIANT::from(timestamp); reader.SetCurrentPosition(&windows::core::GUID::zeroed(),&value)?; } } Ok(())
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

// Audio reader shares the worker's COM and Media Foundation lifetime.
struct VideoAudio {
 reader: IMFSourceReader,
 _stream: rodio::OutputStream,
 handle: rodio::OutputStreamHandle,
 sink: rodio::Sink,
 channels: u16,
 rate: u32,
 ended: bool,
}
impl VideoAudio {
 fn open(path: &std::path::Path) -> Result<Self> {
  unsafe {
   let reader=MFCreateSourceReaderFromURL(&HSTRING::from(path.to_string_lossy().as_ref()),None)?;
   reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32,false)?;
   let stream=MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
   reader.SetStreamSelection(stream,true)?;
   let ty=MFCreateMediaType()?;
   ty.SetGUID(&MF_MT_MAJOR_TYPE,&MFMediaType_Audio)?;
   ty.SetGUID(&MF_MT_SUBTYPE,&MFAudioFormat_PCM)?;
   ty.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE,16)?;
   reader.SetCurrentMediaType(stream,None,&ty)?;
   let current=reader.GetCurrentMediaType(stream)?;
   let channels=current.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)? as u16;
   let rate=current.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?;
   if channels==0 || rate==0 || current.GetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE)?!=16 {return Err(windows::core::Error::from_hresult(windows::core::HRESULT(0x80004005u32 as i32)));}
   let err=|_:String| windows::core::Error::from_hresult(windows::core::HRESULT(0x80004005u32 as i32));
   let (output,handle)=crate::audio::output_stream().map_err(err)?;
   let sink=rodio::Sink::try_new(&handle).map_err(|e|err(e.to_string()))?;
   sink.pause();
   Ok(Self{reader,_stream:output,handle,sink,channels,rate,ended:false})
  }
 }
 fn seek(&mut self,ts:i64)->Result<()> {
  unsafe { self.reader.SetCurrentPosition(&windows::core::GUID::zeroed(),&windows::core::PROPVARIANT::from(ts))?; }
  self.sink=rodio::Sink::try_new(&self.handle).map_err(|_|windows::core::Error::from_hresult(windows::core::HRESULT(0x80004005u32 as i32)))?;
  self.sink.pause();self.ended=false;Ok(())
 }
 fn fill(&mut self)->Result<()> {
  unsafe {
   for _ in 0..8 {
    if self.ended || self.sink.len()>=8 {break;}
    let mut sample=None;let mut flags=0;
    self.reader.ReadSample(MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32,0,None,Some(&mut flags),None,Some(&mut sample))?;
    if let Some(sample)=sample {
     let buffer=sample.ConvertToContiguousBuffer()?;let mut ptr=std::ptr::null_mut();let mut len=0;
     buffer.Lock(&mut ptr,None,Some(&mut len))?;
     let data=std::slice::from_raw_parts(ptr,len as usize).chunks_exact(2).map(|b|i16::from_le_bytes([b[0],b[1]])).collect::<Vec<_>>();
     buffer.Unlock()?;
     if !data.is_empty(){self.sink.append(rodio::buffer::SamplesBuffer::new(self.channels,self.rate,data));}
    }
    if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 !=0 {self.ended=true;}
   }
  }
  Ok(())
 }
}
use eframe::egui;
use std::{sync::{Arc,atomic::{AtomicBool,Ordering},mpsc},time::{Duration,Instant}};
enum Event { AudioUnavailable, Frame(u32,u32,i64,Vec<u8>), Duration(i64), End, Error(String) }
pub struct Playback {
 rx:mpsc::Receiver<Event>, stop:Arc<AtomicBool>, pause:Arc<AtomicBool>,
 volume:Arc<std::sync::atomic::AtomicU32>, pub paused:bool,pub ended:bool,pub looping:bool, repeat:Arc<AtomicBool>,pub status:String,pub position:f64,pub duration:f64, seek:Arc<std::sync::atomic::AtomicI64>, texture:Option<egui::TextureHandle>
}
impl Playback {
 pub fn start(path:std::path::PathBuf)->Self{
  let (tx,rx)=mpsc::sync_channel(1);
  let stop=Arc::new(AtomicBool::new(false));let pause=Arc::new(AtomicBool::new(false));
  let s=stop.clone();let p=pause.clone();let seek=Arc::new(std::sync::atomic::AtomicI64::new(-1));let target=seek.clone();
  let repeat=Arc::new(AtomicBool::new(false));let looping=repeat.clone();
  let volume=Arc::new(std::sync::atomic::AtomicU32::new(1.0f32.to_bits()));let gain=volume.clone();
  std::thread::spawn(move||{
   let run=||->Result<()>{
    let reader=VideoReader::open(&path)?;
    let _=tx.send(Event::Duration(reader.duration));
    let mut audio=VideoAudio::open(&path).ok();
    if audio.is_none(){let _=tx.try_send(Event::AudioUnavailable);}
    let mut anchor:Option<(i64,Instant)>=None;
    let mut paused_at=None;
    while !s.load(Ordering::Relaxed){
     while p.load(Ordering::Relaxed)&&!s.load(Ordering::Relaxed)&&target.load(Ordering::Relaxed)<0{
      if paused_at.is_none(){paused_at=Some(Instant::now());}
      if let Some(a)=&audio{a.sink.pause();a.sink.set_volume(f32::from_bits(gain.load(Ordering::Relaxed)));}
      std::thread::sleep(Duration::from_millis(10));
     }
     if let Some(t)=paused_at.take(){if let Some((_,clock))=&mut anchor{*clock+=t.elapsed();}}
     if s.load(Ordering::Relaxed){break;}
     let requested=target.swap(-1,Ordering::Relaxed);if requested>=0{reader.seek(requested)?;anchor=None;if let Some(a)=&mut audio{a.seek(requested)?;}}
     let Some((ts,mut bytes))=reader.read()? else{
      if let Some(a)=&mut audio{while !a.sink.empty()&&!s.load(Ordering::Relaxed)&&target.load(Ordering::Relaxed)<0{a.sink.set_volume(f32::from_bits(gain.load(Ordering::Relaxed)));if p.load(Ordering::Relaxed){a.sink.pause();}else{a.sink.play();}std::thread::sleep(Duration::from_millis(10));}}
      if s.load(Ordering::Relaxed){break;}
      if target.load(Ordering::Relaxed)>=0{continue;}
      if looping.load(Ordering::Relaxed){target.store(0,Ordering::Relaxed);continue;}
      p.store(true,Ordering::Relaxed);
      if tx.send(Event::End).is_err(){break;}
      continue;
     };
     if bytes.is_empty(){continue;}
     let (base,clock)=*anchor.get_or_insert_with(||(ts,Instant::now()));
     let deadline=clock+Duration::from_nanos(((ts-base).max(0) as u64).saturating_mul(100));
     loop {
      if s.load(Ordering::Relaxed)||target.load(Ordering::Relaxed)>=0{break;}
      if let Some(a)=&mut audio{
       a.sink.set_volume(f32::from_bits(gain.load(Ordering::Relaxed)));
       a.fill()?;
       if p.load(Ordering::Relaxed){a.sink.pause();}else{a.sink.play();}
      }
      if p.load(Ordering::Relaxed){if paused_at.is_none(){paused_at=Some(Instant::now());}break;}
      if Instant::now()>=deadline{break;}
      std::thread::sleep(Duration::from_millis(2));
     }
     if s.load(Ordering::Relaxed){break;}
     if target.load(Ordering::Relaxed)>=0{continue;}
     if !p.load(Ordering::Relaxed)&&Instant::now().saturating_duration_since(deadline)>Duration::from_millis(100){continue;}
     let w=reader.width as usize;let h=reader.height as usize;
     if w==0||h==0||bytes.len()!=w*h*4{continue;}
     let stride=w*4;
     for y in 0..h/2{let (top,bottom)=bytes.split_at_mut((h-1-y)*stride);top[y*stride..(y+1)*stride].swap_with_slice(&mut bottom[..stride]);}
     for px in bytes.chunks_exact_mut(4){px.swap(0,2);px[3]=255;}
     let mut event=Event::Frame(reader.width,reader.height,ts,bytes);
     loop {match tx.try_send(event){Ok(())=>break,Err(mpsc::TrySendError::Full(e))=>{if s.load(Ordering::Relaxed){return Ok(());}if target.load(Ordering::Relaxed)>=0{break;}event=e;std::thread::sleep(Duration::from_millis(5));},Err(mpsc::TrySendError::Disconnected(_))=>return Ok(())}}
    }
    Ok(())
   };
   if let Err(e)=run(){let _=tx.try_send(Event::Error(e.to_string()));}
  });
  Self{rx,stop,pause,volume,paused:false,ended:false,looping:false,repeat,position:0.0,duration:0.0,seek,status:"Đang phát video".into(),texture:None}
 }
 pub fn set_volume(&self,value:f32){self.volume.store(value.clamp(0.0,1.0).to_bits(),Ordering::Relaxed);}
 pub fn seek_to(&mut self, seconds:f64){self.ended=false;self.position=seconds;while self.rx.try_recv().is_ok(){} self.seek.store((seconds*10_000_000.0) as i64,Ordering::Relaxed);}
 pub fn set_loop(&mut self,value:bool){self.looping=value;self.repeat.store(value,Ordering::Relaxed);}
 pub fn replay(&mut self){self.ended=false;self.seek_to(0.0);self.paused=false;self.pause.store(false,Ordering::Relaxed);self.status="Đang phát video".into();}
 pub fn toggle(&mut self){if self.ended{self.replay();return;}self.paused=!self.paused;self.pause.store(self.paused,Ordering::Relaxed);}
 pub fn poll(&mut self,ctx:&egui::Context)->Option<egui::TextureHandle>{
  if self.ended{return None;}
  ctx.request_repaint_after(Duration::from_millis(if self.paused{50}else{10}));
  match self.rx.try_recv(){
   Ok(Event::AudioUnavailable)=>{self.status="Video không có âm thanh hoặc không mở được kênh tiếng".into();None},
   Ok(Event::Duration(d))=>{self.duration=d as f64/10_000_000.0;None},
   Ok(Event::Frame(w,h,ts,data))=>{self.position=ts as f64/10_000_000.0;
    let image=egui::ColorImage::from_rgba_unmultiplied([w as usize,h as usize],&data);
    if let Some(t)=&mut self.texture{t.set(image,egui::TextureOptions::LINEAR);}else{self.texture=Some(ctx.load_texture("video-live",image,egui::TextureOptions::LINEAR));}
    self.texture.clone()
   },
   Ok(Event::End)=>{self.ended=true;self.paused=true;self.status="Video đã kết thúc".into();None},
   Ok(Event::Error(e))=>{self.ended=true;self.paused=true;self.status=format!("Lỗi video: {e}");None},
   _=>None
  }
 }
}
impl Drop for Playback{fn drop(&mut self){self.stop.store(true,Ordering::Relaxed);}}

pub struct Thumbnail {rx:mpsc::Receiver<Option<egui::ColorImage>>,cancel:Arc<AtomicBool>}
impl Thumbnail {
 pub fn start(path:std::path::PathBuf)->Self{
  let (tx,rx)=mpsc::sync_channel(1);let cancel=Arc::new(AtomicBool::new(false));let stop=cancel.clone();
  std::thread::spawn(move||{
   let result=(||->Option<egui::ColorImage>{
    if stop.load(Ordering::Relaxed){return None;}
    let reader=VideoReader::open(&path).ok()?;
    for _ in 0..30{
     if stop.load(Ordering::Relaxed){return None;}
     let (_,bytes)=reader.read().ok()??;
     let w=reader.width as usize;let h=reader.height as usize;
     if w==0||h==0||w.checked_mul(h)?.checked_mul(4)?!=bytes.len(){continue;}
     let mut rgba=Vec::with_capacity(bytes.len());
     for row in bytes.chunks_exact(w*4).rev(){for px in row.chunks_exact(4){rgba.extend_from_slice(&[px[2],px[1],px[0],255]);}}
     let img=image::RgbaImage::from_raw(w as u32,h as u32,rgba)?;
     let img=image::DynamicImage::ImageRgba8(img).thumbnail(640,360).to_rgba8();
     return Some(egui::ColorImage::from_rgba_unmultiplied([img.width() as usize,img.height() as usize],img.as_raw()));
    }
    None
   })();
   let _=tx.send(result);
  });Self{rx,cancel}
 }
 pub fn poll(&self)->Option<Option<egui::ColorImage>>{match self.rx.try_recv(){Ok(v)=>Some(v),Err(mpsc::TryRecvError::Disconnected)=>Some(None),_=>None}}
}
impl Drop for Thumbnail{fn drop(&mut self){self.cancel.store(true,Ordering::Relaxed);}}
