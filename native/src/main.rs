#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod updater;
use eframe::egui;
mod audio;
mod soundboard;
#[cfg(windows)] mod video;
#[cfg(windows)] mod powerpoint;
#[cfg(windows)] mod capture;
#[cfg(windows)] mod renderer;
#[cfg(windows)] mod projection_window;
#[cfg(windows)] mod pdf;
use serde::{Serialize, Deserialize};
use std::path::PathBuf;
#[derive(Clone, Serialize, Deserialize)]
struct Cue { path: PathBuf, name: String }
#[derive(Clone, Default, Serialize, Deserialize)]
struct SourceLibrary { entries: Vec<Cue> }
#[derive(Clone, Serialize, Deserialize)]
struct Scenario {name:String, cues:Vec<Cue>}
#[derive(Default, Serialize, Deserialize)]
struct ScenarioBook {active:usize, entries:Vec<Scenario>}
#[derive(Clone,Copy,Default,PartialEq,Eq,Serialize,Deserialize)]
enum FitMode{#[default] Fit,Fill,Stretch}
#[derive(Clone,Copy,Default,PartialEq,Eq,Serialize,Deserialize)]
enum Transition{#[default] Cut,Fade,Dissolve}
#[derive(Default)]
struct Cast { orientation:u8, #[cfg(windows)] d3d_test:Option<projection_window::ProjectionWindow>, renderer_status:String, resource_system:Option<sysinfo::System>,resource_tick:Option<std::time::Instant>,resource_ram:u64,resource_peak:u64,resource_cpu:f32, perf_tick:Option<std::time::Instant>,perf_frames:u64,perf_fps:f32, update_download:Option<std::sync::mpsc::Receiver<updater::DownloadEvent>>,update_ready:Option<tempfile::TempPath>,update_progress:(u64,Option<u64>), update_check:Option<std::sync::mpsc::Receiver<Result<String,String>>>,update_status:String, audio_device:Option<String>, capture_fps:u32,transition_ms:u32, settings_open:bool, #[cfg(windows)] ppt_live_capture:Option<capture::Capture>, #[cfg(windows)] ppt_live_texture:Option<egui::TextureHandle>, ppt_page:i32,ppt_count:i32,ppt_poll:Option<std::time::Instant>, awaiting_frame:bool, load_started:Option<std::time::Instant>, last_logged_status:String, transition:Transition, transition_start:Option<std::time::Instant>, previous:Option<egui::TextureHandle>, fit_mode:FitMode, monitor_tick:Option<std::time::Instant>, audio: Option<audio::Audio>, soundboard: soundboard::Soundboard, files: Vec<Cue>, library: SourceLibrary, library_open: bool, book:ScenarioBook, website_url:String, interactive_preview:bool, #[cfg(windows)] browser_pending:Option<(std::time::Instant,Vec<usize>)>, drag_cue:Option<usize>, project_requested:bool, selected: Option<usize>, widescreen: bool, query: String, preview: Option<egui::TextureHandle>, preview_path: Option<PathBuf>, status: String, live: Option<egui::TextureHandle>, output_open: bool, blackout: bool, test: bool, monitors: Vec<Monitor>, monitor: usize, full: bool, #[cfg(windows)] player: Option<video::Playback>, #[cfg(windows)] ppt: Option<powerpoint::PowerPoint>, #[cfg(windows)] windows: Vec<capture::WindowSource>, #[cfg(windows)] selected_window: Option<usize>, #[cfg(windows)] capture: Option<capture::Capture>, #[cfg(windows)] capture_texture: Option<egui::TextureHandle>, #[cfg(windows)] pdf_job: Option<pdf::Pdf>, #[cfg(windows)] pdf_path: Option<PathBuf>, pdf_index: u32, pdf_count: u32, #[cfg(windows)] preview_pdf: Option<pdf::Pdf>, #[cfg(windows)] preview_video: Option<video::Thumbnail>, thumbnail_cache: Vec<(PathBuf,egui::TextureHandle)>, #[cfg(windows)] preview_ppt:Option<powerpoint::Thumbnail>, #[cfg(windows)] preview_capture:Option<capture::Capture>, #[cfg(windows)] preview_handle:Option<usize>, #[cfg(windows)] window_preview_texture:Option<egui::TextureHandle>, #[cfg(windows)] program_handle:Option<usize>, #[cfg(windows)] preview_tick:Option<std::time::Instant> }
#[derive(Serialize,Deserialize)]
#[serde(default)]
struct Preferences{orientation:u8,audio_device:Option<String>,capture_fps:u32,transition_ms:u32,widescreen:bool,fit:FitMode,transition:Transition,full:bool,display:Option<(i32,i32,i32,i32)>}
impl Default for Preferences{fn default()->Self{Self{orientation:0,audio_device:None,capture_fps:30,transition_ms:300,widescreen:true,fit:FitMode::Fit,transition:Transition::Cut,full:true,display:None}}}
impl Cast {
 fn prefs_path()->PathBuf{Self::state_path().with_file_name("preferences.json")}
 fn save_prefs(&mut self){
  let prefs=Preferences{orientation:self.orientation,audio_device:self.audio_device.clone(),capture_fps:self.capture_fps,transition_ms:self.transition_ms,widescreen:self.widescreen,fit:self.fit_mode,transition:self.transition,full:self.full,display:self.monitors.get(self.monitor).filter(|m|!m.primary).map(|m|(m.x,m.y,m.w,m.h))};
  if let Err(e)=save_json(&Self::prefs_path(),&prefs){self.status=format!("Lỗi lưu cài đặt: {e}");}
 }

 fn accept_frame(&mut self,frame:egui::TextureHandle){
  if self.awaiting_frame{self.previous=if self.transition!=Transition::Cut&&!self.blackout&&!self.test{self.live.clone()}else{None};self.transition_start=self.previous.as_ref().map(|_|std::time::Instant::now());self.awaiting_frame=false;self.load_started=None;self.blackout=false;self.test=false;}
  self.live=Some(frame);
 }
 fn state_path() -> PathBuf { std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("HuniaCastNative").join("scenario.json") }
 fn library_path()->PathBuf{Self::state_path().with_file_name("library.json")}
 fn book_path()->PathBuf{Self::state_path().with_file_name("scenarios.json")}
 fn switch_scenario(&mut self,index:usize){
  if index>=self.book.entries.len(){return;}
  self.book.entries[self.book.active].cues=self.files.clone();
  self.drag_cue=None;
  self.book.active=index;
  self.files=self.book.entries[index].cues.clone();
  self.selected=if self.files.is_empty(){None}else{Some(0)};
  #[cfg(windows)]{self.selected_window=None;}
  self.save();
 }
 fn load() -> Self {
  let files:Vec<Cue> = std::fs::read(Self::state_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
  let monitors = monitors();
  let monitor = monitors.iter().position(|m| !m.primary).unwrap_or(0);
  let mut library:SourceLibrary=std::fs::read(Self::library_path()).ok().and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or_default();
  for cue in &files{if !library.entries.iter().any(|c|c.path==cue.path){library.entries.push(cue.clone());}}
  let mut book:ScenarioBook=std::fs::read(Self::book_path()).ok().and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or_default();
  if book.entries.is_empty(){book.entries.push(Scenario{name:"Kịch bản mặc định".into(),cues:files});}
  book.active=book.active.min(book.entries.len()-1);
  let files=book.entries[book.active].cues.clone();
  for scenario in &book.entries{for cue in &scenario.cues{if !library.entries.iter().any(|c|c.path==cue.path){library.entries.push(cue.clone());}}}
  let selected=if files.is_empty(){None}else{Some(0)};
  let prefs:Preferences=std::fs::read(Self::prefs_path()).ok().and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or_default();
  let monitor=prefs.display.and_then(|d|monitors.iter().position(|m|!m.primary&&(m.x,m.y,m.w,m.h)==d)).unwrap_or(monitor);
  #[cfg(windows)] capture::set_fps(prefs.capture_fps);
  audio::set_device(prefs.audio_device.clone());
  Self { orientation:0,audio_device:prefs.audio_device,capture_fps:prefs.capture_fps.clamp(15,60),transition_ms:prefs.transition_ms.clamp(100,1500),files, library, book, selected, soundboard: soundboard::Soundboard::load(), widescreen:prefs.widescreen,fit_mode:prefs.fit,transition:prefs.transition,monitors,monitor,full:prefs.full,..Default::default() }
 }
 fn save(&mut self) {
  self.book.entries[self.book.active].cues=self.files.clone();
  let p = Self::state_path();
  let result = (|| -> Result<(), Box<dyn std::error::Error>> {
   if let Some(dir) = p.parent() { std::fs::create_dir_all(dir)?; }
   save_json(&Self::book_path(),&self.book)?;
   save_json(&p,&self.files)?;
   save_json(&Self::library_path(),&self.library)?;
   Ok(())
  })();
  if let Err(e) = result { self.status = format!("Không lưu được kịch bản: {e}"); }
 }
 fn check_files(&mut self){
  let missing=self.files.iter().filter(|c|!valid_website(&c.path.to_string_lossy())&&std::fs::File::open(&c.path).is_err()).map(|c|c.name.clone()).collect::<Vec<_>>();
  self.status=if missing.is_empty(){format!("Đã kiểm tra {} nguồn, không phát hiện tệp thiếu.",self.files.len())}else{format!("Thiếu hoặc không đọc được {} tệp: {}",missing.len(),missing.join(", "))};
 }
 fn export_scenario(&mut self){
  if let Some(path)=rfd::FileDialog::new().add_filter("Hunia Cast JSON",&["json"]).set_file_name("scenario.json").save_file(){
   let scenario=Scenario{name:self.book.entries[self.book.active].name.clone(),cues:self.files.clone()};
   self.status=match save_json(&path,&scenario){Ok(())=>"Đã xuất kịch bản".into(),Err(e)=>format!("Lỗi xuất kịch bản: {e}")};
  }
 }
 fn import_scenario(&mut self){
  if let Some(path)=rfd::FileDialog::new().add_filter("Hunia Cast JSON",&["json"]).pick_file(){
   let result=(||->Result<Scenario,Box<dyn std::error::Error>>{if std::fs::metadata(&path)?.len()>16*1024*1024{return Err("Tệp kịch bản quá lớn".into());}Ok(serde_json::from_slice(&std::fs::read(path)?)?)})();
   match result{Ok(scenario)=>{for cue in &scenario.cues{if !self.library.entries.iter().any(|c|c.path==cue.path){self.library.entries.push(cue.clone());}}self.book.entries.push(scenario);self.switch_scenario(self.book.entries.len()-1);self.status="Đã nhập kịch bản".into();},Err(e)=>self.status=format!("Lỗi nhập kịch bản: {e}")}
  }
 }
 fn add(&mut self, paths: Vec<PathBuf>) {
  for path in paths { if path.is_file() { let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned(); let cue=Cue{path,name};if !self.library.entries.iter().any(|c|c.path==cue.path){self.library.entries.push(cue.clone());}self.files.push(cue); } }
  if self.selected.is_none() && !self.files.is_empty() { self.selected = Some(0); }
  self.save();
 }
 #[cfg(windows)]
 fn launch_website(&mut self,url:&str){
  let before=capture::windows().into_iter().map(|w|w.handle).collect();
  match open_website(url){
   Ok(true)=>{self.browser_pending=Some((std::time::Instant::now(),before));self.status="Đang mở cửa sổ website riêng; hãy xác nhận cửa sổ nguồn.".into();}
   Ok(false)=>{self.browser_pending=None;self.status="Đã mở trình duyệt mặc định. Chọn cửa sổ thủ công.".into();}
   Err(e)=>self.status=e,
  }
 }
 #[cfg(windows)]
 fn launch_shortcut(&mut self,path:&std::path::Path){
  use std::os::windows::ffi::OsStrExt;
  if !is_shortcut(path)||!path.is_file(){self.status="Lỗi: shortcut không tồn tại hoặc không hợp lệ".into();return;}
  if rfd::MessageDialog::new().set_title("Mở shortcut").set_description(format!("Mở shortcut này? Chỉ mở nguồn bạn tin cậy.\n{}",path.display())).set_buttons(rfd::MessageButtons::YesNo).show()!=rfd::MessageDialogResult::Yes{return;}
  let before=capture::windows().into_iter().map(|w|w.handle).collect();
  let wide:Vec<u16>=path.as_os_str().encode_wide().chain(Some(0)).collect();
  let result=unsafe{ShellExecuteW(std::ptr::null_mut(),std::ptr::null(),wide.as_ptr(),std::ptr::null(),std::ptr::null(),1)};
  if result<=32{self.status=format!("Lỗi mở shortcut: {result}");return;}
  self.browser_pending=Some((std::time::Instant::now(),before));
  self.status="Đã mở shortcut. Chọn cửa sổ ứng dụng cần trình chiếu.".into();
 }
 fn add_website(&mut self){
  let url=self.website_url.trim().to_owned();
  if !valid_website(&url){self.status="Chỉ hỗ trợ địa chỉ HTTP hoặc HTTPS hợp lệ.".into();return;}
  let cue=Cue{path:PathBuf::from(&url),name:url.clone()};
  if !self.library.entries.iter().any(|c|c.path==cue.path){self.library.entries.push(cue.clone());}
  self.files.push(cue);self.selected=Some(self.files.len()-1);
  #[cfg(windows)]{self.selected_window=None;}
  self.website_url.clear();self.save();
 }
 fn refresh_preview(&mut self, ctx: &egui::Context) {
  let path = self.selected.and_then(|i| self.files.get(i)).map(|c| c.path.clone());
  if path == self.preview_path { return; }
  self.preview_path = path.clone(); self.preview = None;
  #[cfg(windows)] {self.preview_pdf=None;self.preview_video=None;self.preview_ppt=None;}
  if let Some(path) = path {
   let ext = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
   if let Some((_,texture))=self.thumbnail_cache.iter().find(|(p,_)|p==&path){self.preview=Some(texture.clone());return;}
   #[cfg(windows)] if matches!(ext.as_str(),"mp4"|"wmv"|"avi"|"mov"|"m4v"){self.preview_video=Some(video::Thumbnail::start(path.clone()));}
   #[cfg(windows)] if matches!(ext.as_str(),"ppt"|"pptx"|"pps"|"ppsx"){self.preview_ppt=Some(powerpoint::Thumbnail::start(path.clone()));}
   #[cfg(windows)] if ext=="pdf"{self.preview_pdf=Some(pdf::Pdf::render(path.clone(),0));}
   if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "bmp" | "webp") {
    match image::open(&path) {
     Ok(img) => { let img = img.thumbnail(3840, 3840).to_rgba8(); let size = [img.width() as usize,img.height() as usize]; self.preview = Some(ctx.load_texture("selected-image",egui::ColorImage::from_rgba_unmultiplied(size,img.as_raw()),egui::TextureOptions::LINEAR)); }
     Err(e) => self.status = format!("Không đọc được ảnh: {e}"),
    }
   }
  }
 }
}
impl eframe::App for Cast {
 fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
  if self.settings_open&&self.resource_tick.is_none_or(|t|t.elapsed()>=std::time::Duration::from_secs(2)){
   self.resource_tick=Some(std::time::Instant::now());
   if let Ok(pid)=sysinfo::get_current_pid(){
    let system=self.resource_system.get_or_insert_with(sysinfo::System::new);
    system.refresh_processes_specifics(sysinfo::ProcessesToUpdate::Some(&[pid]),true,sysinfo::ProcessRefreshKind::nothing().with_cpu().with_memory());
    if let Some(process)=system.process(pid){self.resource_ram=process.memory();self.resource_peak=self.resource_peak.max(self.resource_ram);self.resource_cpu=process.cpu_usage();}
   }
  }
  self.perf_frames+=1;
  let tick=*self.perf_tick.get_or_insert_with(std::time::Instant::now);
  if tick.elapsed().as_secs_f32()>=1.0{self.perf_fps=self.perf_frames as f32/tick.elapsed().as_secs_f32();self.perf_frames=0;self.perf_tick=Some(std::time::Instant::now());}
  if self.transition_start.is_some_and(|t|t.elapsed().as_millis()>=u128::from(self.transition_ms)){self.transition_start=None;self.previous=None;}
  if self.transition_start.is_some(){ctx.request_repaint_after(std::time::Duration::from_millis(16));}
  ctx.request_repaint_after(std::time::Duration::from_secs(1));
  if self.monitor_tick.is_none_or(|t|t.elapsed()>=std::time::Duration::from_secs(1)){
   self.monitor_tick=Some(std::time::Instant::now());
   let old=self.monitors.get(self.monitor).map(|m|m.id);
   let fresh=monitors();
   self.monitor=old.and_then(|id|fresh.iter().position(|m|m.id==id)).unwrap_or(usize::MAX);
   if self.monitor==usize::MAX{
    if self.output_open{self.output_open=false;self.live=None;#[cfg(windows)]{self.player=None;self.capture=None;self.program_handle=None;self.capture_texture=None;self.pdf_job=None;self.pdf_path=None;self.pdf_count=0;}}
    #[cfg(windows)]{self.ppt=None;}
    self.monitor=fresh.iter().position(|m|!m.primary).unwrap_or(0);
    if old.is_some(){self.status="Màn hình đã thay đổi; hãy kiểm tra và chiếu lại.".into();}
   }
   self.monitors=fresh;
  }
  let dropped = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect::<Vec<_>>());
  if !dropped.is_empty() { self.add(dropped); }
  self.refresh_preview(ctx);
  #[cfg(windows)] if let Some((started,before))=&self.browser_pending{
   ctx.request_repaint_after(std::time::Duration::from_millis(250));
   if started.elapsed()>std::time::Duration::from_secs(12){self.browser_pending=None;self.status="Hãy chọn cửa sổ website thủ công.".into();}
   else if started.elapsed()>std::time::Duration::from_secs(2){
    let windows=capture::windows();
    if windows.iter().any(|w|!before.contains(&w.handle)){self.windows=windows;self.browser_pending=None;self.status="Đã phát hiện cửa sổ mới. Chọn đúng website để xem trước.".into();}
   }
  }
  #[cfg(windows)] if let Some(job)=&self.preview_pdf{
   ctx.request_repaint_after(std::time::Duration::from_millis(30));
   if let Some(result)=job.poll(){self.preview_pdf=None;if let Ok(page)=result{self.preview=Some(ctx.load_texture("pdf-preview",page.image,egui::TextureOptions::LINEAR));}}
  }
  #[cfg(windows)] if let Some(job)=&self.preview_video{
   ctx.request_repaint_after(std::time::Duration::from_millis(30));
   if let Some(result)=job.poll(){self.preview_video=None;if let Some(image)=result{
    let texture=ctx.load_texture("video-thumbnail",image,egui::TextureOptions::LINEAR);
    if let Some(path)=self.preview_path.clone(){self.thumbnail_cache.retain(|(p,_)|p!=&path);self.thumbnail_cache.push((path,texture.clone()));while self.thumbnail_cache.len()>24||self.thumbnail_cache.iter().map(|(_,t)|{let [w,h]=t.size();w.saturating_mul(h).saturating_mul(4)}).sum::<usize>()>32*1024*1024{self.thumbnail_cache.remove(0);}}
    self.preview=Some(texture);
   }}
  }
  #[cfg(windows)] if let Some(job)=&self.preview_ppt{
   ctx.request_repaint_after(std::time::Duration::from_millis(50));
   if let Some(result)=job.poll(){self.preview_ppt=None;if let Some(image)=result{self.preview=Some(ctx.load_texture("ppt-preview",image,egui::TextureOptions::LINEAR));}}
  }
  #[cfg(windows)] {
   let desired=if self.capture.is_some()&&self.program_handle==self.selected_window{None}else{self.selected_window};
   if self.preview_handle!=desired{

    self.preview_handle=desired;self.preview_capture=None;self.window_preview_texture=None;
    if let Some(source)=self.windows.iter().find(|w|Some(w.handle)==desired){self.preview_capture=Some(capture::Capture::start(source.handle));}
   }
   if let Some(cap)=&self.preview_capture{
    ctx.request_repaint_after(std::time::Duration::from_millis(100));
    if self.preview_tick.is_none_or(|t|t.elapsed()>=std::time::Duration::from_millis(100)){
    self.preview_tick=Some(std::time::Instant::now());
    if let Some(frame)=cap.take_frame(){
     if let Some(img)=image::RgbaImage::from_raw(frame.width,frame.height,frame.rgba){
      let img=image::DynamicImage::ImageRgba8(img).thumbnail(640,480).to_rgba8();
      let pixels=egui::ColorImage::from_rgba_unmultiplied([img.width() as usize,img.height() as usize],img.as_raw());
      if let Some(t)=&mut self.window_preview_texture{t.set(pixels,egui::TextureOptions::LINEAR);}else{self.window_preview_texture=Some(ctx.load_texture("window-preview",pixels,egui::TextureOptions::LINEAR));}
     }
    }
    }
    if cap.ended(){self.preview_capture=None;}
   }
  }
  #[cfg(windows)] {
   if self.ppt.is_none(){self.ppt_live_capture=None;self.ppt_live_texture=None;}
   else if let Some(cap)=&self.ppt_live_capture{
    ctx.request_repaint_after(std::time::Duration::from_millis(33));
    if let Some(frame)=cap.take_frame(){
     let image=egui::ColorImage::from_rgba_unmultiplied([frame.width as usize,frame.height as usize],&frame.rgba);
     if let Some(t)=&mut self.ppt_live_texture{t.set(image,egui::TextureOptions::LINEAR);}else{self.ppt_live_texture=Some(ctx.load_texture("ppt-live",image,egui::TextureOptions::LINEAR));}
    }
    if cap.ended(){self.ppt_live_capture=None;self.ppt_live_texture=None;}
   }
  }
  if self.awaiting_frame && self.load_started.is_some_and(|t|t.elapsed()>=std::time::Duration::from_secs(15)){
   self.awaiting_frame=false;self.load_started=None;
   #[cfg(windows)]{self.player=None;self.capture=None;self.program_handle=None;self.capture_texture=None;self.pdf_job=None;self.pdf_path=None;self.pdf_count=0;}
   self.status="Quá thời gian tải nguồn (15 giây). Hãy chọn lại nguồn.".into();
  }
  if self.status!=self.last_logged_status{
   self.last_logged_status=self.status.clone();
   if self.status.starts_with("Lỗi")||self.status.starts_with("Quá thời gian")||self.status.contains("không còn tồn tại")||self.status.contains("đã đóng"){
    log_error(&self.status);
   }
  }
  if ctx.input(|i|i.modifiers.ctrl&&i.key_pressed(egui::Key::S)){self.save();self.status="Đã lưu kịch bản".into();}
  if ctx.input(|i|i.key_pressed(egui::Key::F5)){self.project_requested=true;}
  self.soundboard.shortcuts(ctx, &mut self.audio, &mut self.status);
  #[cfg(windows)] if let Some(player)=&mut self.player { player.set_volume(self.soundboard.video_gain()); let frame=player.poll(ctx);let error=player.status.starts_with("Lỗi video:").then(||player.status.clone());if let Some(frame)=frame{self.accept_frame(frame);}if let Some(error)=error{self.status=error;self.awaiting_frame=false;self.load_started=None;self.player=None;} }
  #[cfg(windows)] if let Some(cap)=&self.capture {
   ctx.request_repaint_after(std::time::Duration::from_millis(16));
   if let Some(frame)=cap.take_frame(){
    let image=egui::ColorImage::from_rgba_unmultiplied([frame.width as usize,frame.height as usize],&frame.rgba);
    if let Some(t)=&mut self.capture_texture{t.set(image,egui::TextureOptions::LINEAR);}else{self.capture_texture=Some(ctx.load_texture("window-capture",image,egui::TextureOptions::LINEAR));}
    if let Some(texture)=self.capture_texture.clone(){self.accept_frame(texture);}
   }
   if self.capture.as_ref().is_some_and(|cap|cap.ended()){self.status=self.capture.as_ref().and_then(|cap|cap.error()).unwrap_or_else(||"Nguồn cửa sổ đã đóng".into());self.capture=None;self.program_handle=None;self.capture_texture=None;self.awaiting_frame=false;}
  }
  #[cfg(windows)] if let Some(job)=&self.pdf_job {
   ctx.request_repaint_after(std::time::Duration::from_millis(25));
   if let Some(result)=job.poll(){
    self.pdf_job=None;
    match result{Ok(page)=>{self.pdf_index=page.index;self.pdf_count=page.count;self.accept_frame(ctx.load_texture("pdf-page",page.image,egui::TextureOptions::LINEAR));self.status.clear();},Err(e)=>{self.awaiting_frame=false;self.status=format!("Lỗi PDF: {e}");}}
   }
  }
  egui::TopBottomPanel::top("header").show(ctx, |ui| {ui.horizontal(|ui|{ui.heading("Hunia Cast · Native Alpha");if ui.button("Cài đặt").clicked(){self.settings_open=true;}});});
  if self.settings_open{
   let mut open=true;
   egui::Window::new("Cài đặt Hunia Cast").open(&mut open).show(ctx,|ui|{
    ui.horizontal(|ui|{ui.label("Tỷ lệ");ui.selectable_value(&mut self.widescreen,false,"4:3");ui.selectable_value(&mut self.widescreen,true,"16:9");});
    ui.horizontal(|ui|{ui.label("Hiển thị");ui.selectable_value(&mut self.fit_mode,FitMode::Fit,"Fit");ui.selectable_value(&mut self.fit_mode,FitMode::Fill,"Fill");ui.selectable_value(&mut self.fit_mode,FitMode::Stretch,"Stretch");});
    ui.horizontal(|ui|{ui.label("Chuyển cảnh");ui.selectable_value(&mut self.transition,Transition::Cut,"Cut");ui.selectable_value(&mut self.transition,Transition::Fade,"Fade");ui.selectable_value(&mut self.transition,Transition::Dissolve,"Dissolve");});
    ui.checkbox(&mut self.full,"Toàn màn hình đầu ra");
    ui.horizontal(|ui|{ui.label("Capture FPS");for fps in [15,30,60]{if ui.selectable_value(&mut self.capture_fps,fps,fps.to_string()).changed(){#[cfg(windows)] capture::set_fps(fps);}}});
    ui.add(egui::Slider::new(&mut self.transition_ms,100..=1500).step_by(50.0).suffix(" ms").text("Chuyển cảnh"));
    ui.label(format!("Phiên bản {}",env!("CARGO_PKG_VERSION")));
    ui.label(format!("UI: {:.1} lần cập nhật/giây · Capture giới hạn {} FPS",self.perf_fps,self.capture_fps));
    ui.label(format!("Nguồn: {} · Bộ nhớ thumbnail: {} mục",self.files.len(),self.thumbnail_cache.len()));
    let cache_bytes:usize=self.thumbnail_cache.iter().map(|(_,t)|{let [w,h]=t.size();w.saturating_mul(h).saturating_mul(4)}).sum();
    ui.label(format!("Thumbnail RGBA ước tính: {:.1} MiB / 32 MiB",cache_bytes as f64/1048576.0));
    if ui.button("Dọn bộ nhớ đệm").clicked(){self.thumbnail_cache.clear();}
    ui.label(format!("RAM: {:.1} MiB · Đỉnh đã đo: {:.1} MiB",self.resource_ram as f64/1048576.0,self.resource_peak as f64/1048576.0));
    ui.label(format!("CPU tiến trình: {:.1}% (100% = một lõi logic)",self.resource_cpu));
    #[cfg(windows)] if ui.button("Kiểm tra Direct3D 11").clicked(){self.renderer_status=match renderer::RendererDevice::new(){Ok(device)=>device.describe(),Err(e)=>format!("Direct3D 11 không khả dụng: {e}")};}
    #[cfg(windows)] {
     if self.output_open||self.ppt.is_some(){self.d3d_test=None;}
     if self.d3d_test.is_some(){
      let result=self.d3d_test.as_ref().unwrap().status.try_recv();
      match result{Ok(Ok(()))=>self.renderer_status="Đã xuất màn hình đen D3D11".into(),Ok(Err(e))=>{self.renderer_status=e;self.d3d_test=None;},Err(std::sync::mpsc::TryRecvError::Disconnected)=>{self.d3d_test=None;},_=>{}}
      ctx.request_repaint_after(std::time::Duration::from_millis(100));
      if ui.button("Dừng thử nghiệm D3D11").clicked(){self.d3d_test=None;}
     }else if ui.add_enabled(!self.output_open&&self.ppt.is_none(),egui::Button::new("Thử màn hình đen D3D11")).clicked(){
      if let Some(m)=self.monitors.get(self.monitor).filter(|m|!m.primary){self.d3d_test=Some(projection_window::ProjectionWindow::start(m.x,m.y,m.w,m.h));}else{self.renderer_status="Hãy chọn màn hình phụ".into();}
     }
    }
    ui.label(&self.renderer_status);
    ui.label("Renderer trình chiếu hiện tại: egui");
    if ui.button("Đặt lại đỉnh RAM").clicked(){self.resource_peak=self.resource_ram;}
    ui.label("Chỉ đo tiến trình Hunia Cast khi mở cài đặt; không gồm PowerPoint hoặc trình duyệt.");
    if cfg!(debug_assertions){ui.label("DEV · Cập nhật qua GitHub/CMD");}
    else if ui.add_enabled(self.update_check.is_none(),egui::Button::new("Kiểm tra cập nhật")).clicked(){self.update_check=Some(updater::check());self.update_status="Đang kiểm tra…".into();}
    ui.label(&self.update_status);
    let active=self.output_open||self.awaiting_frame;
    #[cfg(windows)] let active=active||self.ppt.is_some();
    if !cfg!(debug_assertions){
     if ui.add_enabled(!active&&self.update_download.is_none()&&self.update_ready.is_none()&&self.update_check.is_none(),egui::Button::new("Tải bản cập nhật")).clicked(){self.update_download=Some(updater::download());self.update_progress=(0,None);self.update_status="Đang tải…".into();}
     if self.update_download.is_some(){
      let (done,total)=self.update_progress;
      if let Some(total)=total.filter(|n|*n>0){ui.add(egui::ProgressBar::new((done as f32/total as f32).clamp(0.0,1.0)).show_percentage());}
      ui.label(format!("{:.2} MB",done as f64/1048576.0));
      if ui.button("Hủy tải").clicked(){self.update_download=None;self.update_status="Đã hủy tải".into();}
     }
     if let Some(rx)=&self.update_download{
      ctx.request_repaint_after(std::time::Duration::from_millis(200));
      match rx.try_recv(){
       Ok(updater::DownloadEvent::Progress(n,total))=>self.update_progress=(n,total),
       Ok(updater::DownloadEvent::Ready(path))=>{self.update_ready=Some(path);self.update_download=None;self.update_status="Đã xác minh SHA-256. Sẵn sàng cài đặt.".into();},
       Ok(updater::DownloadEvent::Error(e))=>{self.update_download=None;self.update_status=format!("Lỗi tải: {e}");},
       Err(std::sync::mpsc::TryRecvError::Disconnected)=>{self.update_download=None;self.update_status="Tải bị gián đoạn".into();},_=>{}
      }
     }
     if self.update_ready.is_some(){
      if ui.button("Xóa bản tải").clicked(){self.update_ready=None;self.update_status.clear();}
      if active{ui.label("Dừng trình chiếu trước khi cài đặt.");}
      else{ui.label("Bản tải đã xác minh. Chờ tích hợp bộ cài Native.");}
     }
    }
    if let Some(rx)=&self.update_check{ctx.request_repaint_after(std::time::Duration::from_millis(200));match rx.try_recv(){Ok(result)=>{self.update_status=result.unwrap_or_else(|e|format!("Lỗi cập nhật: {e}"));self.update_check=None;},Err(std::sync::mpsc::TryRecvError::Disconnected)=>{self.update_status="Kiểm tra bị gián đoạn".into();self.update_check=None;},_=>{}}}

    let mut device=self.audio_device.clone();
    egui::ComboBox::from_id_salt("audio-device").selected_text(device.as_deref().unwrap_or("Mặc định Windows")).show_ui(ui,|ui|{
     ui.selectable_value(&mut device,None,"Mặc định Windows");
     for name in audio::devices(){ui.selectable_value(&mut device,Some(name.clone()),name);}
    });
    if device!=self.audio_device{self.audio_device=device;audio::set_device(self.audio_device.clone());self.audio=None;self.status="Thiết bị âm thanh mới áp dụng cho lần phát tiếp theo.".into();self.save_prefs();}

    if ui.button("Lưu cài đặt").clicked(){self.save_prefs();}
    if ui.button("Khôi phục mặc định").clicked(){let p=Preferences::default();self.audio_device=None;audio::set_device(None);self.audio=None;self.capture_fps=p.capture_fps;self.transition_ms=p.transition_ms;#[cfg(windows)] capture::set_fps(self.capture_fps);self.widescreen=p.widescreen;self.fit_mode=p.fit;self.orientation=0;self.transition=p.transition;self.full=p.full;self.save_prefs();}
    if ui.button("Mở thư mục dữ liệu").clicked(){if let Some(dir)=Self::state_path().parent(){let _=std::fs::create_dir_all(dir);#[cfg(windows)]{let _=std::process::Command::new("explorer.exe").arg(dir).spawn();}}}
   });self.settings_open=open;
  }
  egui::SidePanel::left("sources").exact_width((ctx.available_rect().width() * 0.18).clamp(184.0,244.0)).resizable(false).show(ctx, |ui| {
   ui.heading("Xem trước");
   let w = ui.available_width();
   let (area,response) = ui.allocate_exact_size(egui::vec2(w,w/if self.widescreen{16.0/9.0}else{4.0/3.0}),if self.interactive_preview{egui::Sense::click()}else{egui::Sense::hover()});
   ui.painter().rect_filled(area,2.0,egui::Color32::BLACK);
   let mut selected_preview=self.preview.as_ref();
   #[cfg(windows)] if self.selected_window.is_some(){selected_preview=if self.capture.is_some()&&self.program_handle==self.selected_window{self.capture_texture.as_ref()}else{self.window_preview_texture.as_ref()};}
   if let Some(t) = selected_preview {
    let size = t.size_vec2(); let scale = (area.width()/size.x).min(area.height()/size.y);
    let image_rect=egui::Rect::from_center_size(area.center(),size*scale);
    ui.painter().image(t.id(),image_rect,egui::Rect::from_min_max(egui::Pos2::ZERO,egui::pos2(1.0,1.0)),egui::Color32::WHITE);
    #[cfg(windows)] if self.interactive_preview{
     if let Some(handle)=self.selected_window{
      if response.clicked()||response.double_clicked(){
       if let Some(pos)=response.interact_pointer_pos().filter(|p|image_rect.contains(*p)){
        if let Err(e)=capture::preview_click(handle,(pos.x-image_rect.left())/image_rect.width(),(pos.y-image_rect.top())/image_rect.height(),response.double_clicked()){self.status=e;}
       }
      }
     }
    }
   }
   #[cfg(windows)] {
    ui.separator();
    if ui.button("Chọn cửa sổ ứng dụng").clicked(){self.windows=capture::windows();self.selected_window=None;}
    if !self.windows.is_empty(){
     egui::ComboBox::from_id_salt("capture-window").selected_text(self.windows.iter().find(|w|Some(w.handle)==self.selected_window).map(|w|w.title.as_str()).unwrap_or("Chọn cửa sổ")).show_ui(ui,|ui|{
      for w in &self.windows {
       let label=format!("{}{} · {:X}",w.title,if w.minimized{" (Thu nhỏ)"}else{""},w.handle);
       ui.selectable_value(&mut self.selected_window,Some(w.handle),label);
      }
     });
     if self.selected_window.is_some(){ui.checkbox(&mut self.interactive_preview,"Tương tác Preview (thử nghiệm)");ui.label("Nhấn Chiếu để trình chiếu cửa sổ.");if ui.button("Bỏ chọn cửa sổ").clicked(){self.selected_window=None;}}
    }
   }
   ui.separator(); ui.heading("Kịch bản sự kiện");
   let mut target=self.book.active;
   egui::ComboBox::from_id_salt("scenario-book").selected_text(&self.book.entries[self.book.active].name).show_ui(ui,|ui|{
    for (i,s) in self.book.entries.iter().enumerate(){ui.selectable_value(&mut target,i,&s.name);}
   });
   if target!=self.book.active{self.switch_scenario(target);}
   if ui.text_edit_singleline(&mut self.book.entries[self.book.active].name).changed(){self.save();}
   ui.horizontal_wrapped(|ui|{
    if ui.button("+ Mới").clicked(){self.book.entries.push(Scenario{name:format!("Kịch bản {}",self.book.entries.len()+1),cues:Vec::new()});self.switch_scenario(self.book.entries.len()-1);}
    if ui.button("Sao chép").clicked(){let name=format!("{} - Bản sao",self.book.entries[self.book.active].name);self.book.entries.push(Scenario{name,cues:self.files.clone()});self.switch_scenario(self.book.entries.len()-1);}
    if ui.add_enabled(self.book.entries.len()>1,egui::Button::new("Xóa kịch bản")).clicked(){
     if rfd::MessageDialog::new().set_title("Xóa kịch bản").set_description("Xóa kịch bản đang chọn? Tệp gốc không bị xóa.").set_buttons(rfd::MessageButtons::YesNo).show()==rfd::MessageDialogResult::Yes{
      self.book.entries.remove(self.book.active);self.book.active=self.book.active.min(self.book.entries.len()-1);self.files=self.book.entries[self.book.active].cues.clone();self.selected=if self.files.is_empty(){None}else{Some(0)};#[cfg(windows)]{self.selected_window=None;}self.save();
     }
    }
   });
   ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Tìm kiếm"));
   ui.horizontal_wrapped(|ui|{if ui.button("Nhập").clicked(){self.import_scenario();}if ui.button("Xuất").clicked(){self.export_scenario();}if ui.button("Kiểm tra tệp").clicked(){self.check_files();}});
   if ui.button("+ Thêm tệp").clicked() {
    if let Some(paths) = rfd::FileDialog::new().pick_files() { self.add(paths); }
   }
   ui.horizontal(|ui|{
    ui.add(egui::TextEdit::singleline(&mut self.website_url).hint_text("https://...").desired_width((ui.available_width()-45.0).max(60.0)));
    if ui.button("+ Web").clicked(){self.add_website();}
   });
   if let Some(url)=self.selected.and_then(|i|self.files.get(i)).map(|c|c.path.to_string_lossy().into_owned()).filter(|s|valid_website(s)){
    if ui.button("Mở website").clicked(){
     #[cfg(windows)] self.launch_website(&url);
    }
   }
   if ui.button(if self.library_open{"Ẩn thư viện"}else{"Thư viện tệp"}).clicked(){self.library_open=!self.library_open;}
   if self.library_open{
    let mut append=None;
    egui::ScrollArea::vertical().id_salt("library").max_height(130.0).show(ui,|ui|{
     for (i,c) in self.library.entries.iter().enumerate(){
      if ui.button(format!("+ {} · {}",source_kind(&c.path),c.name)).clicked(){append=Some(i);}
     }
    });
    if let Some(i)=append{self.files.push(self.library.entries[i].clone());self.selected=Some(self.files.len()-1);#[cfg(windows)]{self.selected_window=None;}self.save();}
   }
   let mut action = None;
   let mut reorder=None;
   egui::ScrollArea::vertical().max_height((ui.available_height()-120.0).max(40.0)).show(ui, |ui| {
    for (i,c) in self.files.iter().enumerate() {
     if !c.name.to_lowercase().contains(&self.query.to_lowercase()) { continue; }
     let label = format!("{}. [{}] {}{}",i+1,source_kind(&c.path),c.name,if c.path.exists()||valid_website(&c.path.to_string_lossy()){""}else{" (Thiếu tệp)"});
     let response=ui.add(egui::Button::new(label).selected(self.selected==Some(i)).sense(egui::Sense::click_and_drag()));
     if response.clicked()||response.double_clicked(){self.selected=Some(i);#[cfg(windows)]{self.selected_window=None;}}
     if response.double_clicked(){self.project_requested=true;}
     if response.drag_started()&&self.query.is_empty(){self.drag_cue=Some(i);}
     if self.drag_cue.is_some()&&response.rect.contains(ui.input(|v|v.pointer.hover_pos().unwrap_or(egui::Pos2::ZERO))){
      ui.painter().line_segment([response.rect.left_bottom(),response.rect.right_bottom()],egui::Stroke::new(2.0,ui.visuals().selection.stroke.color));
      if ui.input(|v|v.pointer.any_released()){reorder=self.drag_cue.map(|from|(from,i));}
     }
     response.context_menu(|ui|{
      for (label,a) in [("Chiếu",4),("Lên",0),("Xuống",1),("Nhân đôi",2),("Xóa",3)]{
       if ui.add_enabled((a!=0||i>0)&&(a!=1||i+1<self.files.len()),egui::Button::new(label)).clicked(){self.selected=Some(i);#[cfg(windows)]{self.selected_window=None;}if a==4{self.project_requested=true;}else{action=Some(a);}ui.close_menu();}
      }
     });
    }
   });
   if ctx.input(|v|v.pointer.any_released()){self.drag_cue=None;}
   if let Some((from,to))=reorder{if from<self.files.len()&&to<self.files.len()&&from!=to{let cue=self.files.remove(from);self.files.insert(to,cue);self.selected=Some(to);self.save();}}
   if let Some(i) = self.selected.filter(|i| *i < self.files.len()) {
    ui.separator();
    if ui.text_edit_singleline(&mut self.files[i].name).changed(){self.save();}
    ui.horizontal_wrapped(|ui| {
     if ui.button("Lên").clicked() && i>0 {action=Some(0);}
     if ui.button("Xuống").clicked() && i+1<self.files.len(){action=Some(1);}
     if ui.button("Nhân đôi").clicked(){action=Some(2);}
     if ui.button("Xóa").clicked(){action=Some(3);}
    });
    if let Some(a)=action {
     match a {0=>{self.files.swap(i,i-1);self.selected=Some(i-1);},1=>{self.files.swap(i,i+1);self.selected=Some(i+1);},2=>{let c=self.files[i].clone();self.files.insert(i+1,c);self.selected=Some(i+1);},_=>{self.files.remove(i);self.selected=if self.files.is_empty(){None}else{Some(i.min(self.files.len()-1))};}}
     self.save();
    }
   }
  });
  let mixer_height=145.0_f32.min(ctx.available_rect().height()*0.4);
  egui::TopBottomPanel::bottom("mixer").exact_height(mixer_height).resizable(false).show(ctx,|ui|{
   self.soundboard.show(ui, &mut self.audio, &mut self.status);
  });
  egui::CentralPanel::default().show(ctx,|ui|{
   ui.horizontal(|ui|{ui.heading("Màn hình trình chiếu");ui.selectable_value(&mut self.widescreen,false,"4:3");ui.selectable_value(&mut self.widescreen,true,"16:9");ui.separator();ui.selectable_value(&mut self.fit_mode,FitMode::Fit,"Fit");ui.selectable_value(&mut self.fit_mode,FitMode::Fill,"Fill");ui.selectable_value(&mut self.fit_mode,FitMode::Stretch,"Stretch");egui::ComboBox::from_id_salt("transition").selected_text(match self.transition{Transition::Cut=>"Cut",Transition::Fade=>"Fade",Transition::Dissolve=>"Dissolve"}).show_ui(ui,|ui|{ui.selectable_value(&mut self.transition,Transition::Cut,"Cut");ui.selectable_value(&mut self.transition,Transition::Fade,"Fade");ui.selectable_value(&mut self.transition,Transition::Dissolve,"Dissolve");});});
   ui.horizontal(|ui| {
    egui::ComboBox::from_id_salt("monitor").selected_text(self.monitors.get(self.monitor).map(|m|m.label.as_str()).unwrap_or("Không có màn hình")).show_ui(ui,|ui|{for (i,m) in self.monitors.iter().enumerate(){ui.selectable_value(&mut self.monitor,i,&m.label);}});
    if ui.button("Làm mới").clicked(){self.monitor_tick=None;ctx.request_repaint();}
   });
   ui.horizontal_wrapped(|ui| {
    if ui.button("Full").clicked(){self.full=!self.full;}
    egui::ComboBox::from_id_salt("output_orientation").selected_text(["Bình thường","Lật ngang","Lật dọc","Xoay 90°","Xoay 180°","Xoay 270°"][self.orientation as usize]).show_ui(ui,|ui|{for (i,label) in ["Bình thường","Lật ngang","Lật dọc","Xoay 90°","Xoay 180°","Xoay 270°"].iter().enumerate(){ui.selectable_value(&mut self.orientation,i as u8,*label);}});
    if ui.button("Chiếu").clicked() || std::mem::take(&mut self.project_requested) {
     self.project_requested=false;
     self.full=true;
     self.refresh_preview(ctx);
     #[cfg(windows)] if self.selected_window.is_none(){
      if let Some(path)=self.selected.and_then(|i|self.files.get(i)).map(|c|c.path.clone()).filter(|p|is_shortcut(p)){self.launch_shortcut(&path);return;}
      if let Some(url)=self.selected.and_then(|i|self.files.get(i)).map(|c|c.path.to_string_lossy().into_owned()).filter(|s|valid_website(s)){
       self.launch_website(&url);return;
      }
     }
     if self.monitors.get(self.monitor).is_some_and(|m|!m.primary) {
      self.awaiting_frame=false;self.previous=None;self.transition_start=None;
      #[cfg(windows)] {self.player=None;self.ppt=None;self.capture=None;self.program_handle=None;self.capture_texture=None;self.pdf_job=None;self.pdf_path=None;self.pdf_count=0;}
      #[cfg(windows)] if let Some(handle)=self.selected_window {
       if let Some(source)=capture::windows().into_iter().find(|w|w.handle==handle){
        self.preview_capture=None;self.preview_handle=None;self.window_preview_texture=None;self.program_handle=Some(handle);self.capture=Some(capture::Capture::start(source.handle));self.output_open=true;self.awaiting_frame=true;self.load_started=Some(std::time::Instant::now());self.status="Đang kết nối nguồn cửa sổ".into();
       }else{self.status="Cửa sổ nguồn không còn tồn tại. Hãy chọn lại.".into();}
       return;
      }
      if let Some(t)=self.preview.clone().filter(|_|self.selected.and_then(|i|self.files.get(i)).map(|c|&c.path)==self.preview_path.as_ref() && self.preview_path.as_ref().and_then(|p|p.extension()).is_some_and(|e|matches!(e.to_string_lossy().to_lowercase().as_str(),"png"|"jpg"|"jpeg"|"bmp"|"webp"))){self.previous=if self.transition!=Transition::Cut&&self.output_open&&!self.blackout&&!self.test{self.live.clone()}else{None};self.transition_start=self.previous.as_ref().map(|_|std::time::Instant::now());self.live=Some(t);self.output_open=true;self.blackout=false;self.test=false;}
      else {
       #[cfg(windows)] if let Some(c)=self.selected.and_then(|i|self.files.get(i)){
        let ext=c.path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        if matches!(ext.as_str(),"mp4"|"wmv"|"avi"|"mov"|"m4v"){
         self.player=Some(video::Playback::start(c.path.clone()));self.output_open=true;self.awaiting_frame=true;
        }else if ext=="pdf"{self.pdf_path=Some(c.path.clone());self.pdf_index=0;self.pdf_count=0;self.pdf_job=Some(pdf::Pdf::render(c.path.clone(),0));self.output_open=true;self.awaiting_frame=true;self.load_started=Some(std::time::Instant::now());self.status="Đang đọc PDF".into();
        }else if matches!(ext.as_str(),"ppt"|"pptx"|"pps"|"ppsx"){
         self.output_open=false;self.live=None;
         let result=(||->windows::core::Result<powerpoint::PowerPoint>{let mut session=powerpoint::PowerPoint::connect()?;session.open(&c.path)?;session.run()?;let monitor=&self.monitors[self.monitor];session.place(monitor.x,monitor.y,monitor.w,monitor.h)?;Ok(session)})();
         match result{Ok(session)=>{self.ppt_live_texture=None;self.ppt_live_capture=session.hwnd().ok().map(capture::Capture::start);self.ppt=Some(session);self.blackout=false;self.ppt_poll=None;self.ppt_page=1;self.ppt_count=0;self.status="PowerPoint đã gửi yêu cầu định vị trên màn hình phụ.".into();},Err(e)=>self.status=format!("Lỗi PowerPoint: {e}")}

        }else{self.status="Nguồn chưa được hỗ trợ".into();}
       }
      }
     }else{self.status="Hãy chọn màn hình phụ".into();}
    }
    if ui.button("Kiểm tra").clicked() && self.monitors.get(self.monitor).is_some_and(|m|!m.primary){#[cfg(windows)] {self.ppt=None;self.player=None;self.capture=None;self.program_handle=None;self.capture_texture=None;self.pdf_job=None;self.pdf_path=None;self.pdf_count=0;} self.awaiting_frame=false;self.load_started=None;self.previous=None;self.transition_start=None;self.full=true;self.output_open=true;self.test=true;self.blackout=false;}
    if ui.button("Màn đen").clicked()||ctx.input(|i|i.key_pressed(egui::Key::F6)){
     let target=!self.blackout;
     #[cfg(windows)] if let Some(p)=&self.ppt{match p.blackout(target){Ok(())=>self.blackout=target,Err(e)=>self.status=e.to_string()}}else{self.blackout=target;}
     #[cfg(not(windows))]{self.blackout=target;}
    }
    if ui.button("Dừng").clicked()||ctx.input(|i|i.key_pressed(egui::Key::F7)){self.awaiting_frame=false;self.previous=None;self.transition_start=None;self.output_open=false;self.live=None;self.test=false;self.load_started=None; #[cfg(windows)] {self.ppt_live_capture=None;self.ppt_live_texture=None;self.player=None;self.ppt=None;self.capture=None;self.program_handle=None;self.capture_texture=None;self.pdf_job=None;self.pdf_path=None;self.pdf_count=0;} }
   });
   #[cfg(windows)] if let Some(handle)=self.program_handle.filter(|_|self.capture.is_some()){
    ui.horizontal_wrapped(|ui|{
     for (label,command) in [("Quay lại","back"),("Tiến tới","forward"),("Tải lại","reload"),("Cuộn lên","up"),("Cuộn xuống","down")]{
      if ui.button(label).clicked(){self.status=match capture::browser_command(handle,command){Ok(())=>"Đã gửi lệnh tới cửa sổ nguồn".into(),Err(e)=>e};}
     }
     if ui.button("Đóng nguồn web").clicked()&&rfd::MessageDialog::new().set_title("Đóng cửa sổ").set_description("Đóng cửa sổ Chromium đang trình chiếu?").set_buttons(rfd::MessageButtons::YesNo).show()==rfd::MessageDialogResult::Yes{
      self.status=match capture::browser_command(handle,"close"){Ok(())=>"Đã gửi yêu cầu đóng".into(),Err(e)=>e};
     }
    });
   }
   #[cfg(windows)] if let Some(path)=self.pdf_path.clone(){
    ui.horizontal(|ui|{
     let mut page=self.pdf_index+1;
     if ui.add_enabled(self.pdf_job.is_none()&&page>1,egui::Button::new("Trang trước")).clicked(){page-=1;}
     if ui.add_enabled(self.pdf_job.is_none()&&page<self.pdf_count,egui::Button::new("Trang sau")).clicked(){page+=1;}
     ui.add_enabled(self.pdf_job.is_none()&&self.pdf_count>0,egui::DragValue::new(&mut page).range(1..=self.pdf_count.max(1)));
     ui.label(format!("/ {}",self.pdf_count));
     if self.pdf_job.is_none()&&page!=self.pdf_index+1{self.pdf_job=Some(pdf::Pdf::render(path,page-1));}
    });
   }
   #[cfg(windows)] if let Some(p)=&self.ppt {
    ctx.request_repaint_after(std::time::Duration::from_millis(500));
    if self.ppt_poll.is_none_or(|t|t.elapsed().as_millis()>=500){
     self.ppt_poll=Some(std::time::Instant::now());
     if let Ok((page,count))=p.slide_info(){self.ppt_page=page;self.ppt_count=count;}
    }
    ui.horizontal(|ui|{
     let mut page=self.ppt_page.max(1);
     if ui.add_enabled(self.ppt_count>0,egui::DragValue::new(&mut page).range(1..=self.ppt_count.max(1))).changed(){if let Err(e)=p.goto(page){self.status=e.to_string();}else{self.ppt_page=page;}}
     ui.label(format!("/ {}",self.ppt_count));
     if ui.button("Slide trước").clicked(){if let Err(e)=p.previous(){self.status=e.to_string();}}
     if ui.button("Slide tiếp").clicked(){if let Err(e)=p.next(){self.status=e.to_string();}}
    });
   }
   #[cfg(windows)] if let Some(p)=&mut self.player {ui.horizontal(|ui|{if ui.button(if p.ended{"Phát lại"}else if p.paused {"Phát"}else{"Tạm dừng"}).clicked(){p.toggle();} if ui.button("Về đầu").clicked(){p.replay();} let mut looping=p.looping;if ui.checkbox(&mut looping,"Lặp").changed(){p.set_loop(looping);}}); ui.horizontal(|ui|{
    let mut pos=p.position;
    let duration=p.duration.max(0.0);
    ui.label(format!("{:02}:{:02}",pos as u64/60,pos as u64%60));
    let response=ui.add_enabled(duration>0.0,egui::Slider::new(&mut pos,0.0..=duration.max(1.0)).show_value(false));
    if response.drag_stopped() || (response.changed()&&!response.dragged()){p.seek_to(pos);}
    ui.label(format!("{:02}:{:02}",duration as u64/60,duration as u64%60));
   });ui.label(&p.status);}
   let ratio=if self.widescreen{16.0/9.0}else{4.0/3.0};
   let (area,_)=ui.allocate_exact_size(egui::vec2(ui.available_width(),(ui.available_height()-45.0).max(0.0)),egui::Sense::hover());
   let width=area.width().min(area.height()*ratio);
   let rect=egui::Rect::from_center_size(area.center(),egui::vec2(width,width/ratio));
   let program=self.live.as_ref();
   #[cfg(windows)] let program=if self.ppt.is_some(){self.ppt_live_texture.as_ref()}else{program};
   paint_output(ui,rect,program,self.blackout,self.test,self.fit_mode,self.orientation);paint_transition(ui,rect,self.previous.as_ref(),self.transition_start,self.transition,self.fit_mode,self.blackout||self.test,self.transition_ms,self.orientation);
   let mut active=self.output_open;
   #[cfg(windows)] {active|=self.ppt.is_some();}
   ui.label(if self.awaiting_frame&&active {"Đang tải nguồn mới"}else if active {"Đang trình chiếu"} else {"Chưa trình chiếu"});
   if !self.status.is_empty(){ui.label(&self.status);}
  });
  if self.output_open && self.monitors.get(self.monitor).is_some_and(|m| !m.primary) {
   let m=&self.monitors[self.monitor];
   let scale=ctx.pixels_per_point();
   let pos=egui::pos2(m.x as f32/scale,m.y as f32/scale);
   let full=self.full;let orientation=if m.rotated_180 { match self.orientation {0=>4,1=>2,2=>1,3=>5,4=>0,5=>3,_=>4} }else{self.orientation};
   let live=self.live.clone(); let black=self.blackout; let test=self.test;let mode=self.fit_mode;let previous=self.previous.clone();let started=self.transition_start;let transition=self.transition;let transition_ms=self.transition_ms;
   let mut closed=false;
   ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("audience"),egui::ViewportBuilder::default().with_title("Hunia Cast - Trình chiếu").with_position(pos).with_inner_size(if full {[m.w as f32/scale,m.h as f32/scale]}else{[960.0,540.0]}).with_decorations(!full).with_fullscreen(false),|ctx,_|{
    #[cfg(windows)] if full {
     use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW,GetWindowRect,SetWindowPos,SWP_NOACTIVATE,SWP_NOZORDER,SWP_FRAMECHANGED};
     let title:Vec<u16>="Hunia Cast - Trình chiếu\0".encode_utf16().collect();
     unsafe{
      let hwnd=FindWindowW(std::ptr::null(),title.as_ptr());
      if !hwnd.is_null(){
       let mut rect:windows_sys::Win32::Foundation::RECT=std::mem::zeroed();
       if GetWindowRect(hwnd,&mut rect)!=0 && (rect.left!=m.x||rect.top!=m.y||rect.right!=m.x+m.w||rect.bottom!=m.y+m.h){
        SetWindowPos(hwnd,std::ptr::null_mut(),m.x,m.y,m.w,m.h,SWP_NOACTIVATE|SWP_NOZORDER|SWP_FRAMECHANGED);
       }
      }
     }
    }
    closed=ctx.input(|i|i.viewport().close_requested());
    if ctx.input(|i|i.key_pressed(egui::Key::F11)){self.full=!self.full;}
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(egui::Color32::BLACK)).show(ctx,|ui|{let area=ui.available_rect_before_wrap();let rect=area;paint_output(ui,rect,live.as_ref(),black,test,mode,orientation);paint_transition(ui,rect,previous.as_ref(),started,transition,mode,black||test,transition_ms,orientation);});
   });
   if closed {self.awaiting_frame=false;self.load_started=None;self.previous=None;self.transition_start=None;self.output_open=false; #[cfg(windows)] {self.player=None;self.ppt=None;self.capture=None;self.program_handle=None;self.capture_texture=None;self.pdf_job=None;self.pdf_path=None;self.pdf_count=0;} }
  } else if self.output_open {self.output_open=false; #[cfg(windows)] {self.player=None;self.ppt=None;self.capture=None;self.program_handle=None;self.capture_texture=None;self.pdf_job=None;self.pdf_path=None;self.pdf_count=0;}self.status="Hãy kết nối và chọn màn hình phụ.".into();}
 }
}
fn save_json<T:Serialize>(path:&std::path::Path,value:&T)->Result<(),Box<dyn std::error::Error>>{
 use std::io::Write;
 let bytes=serde_json::to_vec_pretty(value)?;
 let temp=path.with_extension("json.tmp");
 {let mut file=std::fs::File::create(&temp)?;file.write_all(&bytes)?;file.sync_all()?;}
 std::fs::rename(&temp,path)?;
 Ok(())
}
fn log_error(message:&str){
 use std::io::Write;
 let path=Cast::state_path().with_file_name("errors.log");
 if let Some(dir)=path.parent(){let _=std::fs::create_dir_all(dir);}
 if std::fs::metadata(&path).is_ok_and(|m|m.len()>1024*1024){let _=std::fs::rename(&path,path.with_extension("log.old"));}
 if let Ok(mut file)=std::fs::OpenOptions::new().create(true).append(true).open(path){
  let timestamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
  let _=writeln!(file,"{} {}",timestamp,message.replace(['\r','\n']," "));
 }
}
fn valid_website(url:&str)->bool{
 let rest=url.strip_prefix("https://").or_else(||url.strip_prefix("http://"));
 rest.is_some_and(|s|!s.is_empty()&&!s.starts_with('/')&&!s.chars().any(|c|c.is_whitespace()||c.is_control()))
}
fn open_website(url:&str)->Result<bool,String>{
 if !valid_website(url){return Err("URL không hợp lệ".into());}
 #[cfg(windows)]{
  use std::os::windows::ffi::OsStrExt;
  let roots=["ProgramFiles(x86)","ProgramFiles","LOCALAPPDATA"];
  for relative in ["Microsoft/Edge/Application/msedge.exe","Google/Chrome/Application/chrome.exe"]{
   for root in roots{
    if let Some(base)=std::env::var_os(root){
     let exe=PathBuf::from(base).join(relative);
     if exe.is_file(){
      let profile=Cast::state_path().with_file_name("browser-profile");
      if std::process::Command::new(exe).arg(format!("--user-data-dir={}",profile.display())).arg("--no-first-run").arg(format!("--app={url}")).spawn().is_ok(){return Ok(true);}
     }
    }
   }
  }
  let wide:Vec<u16>=std::ffi::OsStr::new(url).encode_wide().chain(Some(0)).collect();
  // Use the Windows URL handler without passing through a command shell.
  let result=unsafe{ShellExecuteW(std::ptr::null_mut(),std::ptr::null(),wide.as_ptr(),std::ptr::null(),std::ptr::null(),1)};
  if result<=32{return Err(format!("Không mở được website: {result}"));}Ok(false)
 }
 #[cfg(not(windows))]{Err("Chỉ hỗ trợ Windows".into())}
}
#[cfg(windows)]
#[link(name="shell32")]
extern "system"{fn ShellExecuteW(hwnd:*mut std::ffi::c_void,operation:*const u16,file:*const u16,parameters:*const u16,directory:*const u16,show:i32)->isize;}
fn is_shortcut(path:&std::path::Path)->bool{path.extension().is_some_and(|e|matches!(e.to_string_lossy().to_ascii_lowercase().as_str(),"lnk"|"url"))}
fn source_kind(path:&std::path::Path)->&'static str{
 if valid_website(&path.to_string_lossy()){return "Web";}
 if is_shortcut(path){return "Shortcut";}
 match path.extension().unwrap_or_default().to_string_lossy().to_lowercase().as_str(){
 "png"|"jpg"|"jpeg"|"bmp"|"webp"=>"Ảnh","mp4"|"wmv"|"avi"|"mov"|"m4v"=>"Video","ppt"|"pptx"|"pps"|"ppsx"=>"PPT","pdf"=>"PDF","mp3"|"wav"|"flac"=>"Audio",_=>"Tệp"}
}
#[derive(Clone)]
struct Monitor { rotated_180:bool,id:usize,x:i32,y:i32,w:i32,h:i32,primary:bool,label:String }
#[cfg(windows)]
fn monitors()->Vec<Monitor>{
 use windows_sys::Win32::{Foundation::{RECT,LPARAM,BOOL},Graphics::Gdi::{EnumDisplayMonitors,GetMonitorInfoW,HMONITOR,HDC,MONITORINFOEXW,EnumDisplaySettingsW,DEVMODEW,ENUM_CURRENT_SETTINGS}};
 unsafe extern "system" fn callback(h:HMONITOR,_:HDC,_:*mut RECT,data:LPARAM)->BOOL{
  let list=&mut *(data as *mut Vec<Monitor>);
  let mut info:MONITORINFOEXW=std::mem::zeroed();info.monitorInfo.cbSize=std::mem::size_of::<MONITORINFOEXW>() as u32;
  if GetMonitorInfoW(h,&mut info.monitorInfo)!=0 {
   let r=info.monitorInfo.rcMonitor;let primary=info.monitorInfo.dwFlags&1!=0;
   let mut dm:DEVMODEW=std::mem::zeroed();dm.dmSize=std::mem::size_of::<DEVMODEW>() as u16;
   let rotated_180=EnumDisplaySettingsW(info.szDevice.as_ptr(),ENUM_CURRENT_SETTINGS,&mut dm)!=0 && dm.Anonymous1.Anonymous2.dmDisplayOrientation==2;
   list.push(Monitor{rotated_180,id:h as usize,x:r.left,y:r.top,w:r.right-r.left,h:r.bottom-r.top,primary,label:format!("Màn hình {} · {}×{}{}",list.len()+1,r.right-r.left,r.bottom-r.top,if primary{" (Chính)"}else{""})});
  }
  1
 }
 let mut list=Vec::new();
 unsafe{EnumDisplayMonitors(std::ptr::null_mut(),std::ptr::null(),Some(callback),&mut list as *mut Vec<Monitor> as LPARAM);}
 list
}
#[cfg(not(windows))]
fn monitors()->Vec<Monitor>{Vec::new()}
fn paint_output(ui:&egui::Ui,rect:egui::Rect,live:Option<&egui::TextureHandle>,black:bool,test:bool,mode:FitMode,orientation:u8){
 let p=ui.painter();p.rect_filled(rect,0.0,egui::Color32::BLACK);
 if black{return;}
 if test {
  let colors=[egui::Color32::WHITE,egui::Color32::YELLOW,egui::Color32::LIGHT_BLUE,egui::Color32::GREEN,egui::Color32::LIGHT_RED,egui::Color32::RED,egui::Color32::BLUE];
  for (i,c) in colors.iter().enumerate(){let w=rect.width()/7.0;p.rect_filled(egui::Rect::from_min_size(rect.min+egui::vec2(i as f32*w,0.0),egui::vec2(w,rect.height()*0.75)),0.0,*c);}
  p.text(egui::pos2(rect.center().x,rect.bottom()-rect.height()*0.12),egui::Align2::CENTER_CENTER,"HUNIA CAST",egui::FontId::proportional(24.0),egui::Color32::WHITE);
 }else if let Some(t)=live {
  let size=oriented_size(t.size_vec2(),orientation);let sx=rect.width()/size.x;let sy=rect.height()/size.y;
  let target=match mode{FitMode::Fit=>egui::Rect::from_center_size(rect.center(),size*sx.min(sy)),FitMode::Fill=>egui::Rect::from_center_size(rect.center(),size*sx.max(sy)),FitMode::Stretch=>rect};
  draw_oriented(&p.with_clip_rect(rect),t.id(),target,orientation,egui::Color32::WHITE);
 }
}
fn paint_transition(ui:&egui::Ui,rect:egui::Rect,previous:Option<&egui::TextureHandle>,start:Option<std::time::Instant>,transition:Transition,mode:FitMode,hidden:bool,duration_ms:u32,orientation:u8){
 if hidden{return;}
 let (Some(old),Some(start))=(previous,start)else{return;};
 let t=(start.elapsed().as_secs_f32()/(duration_ms.max(1) as f32/1000.0)).clamp(0.0,1.0);
 if t>=1.0{return;}
 let p=ui.painter().with_clip_rect(rect);
 if transition==Transition::Fade{
  let alpha=if t<0.5{t*2.0}else{(1.0-t)*2.0};
  if t<0.5{paint_output(ui,rect,Some(old),false,false,mode,orientation);}
  p.rect_filled(rect,0.0,egui::Color32::from_black_alpha((alpha*255.0) as u8));
 }else if transition==Transition::Dissolve{
  let size=oriented_size(old.size_vec2(),orientation);let sx=rect.width()/size.x;let sy=rect.height()/size.y;
  let target=match mode{FitMode::Fit=>egui::Rect::from_center_size(rect.center(),size*sx.min(sy)),FitMode::Fill=>egui::Rect::from_center_size(rect.center(),size*sx.max(sy)),FitMode::Stretch=>rect};
  let alpha=((1.0-t)*255.0) as u8;
  p.rect_filled(rect,0.0,egui::Color32::from_black_alpha(alpha));
  draw_oriented(&p,old.id(),target,orientation,egui::Color32::from_white_alpha(alpha));
 }
}
fn main() -> eframe::Result<()> {
 eframe::run_native("Hunia Cast Native", eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_maximized(true), ..Default::default() }, Box::new(|cc| {
  let mut fonts = egui::FontDefinitions::default();
  let root = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
  for name in ["segoeui.ttf", "arial.ttf"] {
   if let Ok(bytes) = std::fs::read(std::path::PathBuf::from(&root).join("Fonts").join(name)) {
    fonts.font_data.insert("windows-ui".into(), egui::FontData::from_owned(bytes).into());
    fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "windows-ui".into());
    fonts.families.entry(egui::FontFamily::Monospace).or_default().push("windows-ui".into());
    break;
   }
  }
  cc.egui_ctx.set_fonts(fonts);
  Ok(Box::new(Cast::load()))
 }))
}

fn oriented_size(size:egui::Vec2,orientation:u8)->egui::Vec2{
 if matches!(orientation,3|5){egui::vec2(size.y,size.x)}else{size}
}
fn draw_oriented(p:&egui::Painter,id:egui::TextureId,r:egui::Rect,o:u8,color:egui::Color32){
 let uv=[egui::pos2(0.,0.),egui::pos2(1.,0.),egui::pos2(1.,1.),egui::pos2(0.,1.)];
 let order=match o{1=>[1,0,3,2],2=>[3,2,1,0],3=>[3,0,1,2],4=>[2,3,0,1],5=>[1,2,3,0],_=>[0,1,2,3]};
 let mut mesh=egui::Mesh::with_texture(id);
 for (i,pos) in [r.left_top(),r.right_top(),r.right_bottom(),r.left_bottom()].into_iter().enumerate(){mesh.vertices.push(egui::epaint::Vertex{pos,uv:uv[order[i]],color});}
 mesh.indices.extend_from_slice(&[0,1,2,0,2,3]);p.add(egui::Shape::mesh(mesh));
}
