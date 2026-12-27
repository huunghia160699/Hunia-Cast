use windows::{core::{HSTRING, Result}, Win32::{Media::MediaFoundation::*, System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED}}};

pub struct VideoReader {
 reader: Option<IMFSourceReader>,
 pub width: u32,
 pub height: u32,
}
impl VideoReader {
 pub fn open(path: &std::path::Path) -> Result<Self> {
  unsafe {
   CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
   if let Err(e)=MFStartup(MF_VERSION, MFSTARTUP_FULL) { CoUninitialize(); return Err(e); }
   let mut video=Self{reader:None,width:0,height:0};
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
   video.reader=Some(reader);
   Ok(video)
  }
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
