use rodio::cpal::traits::{HostTrait,DeviceTrait};
static DEVICE:std::sync::Mutex<Option<String>>=std::sync::Mutex::new(None);
pub fn devices()->Vec<String>{
 rodio::cpal::default_host().output_devices().map(|items|items.filter_map(|d|d.name().ok()).collect()).unwrap_or_default()
}
pub fn set_device(name:Option<String>){if let Ok(mut d)=DEVICE.lock(){*d=name;}}
pub fn output_stream()->Result<(rodio::OutputStream,rodio::OutputStreamHandle),String>{
 let selected=DEVICE.lock().ok().and_then(|d|d.clone());
 if let Some(name)=selected{
  let host=rodio::cpal::default_host();
  if let Ok(mut devices)=host.output_devices(){if let Some(device)=devices.find(|d|d.name().ok().as_deref()==Some(name.as_str())){
   if let Ok(stream)=rodio::OutputStream::try_from_device(&device){return Ok(stream);}
  }}
 }
 rodio::OutputStream::try_default().map_err(|e|e.to_string())
}
use rodio::{Decoder,OutputStream,OutputStreamHandle,Sink,Source};
use std::{path::Path,io::BufReader,fs::File,time::{Instant,Duration}};
struct Track{sink:Sink,gain:f32,duration:Option<Duration>,looping:bool}
pub struct Audio {
 background:Option<Track>, quick:Option<Track>, outgoing:Option<Track>,
 handle:OutputStreamHandle, _stream:OutputStream,
 pub master:f32,pub music:f32,pub effects:f32,pub loop_music:bool,pub duck:bool,
 tick:Instant, duck_gain:f32,
}
impl Audio {
 pub fn new()->Result<Self,String>{
  let (stream,handle)=output_stream()?;
  Ok(Self{_stream:stream,handle,background:None,quick:None,outgoing:None,master:1.0,music:0.7,effects:1.0,loop_music:false,duck:false,tick:Instant::now(),duck_gain:1.0})
 }
 pub fn play(&mut self,path:&Path,quick:bool)->Result<(),String>{
  let source=Decoder::new(BufReader::new(File::open(path).map_err(|e|e.to_string())?)).map_err(|e|e.to_string())?;
  let sink=Sink::try_new(&self.handle).map_err(|e|e.to_string())?;
  if quick{
   let duration=source.total_duration();
   sink.set_volume(self.master*self.effects);sink.append(source);sink.play();
   self.quick=Some(Track{sink,gain:1.0,duration,looping:false});
  }
  else{
   // A new track without an outgoing track must be audible immediately.
   let crossfade=self.background.as_ref().is_some_and(|t|!t.sink.is_paused()&&!t.sink.empty());
   let gain=if crossfade{0.0}else{1.0};
   sink.set_volume(self.master*self.music*self.duck_gain*gain);
   let duration=source.total_duration();
   let looping=self.loop_music;
   if self.loop_music{sink.append(source.repeat_infinite());}else{sink.append(source);}
   self.outgoing=self.background.take().filter(|t|!t.sink.is_paused()&&!t.sink.empty());
   sink.play();
   self.background=Some(Track{sink,gain,duration,looping});
   self.tick=Instant::now();
  }
  Ok(())
 }
 pub fn stop(&mut self,quick:bool){if quick{self.quick=None;}else{self.outgoing=self.background.take().filter(|t|!t.sink.is_paused()&&!t.sink.empty());self.tick=Instant::now();}}
 // Both channels expose actual playback state and accept the same transport operations.
 fn track(&self,quick:bool)->Option<&Track>{
  (if quick{self.quick.as_ref()}else{self.background.as_ref()}).filter(|t|!t.sink.empty())
 }
 pub fn toggle(&self,quick:bool){
  if let Some(t)=self.track(quick){if t.sink.is_paused(){t.sink.play();}else{t.sink.pause();}}
 }
 pub fn transport(&self,quick:bool)->Option<(bool,f32,f32,bool)>{
  let track=self.track(quick)?;
  let duration=track.duration.map(|d|d.as_secs_f32()).unwrap_or(0.0);
  let mut position=track.sink.get_pos().as_secs_f32();
  if duration>0.0{position=if track.looping{position%duration}else{position.min(duration)};}
  Some((!track.sink.is_paused(),position,duration,duration>0.0&&!track.looping))
 }
 pub fn toggle_music(&self){self.toggle(false);}
 pub fn seek_music(&self,seconds:f32)->Result<(),String>{self.seek(false,seconds)}
 pub fn music_transport(&self)->Option<(bool,f32,f32,bool)>{self.transport(false)}
 pub fn seek(&self,quick:bool,seconds:f32)->Result<(),String>{
  let track=self.track(quick).ok_or_else(||"Chưa có âm thanh".to_string())?;
  let duration=track.duration.ok_or_else(||"Tệp không có thời lượng xác định".to_string())?.as_secs_f32();
  if track.looping||!seconds.is_finite(){return Err("Không thể tua nguồn này".into());}
  track.sink.try_seek(Duration::from_secs_f32(seconds.clamp(0.0,duration))).map_err(|e|e.to_string())
 }
 pub fn has_effect(&self)->bool{self.track(true).is_some()}
 pub fn apply(&mut self){
  let dt=self.tick.elapsed().as_secs_f32().min(0.1);self.tick=Instant::now();
  if self.quick.as_ref().is_some_and(|t|t.sink.empty()){self.quick=None;}
  if self.background.as_ref().is_some_and(|t|t.sink.empty()){self.background=None;}
  let target=if self.duck&&self.track(true).is_some_and(|t|!t.sink.is_paused())&&self.effects>0.0{0.35}else{1.0};
  let step=dt/0.25;
  self.duck_gain+= (target-self.duck_gain).clamp(-step,step);
  let base=self.master*self.music*self.duck_gain;
  if let Some(t)=&mut self.background{t.gain=(t.gain+dt/0.4).min(1.0);t.sink.set_volume(base*t.gain);}
  if let Some(t)=&mut self.outgoing{t.gain=(t.gain-dt/0.4).max(0.0);t.sink.set_volume(base*t.gain);}
  if self.outgoing.as_ref().is_some_and(|t|t.gain<=0.0||t.sink.empty()){self.outgoing=None;}
  if let Some(t)=&self.quick{t.sink.set_volume(self.master*self.effects);}
 }
 pub fn tick_ui(&mut self,ctx:&eframe::egui::Context){
  self.apply();
  if self.background.is_some()||self.outgoing.is_some()||self.quick.is_some(){ctx.request_repaint_after(Duration::from_millis(20));}
 }
}
