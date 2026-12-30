use crate::audio::Audio;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::{Path, PathBuf}};

#[derive(Clone, Serialize, Deserialize)]
struct Tag {
    name: String,
    path: Option<PathBuf>,
    background: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Soundboard {
    tags: Vec<Tag>,
    master: f32,
    music: f32,
    effects: f32,
    video: f32,
    muted: [bool;4],
    loop_music:bool,
    duck:bool,
    #[serde(skip)] drag_tag:Option<usize>,
    #[serde(skip)] active_music:Option<PathBuf>,
    #[serde(skip)] active_effect:Option<PathBuf>,
    #[serde(skip)] last_quick:bool,
}

impl Default for Soundboard {
    fn default() -> Self {
        Self {
            tags: ["Quốc ca", "Vỗ tay", "Trao thưởng", "Nhạc nền", "Đón khách", "Khai mạc"]
                .into_iter().enumerate().map(|(i, name)| Tag {
                    name: name.into(), path: None, background: i == 3 || i == 4,
                }).collect(),
            master: 1.0, music: 0.7, effects: 1.0, video: 1.0, muted:[false;4],loop_music:false,duck:false,drag_tag:None,active_music:None,active_effect:None,last_quick:false,
        }
    }
}

fn root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir).join("HuniaCastNative")
}

fn config_path() -> PathBuf { root().join("soundboard.json") }

fn import_audio(path: &Path) -> io::Result<PathBuf> {
    let dir = root().join("audio");
    fs::create_dir_all(&dir)?;
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let ext = path.extension().unwrap_or_default().to_string_lossy();
    let mut source = fs::File::open(path)?;
    // Reserve a new name so existing event assets are never overwritten.
    for i in 0..10000 {
        let name = if i == 0 { format!("{stem}.{ext}") } else { format!("{stem}-{i}.{ext}") };
        let dest = dir.join(name);
        match fs::OpenOptions::new().write(true).create_new(true).open(&dest) {
            Ok(mut out) => {
                let result = io::copy(&mut source, &mut out).and_then(|_| out.sync_all());
                drop(out);
                if let Err(e) = result { let _ = fs::remove_file(&dest); return Err(e); }
                return Ok(dest);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "Không còn tên tệp khả dụng"))
}

enum Action { Play(usize), Assign(usize), Clear(usize), Delete(usize), Add, OpenMusic }

impl Soundboard {
    pub fn video_gain(&self)->f32 { self.gain(0,self.master)*self.gain(1,self.video) }
    fn gain(&self,index:usize,value:f32)->f32{if self.muted[index]{0.0}else{value.clamp(0.0,1.0)}}
    pub fn load() -> Self {
        fs::read(config_path()).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default()
    }

    fn save(&self, status: &mut String) {
        let result = (|| -> Result<(), Box<dyn std::error::Error>> {
            let dest = config_path();
            fs::create_dir_all(root())?;
            let temp = dest.with_extension("tmp");
            let bytes = serde_json::to_vec_pretty(self)?;
            use std::io::Write;
            let mut file = fs::File::create(&temp)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(temp, dest)?;
            Ok(())
        })();
        if let Err(e) = result { *status = format!("Không lưu được âm thanh nhanh: {e}"); }
    }

    fn apply(&self, audio: &mut Audio) {
        audio.master = self.gain(0,self.master);
        audio.music = self.gain(2,self.music);
        audio.effects = self.gain(3,self.effects);
        audio.loop_music=self.loop_music;
        audio.duck=self.duck;
        audio.apply();
    }

    fn play(&mut self, index: usize, audio: &mut Option<Audio>, status: &mut String) {
        let Some(tag) = self.tags.get(index) else { return; };
        let Some(path) = tag.path.clone() else { *status="Chưa gán tệp âm thanh".into(); return; };
        let name=tag.name.clone();
        let background=tag.background;
        if !path.is_file(){*status=format!("Lỗi âm thanh: tệp của {name} không còn tồn tại");return;}
        let gain=self.gain(0,self.master)*if background{self.gain(2,self.music)}else{self.gain(3,self.effects)};
        if audio.is_none() {
            match Audio::new() {
                Ok(engine) => *audio = Some(engine),
                Err(e) => { *status = format!("Lỗi âm thanh: không mở được thiết bị: {e}"); return; }
            }
        }
        if let Some(engine) = audio {
            self.apply(engine);
            match engine.play(&path, !background) {
                Ok(()) => {
                    if background{self.active_music=Some(path);}else{self.active_effect=Some(path);}
                    self.last_quick=!background;
                    *status=if gain<=0.0{format!("Đang phát: {name} · Kênh đang tắt tiếng hoặc âm lượng bằng 0")}else{format!("Đang phát: {name}")};
                },
                Err(e) => *status = format!("Lỗi âm thanh: không phát được {name}: {e}"),
            }
        }
    }

    pub fn shortcuts(&mut self, ctx: &egui::Context, audio: &mut Option<Audio>, status: &mut String) {
        if ctx.wants_keyboard_input() { return; }
        let keys = [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4, egui::Key::Num5, egui::Key::Num6, egui::Key::Num7, egui::Key::Num8, egui::Key::Num9];
        for (i, key) in keys.into_iter().enumerate() {
            if ctx.input(|input| input.modifiers.ctrl && !input.modifiers.alt && !input.modifiers.shift && input.key_pressed(key)) {
                self.play(i, audio, status);
            }
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, audio: &mut Option<Audio>, status: &mut String, video_transport: impl FnOnce(&mut egui::Ui)) {
        let mut action = None;
        let mut changed = false;
        let total=ui.available_width();
        // Give the cue bank the entire left side; keep audio levels in a fixed, readable strip.
        let mixer_width=(total*0.28).clamp(224.0,300.0).min(total*0.43);
        let board_width=(total-mixer_width-16.0).max(1.0);
        let inline_transport=board_width>=680.0;
        let transport=|ui:&mut egui::Ui,this:&mut Self,audio:&mut Option<Audio>,status:&mut String,changed:&mut bool,action:&mut Option<Action>|{
            ui.horizontal(|ui|{
                ui.add_sized([42.0,26.0],egui::Label::new("Nhạc"));
                // Follow the last triggered channel; if it ended, use the other active channel.
                let quick=this.last_quick;
                let quick=match audio.as_ref(){
                    Some(engine) if engine.transport(quick).is_none()&&engine.transport(!quick).is_some()=>!quick,
                    _=>quick,
                };
                let state=audio.as_ref().and_then(|engine|engine.transport(quick));
                let (playing,pos,duration,seekable)=state.unwrap_or((false,0.0,0.0,false));
                let current_path=if quick{this.active_effect.as_ref()}else{this.active_music.as_ref()};
                let current_index=current_path.and_then(|path|this.tags.iter().position(|tag|tag.path.as_ref()==Some(path)&&tag.background!=quick));
                let hint=current_index.map(|i|format!("Phát / Tạm dừng: {}",this.tags[i].name)).unwrap_or_else(||"Phát / chọn tệp nhạc".into());
                if ui.add_sized([24.0,26.0],egui::Button::new(if playing{"Ⅱ"}else{"▶"})).on_hover_text(hint).clicked(){
                    if state.is_some(){
                        if let Some(engine)=audio.as_ref(){if quick{engine.toggle(true);}else{engine.toggle_music();}}
                        *status=if playing{"Đã tạm dừng âm thanh".into()}else{"Tiếp tục phát âm thanh".into()};
                    }else if let Some(i)=current_index{*action=Some(Action::Play(i));}
                    else{*action=Some(Action::OpenMusic);}
                    ui.ctx().request_repaint();
                }
                if ui.add_enabled(state.is_some(),egui::Button::new("■").min_size(egui::vec2(24.0,26.0))).on_hover_text("Dừng âm thanh đang điều khiển").clicked(){
                    if let Some(engine)=audio.as_mut(){engine.stop(quick);}
                    *status="Đã dừng âm thanh".into();ui.ctx().request_repaint();
                }
                ui.add_sized([78.0,26.0],egui::Label::new(egui::RichText::new(crate::transport_time(pos as f64,duration as f64)).size(11.0).color(crate::muted())));
                ui.spacing_mut().slider_width=(ui.available_width()-72.0).clamp(34.0,170.0);
                let slider_id=("audio-progress",quick,current_index);
                if let Some(target)=crate::seek_slider(ui,slider_id,pos as f64,duration as f64,seekable){
                    if let Some(engine)=audio.as_ref(){let result=if quick{engine.seek(true,target as f32)}else{engine.seek_music(target as f32)};if let Err(e)=result{*status=format!("Lỗi âm thanh: không thể tua: {e}");}else{*status=format!("Đã tua tới {}",crate::transport_time(target,duration as f64));}}
                    ui.ctx().request_repaint();
                }
                if ui.add_enabled(audio.as_ref().is_some_and(|engine|engine.has_effect()),egui::Button::new("FX").min_size(egui::vec2(24.0,26.0))).on_hover_text("Dừng hiệu ứng").clicked(){if let Some(engine)=audio.as_mut(){engine.stop(true);}*status="Đã dừng hiệu ứng".into();ui.ctx().request_repaint();}
                ui.menu_button("…",|ui|{
                    *changed|=ui.checkbox(&mut this.loop_music,"Lặp nhạc nền").on_hover_text("Áp dụng khi bắt đầu phát nhạc").changed();
                    *changed|=ui.checkbox(&mut this.duck,"Giảm nhạc khi phát hiệu ứng").changed();
                });
            });
        };
        let music_playing=audio.as_ref().and_then(|engine|engine.music_transport()).is_some_and(|state|state.0);
        let effect_playing=audio.as_ref().and_then(|engine|engine.transport(true)).is_some_and(|state|state.0);
        let tags=|ui:&mut egui::Ui,this:&mut Self,action:&mut Option<Action>,changed:&mut bool|{
                crate::section_title(ui,"Âm thanh nhanh");
                let mut reorder=None;
                let width=ui.available_width();
                let columns=((width+5.0)/116.0).floor().clamp(2.0,6.0);
                let tile_width=((width-5.0*(columns-1.0)-10.0)/columns).clamp(70.0,150.0);
                egui::ScrollArea::vertical().id_salt("soundboard-tags").drag_to_scroll(false)
                    .max_height(if inline_transport{88.0}else{66.0}).auto_shrink([false,false]).show(ui,|ui|{
                    ui.spacing_mut().item_spacing=egui::vec2(5.0,5.0);
                    ui.horizontal_wrapped(|ui|{
                        for (i, tag) in this.tags.iter_mut().enumerate() {
                            let assigned = tag.path.is_some();
                            let missing = tag.path.as_ref().is_some_and(|p| !p.is_file());
                            let active=assigned&&((music_playing&&tag.path==this.active_music)||(effect_playing&&tag.path==this.active_effect));
                            let label = format!("{} {}{}", if active { "♪" } else if assigned { "▶" } else { "+" }, tag.name, if missing { " (!)" } else { "" });
                            let hint = format!("{} · {}{}", if tag.background { "Nhạc nền" } else { "Hiệu ứng" },
                                tag.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy()).unwrap_or_else(|| "Chưa gán tệp".into()),
                                if i < 9 { format!(" · Ctrl+{}", i+1) } else { String::new() });
                            let fill=if active{crate::rgb(0x285c42)}else if assigned{crate::rgb(0x303a43)}else{crate::rgb(0x292929)};
                            let edge=if active{crate::rgb(0x5eac82)}else if assigned{crate::rgb(0x485b6c)}else{crate::rgb(0x414141)};
                            let text=egui::RichText::new(crate::short_label(&label,((tile_width-12.0)/6.4) as usize)).color(if assigned{crate::rgb(0xe7e7e7)}else{crate::rgb(0xbababa)});
                            // Normal presses are click-only; Shift+drag is reserved for reordering.
                            let reorder_drag=ui.input(|input|input.modifiers.shift)||this.drag_tag.is_some();
                            let sense=if reorder_drag{egui::Sense::drag()}else{egui::Sense::click()};
                            let response=ui.add_sized([tile_width,28.0],egui::Button::new(text).fill(fill).stroke(egui::Stroke::new(1.0_f32,edge)).sense(sense)).on_hover_text(hint);
                            if response.clicked(){*action=Some(if assigned&&!missing{Action::Play(i)}else{Action::Assign(i)});}
                            if response.drag_started(){this.drag_tag=Some(i);}
                            if ui.input(|input|input.pointer.any_released()&&input.pointer.interact_pos().is_some_and(|p|response.rect.contains(p))){if let Some(from)=this.drag_tag{reorder=Some((from,i));}}
                            response.context_menu(|ui|{
                                if ui.add_enabled(assigned&&!missing,egui::Button::new("▶ Phát")).clicked(){*action=Some(Action::Play(i));ui.close_menu();}
                                ui.label("Tên");
                                *changed|=ui.text_edit_singleline(&mut tag.name).changed();
                                *changed|=ui.checkbox(&mut tag.background,"Kênh nhạc nền").changed();
                                if ui.button("Gán / đổi tệp").clicked(){*action=Some(Action::Assign(i));ui.close_menu();}
                                if ui.button("Bỏ gán tệp").clicked(){*action=Some(Action::Clear(i));ui.close_menu();}
                                if ui.button("Xóa tag").clicked(){*action=Some(Action::Delete(i));ui.close_menu();}
                            });
                        }
                        if ui.add_sized([tile_width,28.0],egui::Button::new(egui::RichText::new("+ Thêm").color(crate::rgb(0x79b9ee))).fill(crate::rgb(0x252525))).on_hover_text("Thêm âm thanh nhanh").clicked(){
                            *action=Some(Action::Add);
                        }
                    });
                });
                if let Some((from,to))=reorder{if from!=to&&from<this.tags.len()&&to<this.tags.len(){let tag=this.tags.remove(from);this.tags.insert(to,tag);*changed=true;}}
                if ui.input(|input|input.pointer.any_released()){this.drag_tag=None;}

        };
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(board_width,0.0),egui::Layout::top_down(egui::Align::Min),|ui|{
                ui.set_width(board_width);
                if inline_transport {
                    ui.horizontal_top(|ui|{
                        let half=(board_width-8.0)*0.5;
                        ui.allocate_ui_with_layout(egui::vec2(half,0.0),egui::Layout::top_down(egui::Align::Min),|ui|{
                            ui.set_width(half);video_transport(ui);
                        });
                        ui.allocate_ui_with_layout(egui::vec2(half,0.0),egui::Layout::top_down(egui::Align::Min),|ui|{
                            ui.set_width(half);transport(ui,self,audio,status,&mut changed,&mut action);
                        });
                    });
                } else {
                    video_transport(ui);
                    transport(ui,self,audio,status,&mut changed,&mut action);
                }
                ui.add_space(3.0);
                ui.separator();
                tags(ui,self,&mut action,&mut changed);
            });
            ui.separator();
            ui.allocate_ui_with_layout(egui::vec2(mixer_width,0.0),egui::Layout::top_down(egui::Align::Min),|ui|{
                ui.set_max_width(mixer_width);
                crate::section_title(ui,"Mixer");
                ui.spacing_mut().slider_width=(mixer_width-131.0).max(30.0);
                ui.spacing_mut().interact_size.y=22.0;
                egui::Grid::new("soundboard-mixer").spacing([5.0,3.0]).show(ui, |ui| {
                    for (i,name,volume) in [(1,"Video", &mut self.video), (2,"Nhạc nền", &mut self.music), (3,"Hiệu ứng", &mut self.effects), (0,"Tổng", &mut self.master)] {
                        ui.allocate_ui_with_layout(egui::vec2(56.0,22.0),egui::Layout::left_to_right(egui::Align::Center),|ui|{
                            ui.label(egui::RichText::new(name).color(if self.muted[i]{crate::muted()}else{crate::rgb(0xe7e7e7)}));
                        });
                        if ui.selectable_label(self.muted[i],if self.muted[i]{"M"}else{"♪"}).on_hover_text("Bật/tắt tiếng").clicked(){self.muted[i]=!self.muted[i];changed=true;}
                        changed |= ui.scope(|ui|{
                            ui.spacing_mut().interact_size.y=18.0;
                            ui.visuals_mut().selection.bg_fill=if self.muted[i]{crate::rgb(0x626262)}else{crate::rgb(0x79b9ee)};
                            ui.add(egui::Slider::new(volume,0.0..=1.0).show_value(false).trailing_fill(true)).changed()
                        }).inner;
                        ui.allocate_ui_with_layout(egui::vec2(34.0,22.0),egui::Layout::right_to_left(egui::Align::Center),|ui|{
                            ui.label(egui::RichText::new(format!("{:.0}%", *volume * 100.0)).size(11.0).color(crate::muted()));
                        });
                        ui.end_row();
                    }
                });
            });
        });
        // Process clicks before scheduling playback frames (including the very first play).
        let acted=action.is_some();
        match action {
            Some(Action::Play(i)) => self.play(i, audio, status),
            Some(Action::OpenMusic) => {
                if let Some(path)=rfd::FileDialog::new().add_filter("Âm thanh", &["mp3","wav","ogg","flac"]).pick_file(){
                    let name=path.file_stem().map(|s|s.to_string_lossy().into_owned()).unwrap_or_else(||"Nhạc".into());
                    match import_audio(&path){
                        Ok(path)=>{
                            self.tags.push(Tag{name,path:Some(path),background:true});
                            changed=true;
                            self.play(self.tags.len()-1,audio,status);
                        }
                        Err(e)=>*status=format!("Lỗi âm thanh: không sao chép được tệp: {e}"),
                    }
                }
            }
            Some(Action::Assign(i)) => {
                if let Some(path) = rfd::FileDialog::new().add_filter("Âm thanh", &["mp3","wav","ogg","flac"]).pick_file() {
                    match import_audio(&path) {
                        Ok(path) => { self.tags[i].path = Some(path); changed = true; *status = format!("Đã gán tệp cho {}", self.tags[i].name); }
                        Err(e) => *status = format!("Không sao chép được tệp âm thanh: {e}"),
                    }
                }
            }
            Some(Action::Clear(i)) => { self.tags[i].path = None; changed = true; }
            Some(Action::Delete(i)) => { self.tags.remove(i); changed = true; }
            Some(Action::Add) => {
                self.tags.push(Tag { name: format!("Âm thanh {}", self.tags.len()+1), path: None, background: false });
                changed = true;
            }
            None => {}
        }
        if let Some(engine) = audio.as_mut() { self.apply(engine); engine.tick_ui(ui.ctx()); }
        if acted { ui.ctx().request_repaint(); }
        if changed { self.save(status); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_tags_have_separate_buses_and_no_media() {
        let board = Soundboard::default();
        assert_eq!(board.tags.len(), 6);
        assert!(board.tags[3].background);
        assert!(!board.tags[1].background);
        assert!(board.tags.iter().all(|tag| tag.path.is_none()));
    }

    #[test]
    fn mute_preserves_volume_and_master_controls_video(){
        let mut board=Soundboard::default();board.video=0.5;
        board.muted[1]=true;assert_eq!(board.video_gain(),0.0);
        board.muted[1]=false;assert_eq!(board.video_gain(),0.5);
        board.muted[0]=true;assert_eq!(board.video_gain(),0.0);
    }

    #[test]
    fn settings_round_trip() {
        let mut board = Soundboard::default();
        board.tags[0].name = "Mở màn".into();
        board.tags[0].path = Some(PathBuf::from("test.wav"));
        board.music = 0.35;
        let decoded: Soundboard = serde_json::from_slice(&serde_json::to_vec(&board).unwrap()).unwrap();
        assert_eq!(decoded.tags[0].name, "Mở màn");
        assert_eq!(decoded.tags[0].path, Some(PathBuf::from("test.wav")));
        assert_eq!(decoded.music, 0.35);
    }
}

