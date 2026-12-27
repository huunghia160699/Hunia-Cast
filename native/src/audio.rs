use rodio::{Decoder,OutputStream,OutputStreamHandle,Sink};
use std::{path::Path,io::BufReader,fs::File};
pub struct Audio {
 _stream:OutputStream, handle:OutputStreamHandle,
 background:Option<Sink>, quick:Option<Sink>,
 pub master:f32,pub music:f32,pub effects:f32,
}
impl Audio {
 pub fn new()->Result<Self,String>{
  let (stream,handle)=OutputStream::try_default().map_err(|e|e.to_string())?;
  Ok(Self{_stream:stream,handle,background:None,quick:None,master:1.0,music:0.7,effects:1.0})
 }
 pub fn play(&mut self,path:&Path,quick:bool)->Result<(),String>{
  let source=Decoder::new(BufReader::new(File::open(path).map_err(|e|e.to_string())?)).map_err(|e|e.to_string())?;
  let sink=Sink::try_new(&self.handle).map_err(|e|e.to_string())?;
  sink.set_volume(self.master*if quick{self.effects}else{self.music});
  sink.append(source);
  if quick{self.quick=Some(sink);}else{self.background=Some(sink);}
  Ok(())
 }
 pub fn stop(&mut self,quick:bool){if quick{self.quick=None;}else{self.background=None;}}
 pub fn toggle_music(&self){if let Some(s)=&self.background{if s.is_paused(){s.play();}else{s.pause();}}}
 pub fn apply(&self){if let Some(s)=&self.background{s.set_volume(self.master*self.music);}if let Some(s)=&self.quick{s.set_volume(self.master*self.effects);}}
}
