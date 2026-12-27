//! The GUI. So far an empty window; the document view comes with the viewer milestone.

use eframe::egui;

#[derive(Default)]
struct LibreGui;

impl eframe::App for LibreGui {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("LibreGui");
            ui.label("Noch kein Dokument.");
        });
    }
}

fn main() -> eframe::Result {
    eframe::run_native(
        "LibreGui",
        eframe::NativeOptions::default(),
        Box::new(|_| Ok(Box::new(LibreGui))),
    )
}
