#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use eframe::egui;
#[derive(Default)]
struct Cast { files: Vec<std::path::PathBuf>, selected: Option<usize>, initial_size_set: bool }
impl eframe::App for Cast {
 fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
  if !self.initial_size_set {
   let monitor = ctx.input(|i| i.viewport().monitor_size);
   if let Some(size) = monitor {
    let target = size * (4.0 / 6.0);
    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(target));
    if let Some(rect) = ctx.input(|i| i.viewport().outer_rect) {
     ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(rect.center() - target * 0.5));
    }
    self.initial_size_set = true;
   } else {
    ctx.request_repaint();
   }
  }
  ctx.input(|i| { for f in &i.raw.dropped_files { if let Some(p) = &f.path { self.files.push(p.clone()); } } });
  egui::TopBottomPanel::top("header").show(ctx, |ui| { ui.heading("Hunia Cast · Native Alpha"); });
  egui::SidePanel::left("sources").default_width(220.0).show(ctx, |ui| {
   ui.heading("Xem trước");
   ui.label(self.selected.and_then(|i| self.files.get(i)).map(|p| p.display().to_string()).unwrap_or_else(|| "Chưa chọn nguồn".into()));
   ui.separator(); ui.heading("Kịch bản sự kiện"); ui.label("Kéo thả tệp vào cửa sổ");
   egui::ScrollArea::vertical().show(ui, |ui| { for (i,p) in self.files.iter().enumerate() { if ui.selectable_label(self.selected == Some(i), format!("{}. {}", i+1,p.file_name().unwrap_or_default().to_string_lossy())).clicked() { self.selected=Some(i); } } });
  });
  egui::CentralPanel::default().show(ctx, |ui| {
   ui.heading("Màn hình trình chiếu");
   let (rect,_) = ui.allocate_exact_size(egui::vec2(ui.available_width(), (ui.available_height()-100.0).max(80.0)),egui::Sense::hover());
   ui.painter().rect_filled(rect, 2.0, egui::Color32::BLACK);
   ui.label("Engine trình chiếu chưa được kết nối.");
   ui.separator(); ui.heading("Âm thanh nhanh / Mixer"); ui.label("Đang chuyển đổi engine âm thanh.");
  });
 }
}
fn main() -> eframe::Result<()> {
 eframe::run_native("Hunia Cast Native", eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1200.0,800.0]), centered: true, ..Default::default() }, Box::new(|cc| {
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
