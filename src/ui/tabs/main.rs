use eframe::egui;

use crate::ui::ClassroomManager;

impl ClassroomManager {
    pub(crate) fn draw_main(&mut self, ui: &mut egui::Ui) {
        ui.heading("Главное");
        ui.label("Карта класса появится в фазе D.");
    }
}
