//! THROWAWAY Phase 0 spike: same bar in egui/eframe with the glow renderer.
use eframe::egui::{self, *};
struct Bar;
impl eframe::App for Bar {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] { [0.0; 4] }
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(324.0, 60.0));
        ui.painter().rect(r.shrink(0.5), 20.0, Color32::from_rgba_unmultiplied(22, 26, 34, 176), Stroke::new(1.0, Color32::from_white_alpha(56)), StrokeKind::Inside);
        for i in 0..6 {
            let cell = Rect::from_min_size(pos2(6.0 + i as f32 * 52.0, 6.0), vec2(52.0, 48.0));
            let hot = ui.interact(cell, Id::new(i), Sense::click()).hovered();
            let a = ui.ctx().animate_bool_with_time(Id::new(("h", i)), hot, 0.14);
            ui.painter().rect_filled(cell, 14.0, Color32::from_white_alpha((46.0 * a) as u8));
            ui.painter().rect_filled(Rect::from_center_size(cell.center(), vec2(32.0, 32.0)), 8.0, Color32::from(ecolor::Hsva::new(i as f32 / 6.0, 0.6, 0.9, 1.0)));
        }
    }
}
fn main() -> eframe::Result {
    let viewport = ViewportBuilder::default().with_decorations(false).with_transparent(true).with_always_on_top().with_inner_size([324.0, 60.0]).with_taskbar(false);
    eframe::run_native("egui spike bar", eframe::NativeOptions { viewport, ..Default::default() }, Box::new(|_| Ok(Box::new(Bar))))
}
