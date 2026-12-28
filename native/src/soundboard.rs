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
}

impl Default for Soundboard {
    fn default() -> Self {
        Self {
            tags: ["Quốc ca", "Vỗ tay", "Trao thưởng", "Nhạc nền", "Đón khách", "Khai mạc"]
                .into_iter().enumerate().map(|(i, name)| Tag {
                    name: name.into(), path: None, background: i == 3 || i == 4,
                }).collect(),
            master: 1.0, music: 0.7, effects: 1.0, video: 1.0, muted:[false;4],loop_music:false,duck:false,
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

enum Action { Play(usize), Assign(usize), Clear(usize), Delete(usize), Add }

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

    fn play(&self, index: usize, audio: &mut Option<Audio>, status: &mut String) {
        let Some(tag) = self.tags.get(index) else { return; };
        let Some(path) = &tag.path else { return; };
        if audio.is_none() {
            match Audio::new() {
                Ok(engine) => *audio = Some(engine),
                Err(e) => { *status = format!("Không mở được thiết bị âm thanh: {e}"); return; }
            }
        }
        if let Some(engine) = audio {
            self.apply(engine);
            match engine.play(path, !tag.background) {
                Ok(()) => *status = format!("Đã phát: {}", tag.name),
                Err(e) => *status = format!("Không phát được {}: {e}", tag.name),
            }
        }
    }

    pub fn shortcuts(&self, ctx: &egui::Context, audio: &mut Option<Audio>, status: &mut String) {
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
        let mixer_width=(total*0.35).clamp(270.0,430.0).min(total*0.48);
        let board_width=(total-mixer_width-15.0).max(100.0);
        let transport=|ui:&mut egui::Ui,this:&mut Self,audio:&mut Option<Audio>,status:&mut String,changed:&mut bool|{
            video_transport(ui);
            ui.horizontal(|ui|{
                ui.add_sized([42.0,26.0],egui::Label::new("Nhạc"));
                let state=audio.as_ref().and_then(|engine|engine.music_transport());
                let (playing,mut pos,duration,seekable)=state.unwrap_or((false,0.0,0.0,false));
                if ui.add_enabled(state.is_some(),egui::Button::new(if playing{"Ⅱ"}else{"▶"}).min_size(egui::vec2(24.0,26.0))).on_hover_text("Phát / Tạm dừng nhạc nền").clicked(){if let Some(engine)=audio.as_mut(){engine.toggle_music();}}
                if ui.add_enabled(state.is_some(),egui::Button::new("■").min_size(egui::vec2(24.0,26.0))).on_hover_text("Dừng nhạc nền").clicked(){if let Some(engine)=audio.as_mut(){engine.stop(false);}}
                ui.add_sized([78.0,26.0],egui::Label::new(egui::RichText::new(crate::transport_time(pos as f64,duration as f64)).size(11.0).color(crate::muted())));
                ui.spacing_mut().slider_width=(ui.available_width()-65.0).clamp(28.0,150.0);
                let response=ui.add_enabled(seekable,egui::Slider::new(&mut pos,0.0..=duration.max(1.0)).show_value(false));
                if response.drag_stopped()||(response.changed()&&!response.dragged()){
                    if let Some(engine)=audio.as_ref(){if let Err(e)=engine.seek_music(pos){*status=format!("Không thể tua nhạc: {e}");}}
                }
                if ui.add_enabled(audio.as_ref().is_some_and(|engine|engine.has_effect()),egui::Button::new("FX").min_size(egui::vec2(24.0,26.0))).on_hover_text("Dừng hiệu ứng").clicked(){if let Some(engine)=audio.as_mut(){engine.stop(true);}}
                ui.menu_button("…",|ui|{
                    *changed|=ui.checkbox(&mut this.loop_music,"Lặp nhạc nền").on_hover_text("Áp dụng khi bắt đầu phát nhạc").changed();
                    *changed|=ui.checkbox(&mut this.duck,"Giảm nhạc khi phát hiệu ứng").changed();
                });
            });
        };
        let tags=|ui:&mut egui::Ui,this:&mut Self,action:&mut Option<Action>,changed:&mut bool|{
                crate::section_title(ui,"Âm thanh nhanh");
                egui::ScrollArea::vertical().id_salt("soundboard-tags").max_height(64.0).auto_shrink([false,false]).show(ui,|ui|{
                    ui.horizontal_wrapped(|ui|{
                        for (i, tag) in this.tags.iter_mut().enumerate() {
                            let assigned = tag.path.is_some();
                            let missing = tag.path.as_ref().is_some_and(|p| !p.is_file());
                            let label = format!("{} {}{}", if assigned { "▶" } else { "+" }, tag.name, if missing { " (!)" } else { "" });
                            let hint = format!("{} · {}{}", if tag.background { "Nhạc nền" } else { "Hiệu ứng" },
                                tag.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy()).unwrap_or_else(|| "Chưa gán tệp".into()),
                                if i < 9 { format!(" · Ctrl+{}", i+1) } else { String::new() });
                            egui::Frame::NONE.fill(crate::rgb(0x303030)).stroke(egui::Stroke::new(1.0_f32,crate::rgb(0x484848))).corner_radius(egui::CornerRadius::same(4)).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if ui.add(egui::Button::new(crate::short_label(&label,23)).frame(false)).on_hover_text(hint).clicked() {
                                        *action = Some(if assigned && !missing { Action::Play(i) } else { Action::Assign(i) });
                                    }
                                    ui.menu_button("…", |ui| {
                                        ui.label("Tên");
                                        *changed |= ui.text_edit_singleline(&mut tag.name).changed();
                                        *changed |= ui.checkbox(&mut tag.background, "Kênh nhạc nền").changed();
                                        if ui.button("Gán / đổi tệp").clicked() { *action = Some(Action::Assign(i)); ui.close_menu(); }
                                        if ui.button("Bỏ gán tệp").clicked() { *action = Some(Action::Clear(i)); ui.close_menu(); }
                                        if ui.button("Xóa tag").clicked() { *action = Some(Action::Delete(i)); ui.close_menu(); }
                                    });
                                });
                            });
                        }
                        if ui.button("+ Thêm").clicked(){*action=Some(Action::Add);}
                    });
                });

        };
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(board_width,0.0),egui::Layout::top_down(egui::Align::Min),|ui|{
                ui.set_max_width(board_width);
                if board_width>=650.0{
                    ui.horizontal_top(|ui|{
                        ui.allocate_ui_with_layout(egui::vec2(325.0,0.0),egui::Layout::top_down(egui::Align::Min),|ui|{
                            ui.set_width(325.0);transport(ui,self,audio,status,&mut changed);
                        });
                        ui.add_space(4.0);
                        let tags_width=(ui.available_width()).max(100.0);
                        ui.allocate_ui_with_layout(egui::vec2(tags_width,0.0),egui::Layout::top_down(egui::Align::Min),|ui|{
                            ui.set_width(tags_width);tags(ui,self,&mut action,&mut changed);
                        });
                    });
                }else{
                    transport(ui,self,audio,status,&mut changed);
                    ui.separator();
                    tags(ui,self,&mut action,&mut changed);
                }
            });
            ui.separator();
            ui.allocate_ui_with_layout(egui::vec2(mixer_width,0.0),egui::Layout::top_down(egui::Align::Min),|ui|{
                ui.set_max_width(mixer_width);
                crate::section_title(ui,"Mixer");
                ui.spacing_mut().slider_width=(mixer_width-152.0).max(24.0);
                egui::Grid::new("soundboard-mixer").spacing([5.0,3.0]).show(ui, |ui| {
                    for (i,name,volume) in [(1,"Video", &mut self.video), (2,"Nhạc nền", &mut self.music), (3,"Hiệu ứng", &mut self.effects), (0,"Tổng", &mut self.master)] {
                        ui.add_sized([59.0,22.0],egui::Label::new(egui::RichText::new(name).color(if self.muted[i]{crate::muted()}else{crate::rgb(0xe7e7e7)})));
                        if ui.selectable_label(self.muted[i],if self.muted[i]{"M"}else{"♪"}).on_hover_text("Bật/tắt tiếng").clicked(){self.muted[i]=!self.muted[i];changed=true;}
                        changed |= ui.scope(|ui|{
                            ui.spacing_mut().interact_size.y=18.0;
                            ui.visuals_mut().selection.bg_fill=if self.muted[i]{crate::rgb(0x626262)}else{crate::rgb(0x79b9ee)};
                            ui.add(egui::Slider::new(volume,0.0..=1.0).show_value(false).trailing_fill(true)).changed()
                        }).inner;
                        ui.add_sized([34.0,22.0],egui::Label::new(egui::RichText::new(format!("{:.0}%", *volume * 100.0)).size(11.0).color(crate::muted())));
                        ui.end_row();
                    }
                });
            });
        });
        if let Some(engine) = audio.as_mut() { self.apply(engine); engine.tick_ui(ui.ctx()); }
        match action {
            Some(Action::Play(i)) => self.play(i, audio, status),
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

