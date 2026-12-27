#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use eframe::egui;
#[derive(Default)]
struct Cast { files: Vec<std::path::PathBuf>, selected: Option<usize>, widescreen: bool }
impl eframe::App for Cast {
 fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
  ctx.input(|i| { for f in &i.raw.dropped_files { if let Some(p) = &f.path { self.files.push(p.clone()); } } });
  egui::TopBottomPanel::top("header").show(ctx, |ui| { ui.heading("Hunia Cast · Native Alpha"); });
  egui::SidePanel::left("sources").exact_width(ctx.available_rect().width() * 0.3).resizable(false).show(ctx, |ui| {
   ui.heading("Xem trước");
   ui.label(self.selected.and_then(|i| self.files.get(i)).map(|p| p.display().to_string()).unwrap_or_else(|| "Chưa chọn nguồn".into()));
   ui.separator(); ui.heading("Kịch bản sự kiện"); ui.label("Kéo thả tệp vào cửa sổ");
   egui::ScrollArea::vertical().show(ui, |ui| { for (i,p) in self.files.iter().enumerate() { if ui.selectable_label(self.selected == Some(i), format!("{}. {}", i+1,p.file_name().unwrap_or_default().to_string_lossy())).clicked() { self.selected=Some(i); } } });
  });
  let area = ctx.available_rect();
  let preview_height = ((area.width() - 24.0) * 0.75 + 65.0).min((area.height() - 125.0).max(area.height() * 0.5));
  let mixer_height = (area.height() - preview_height).max(0.0);
  egui::TopBottomPanel::bottom("mixer").exact_height(mixer_height).resizable(false).show(ctx, |ui| {
   ui.heading("Âm thanh nhanh / Mixer"); ui.label("Đang chuyển đổi engine âm thanh.");
  });
  egui::CentralPanel::default().show(ctx, |ui| {
   ui.horizontal(|ui| {
    ui.heading("Màn hình trình chiếu");
    ui.selectable_value(&mut self.widescreen, false, "4:3");
    ui.selectable_value(&mut self.widescreen, true, "16:9");
   });
   let ratio = if self.widescreen { 16.0 / 9.0 } else { 4.0 / 3.0 };
   let (area, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), (ui.available_height()-30.0).max(0.0)), egui::Sense::hover());
   let width = area.width().min(area.height() * ratio);
   let rect = egui::Rect::from_center_size(area.center(), egui::vec2(width, width / ratio));
   ui.painter().rect_filled(rect, 2.0, egui::Color32::BLACK);
   ui.label("Engine trình chiếu chưa được kết nối.");
  });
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
  Ok(Box::new(Cast::default()))
 }))
}
