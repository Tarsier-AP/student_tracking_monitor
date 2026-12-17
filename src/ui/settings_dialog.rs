use eframe::egui::{self, RichText};

use super::ClassroomManager;
use super::widgets::{self, ButtonKind};
use crate::i18n::{self, Lang, tr};
use crate::settings::{LanguageSetting, Settings, ThemeSetting};

const SCALES: [f32; 7] = [0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75];

pub(super) struct SettingsDialog {
    pub(super) detected: Lang,
}

impl SettingsDialog {
    pub(super) fn new() -> Self {
        Self {
            detected: i18n::resolve_system_language(&i18n::system_locales()),
        }
    }
}

fn lang_name(lang: Lang) -> &'static str {
    match lang {
        Lang::Ru => "Русский",
        Lang::En => "English",
    }
}

fn chip(ui: &mut egui::Ui, selected: bool, label: &str) -> bool {
    let kind = if selected {
        ButtonKind::Primary
    } else {
        ButtonKind::Secondary
    };

    widgets::small_button(ui, label, kind, true).clicked()
}

impl ClassroomManager {
    fn persist_settings(&mut self, ctx: &egui::Context) {
        // Keyboard zoom (Ctrl +/-) changes egui's zoom factor without saving.
        // Only choices made in this dialog persist `ui_scale` to settings.json.
        if let Err(error) = self.settings.save(&self.data_dir) {
            self.notifier.set(error, true);
        }

        ctx.request_repaint();
    }

    pub(super) fn settings_modal(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.forms.settings.take() else {
            return;
        };

        let data_dir = self.data_dir.display().to_string();
        let mut changed = false;
        let mut reset = false;
        let mut copied = false;
        let mut close = false;

        let (_, should_close) = widgets::modal(ctx, "settings", 460.0, |ui| {
            widgets::modal_title(ui, tr("Настройки"));

            widgets::section_title(ui, tr("Язык"));
            ui.horizontal_wrapped(|ui| {
                let auto_label = format!("{} ({})", tr("Авто"), lang_name(dialog.detected));
                if chip(
                    ui,
                    self.settings.language == LanguageSetting::Auto,
                    &auto_label,
                ) {
                    let locales = i18n::system_locales();
                    dialog.detected = i18n::resolve_system_language(&locales);
                    self.settings.language = LanguageSetting::Auto;
                    i18n::set_language(dialog.detected);
                    changed = true;
                }

                if chip(
                    ui,
                    self.settings.language == LanguageSetting::Ru,
                    lang_name(Lang::Ru),
                ) {
                    self.settings.language = LanguageSetting::Ru;
                    i18n::set_language(Lang::Ru);
                    changed = true;
                }

                if chip(
                    ui,
                    self.settings.language == LanguageSetting::En,
                    lang_name(Lang::En),
                ) {
                    self.settings.language = LanguageSetting::En;
                    i18n::set_language(Lang::En);
                    changed = true;
                }
            });

            widgets::section_title(ui, tr("Тема"));
            ui.horizontal_wrapped(|ui| {
                for (theme, label) in [
                    (ThemeSetting::System, tr("Системная")),
                    (ThemeSetting::Light, tr("Светлая")),
                    (ThemeSetting::Dark, tr("Тёмная")),
                ] {
                    if chip(ui, self.settings.theme == theme, label) {
                        self.settings.theme = theme;
                        ctx.set_theme(theme);
                        changed = true;
                    }
                }
            });

            widgets::section_title(ui, tr("Масштаб"));
            ui.horizontal_wrapped(|ui| {
                for scale in SCALES {
                    let label = format!("{}%", (scale * 100.0).round() as u32);
                    let selected = (self.settings.ui_scale - scale).abs() < 0.001;

                    if chip(ui, selected, &label) {
                        self.settings.ui_scale = scale;
                        ctx.set_zoom_factor(scale);
                        changed = true;
                    }
                }
            });

            widgets::section_title(ui, tr("Папка данных"));
            ui.horizontal(|ui| {
                ui.add(
                    egui::Label::new(RichText::new(&data_dir).monospace().size(12.0)).truncate(),
                );

                if widgets::small_button(ui, tr("Скопировать путь"), ButtonKind::Secondary, true)
                    .clicked()
                {
                    ctx.copy_text(data_dir.clone());
                    copied = true;
                }
            });

            widgets::section_title(ui, tr("О программе"));
            ui.label(
                RichText::new(format!("ClassroomManager {}", env!("CARGO_PKG_VERSION"))).size(13.0),
            );

            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if widgets::button(ui, tr("Сбросить настройки"), ButtonKind::Quiet, true).clicked()
                {
                    reset = true;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::button(ui, tr("Закрыть"), ButtonKind::Primary, true).clicked()
                    {
                        close = true;
                    }
                });
            });
        });

        if reset {
            self.settings = Settings::default();
            let locales = i18n::system_locales();
            dialog.detected = i18n::resolve_system_language(&locales);
            i18n::set_language(self.settings.language.resolve(&locales));
            ctx.set_theme(self.settings.theme);
            ctx.set_zoom_factor(self.settings.ui_scale);
            changed = true;
        }

        if copied {
            self.notifier.set(tr("Путь скопирован").to_owned(), false);
        }

        if changed {
            self.persist_settings(ctx);
        }

        if !(close || should_close) {
            self.forms.settings = Some(dialog);
        }
    }
}
