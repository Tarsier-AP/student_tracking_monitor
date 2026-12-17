use eframe::egui;
use eframe::egui::{
    Align, Align2, Color32, CursorIcon, FontId, Frame, Id, Label, Layout, Margin, Pos2, Response,
    RichText, Role, Sense, Shadow, Shape, Stroke, StrokeKind, Theme, Ui, Vec2, WidgetInfo,
};

use super::theme::{Palette, palette};
use crate::i18n::tr;
use crate::models::{ComputerAvailability, PresenceStatus};

pub(crate) fn computer_led(
    palette: Palette,
    availability: ComputerAvailability,
    occupied: usize,
    max: usize,
) -> Color32 {
    match availability {
        ComputerAvailability::Offline => palette.gray,
        ComputerAvailability::Maintenance => palette.yellow,
        ComputerAvailability::Online if occupied == 0 => palette.green,
        ComputerAvailability::Online if occupied < max => palette.amber,
        ComputerAvailability::Online => palette.red,
    }
}

pub(crate) fn presence_led(palette: Palette, presence: PresenceStatus) -> Color32 {
    match presence {
        PresenceStatus::AtComputer => palette.green,
        PresenceStatus::Waiting => palette.amber,
        PresenceStatus::Absent => palette.gray,
    }
}

pub(crate) fn blend(from: Color32, to: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;

    Color32::from_rgba_premultiplied(
        mix(from.r(), to.r()),
        mix(from.g(), to.g()),
        mix(from.b(), to.b()),
        mix(from.a(), to.a()),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ButtonKind {
    Primary,
    Secondary,
    Quiet,
    Danger,
}

#[derive(Clone, Copy)]
pub(crate) enum Icon {
    Sun,
    Moon,
    Contrast,
    Sliders,
}

pub(crate) fn icon_button(ui: &mut Ui, icon: Icon, tooltip: &str) -> Response {
    let palette = palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let hovered = response.hovered();
    let bg = if hovered {
        palette.raised
    } else {
        palette.card
    };
    let color = if hovered {
        palette.text
    } else {
        palette.secondary
    };
    let center = rect.center();
    let painter = ui.painter();

    if hovered {
        painter.rect_filled(rect, 8.0, bg);
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            8.0,
            Stroke::new(1.0, palette.accent),
            StrokeKind::Inside,
        );
    }

    match icon {
        Icon::Sun => {
            painter.circle_filled(center, 3.5, color);
            for i in 0..8 {
                let direction = Vec2::angled(i as f32 * std::f32::consts::TAU / 8.0);
                painter.line_segment(
                    [center + direction * 6.0, center + direction * 9.0],
                    Stroke::new(1.5, color),
                );
            }
        }
        Icon::Moon => {
            painter.circle_filled(center, 7.0, color);
            painter.circle_filled(center + Vec2::new(3.5, -2.5), 6.5, bg);
        }
        Icon::Contrast => {
            painter.circle_stroke(center, 7.0, Stroke::new(1.5, color));
            let half: Vec<Pos2> = (0..=24)
                .map(|i| {
                    let angle =
                        std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 24.0;
                    center + Vec2::angled(angle) * 7.0
                })
                .collect();
            painter.add(Shape::convex_polygon(half, color, Stroke::NONE));
        }
        Icon::Sliders => {
            let stroke = Stroke::new(1.5, color);

            for (y, knob_x) in [(-5.0, -3.0), (0.0, 3.0), (5.0, -1.0)] {
                let line_y = center.y + y;
                painter.line_segment(
                    [
                        Pos2::new(center.x - 7.0, line_y),
                        Pos2::new(center.x + 7.0, line_y),
                    ],
                    stroke,
                );
                let knob = Pos2::new(center.x + knob_x, line_y);
                painter.circle_filled(knob, 2.4, bg);
                painter.circle_stroke(knob, 2.4, stroke);
            }
        }
    }

    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, tooltip));
    response
        .on_hover_text(tooltip)
        .on_hover_cursor(CursorIcon::PointingHand)
}

#[derive(Default)]
pub(crate) struct FormAction {
    pub save: bool,
    pub cancel: bool,
}

pub(crate) fn button(ui: &mut Ui, text: &str, kind: ButtonKind, enabled: bool) -> Response {
    button_with(ui, text, kind, enabled, 14.0, egui::vec2(14.0, 7.0))
}

pub(crate) fn small_button(ui: &mut Ui, text: &str, kind: ButtonKind, enabled: bool) -> Response {
    button_with(ui, text, kind, enabled, 12.0, egui::vec2(8.0, 4.0))
}

fn button_with(
    ui: &mut Ui,
    text: &str,
    kind: ButtonKind,
    enabled: bool,
    font_size: f32,
    padding: Vec2,
) -> Response {
    let palette = palette(ui.ctx());
    let text_color = if enabled {
        match kind {
            ButtonKind::Primary => palette.on_accent,
            ButtonKind::Danger => palette.red,
            ButtonKind::Secondary | ButtonKind::Quiet => palette.text,
        }
    } else {
        palette.muted
    };

    let galley =
        ui.painter()
            .layout_no_wrap(text.to_owned(), FontId::proportional(font_size), text_color);
    let size = galley.size() + padding * 2.0;
    let (rect, response) = ui.allocate_exact_size(
        size,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );

    let hovered = enabled && response.hovered();
    let bg = match (enabled, kind, hovered) {
        (false, ButtonKind::Primary, _) => palette.raised,
        (false, _, _) => Color32::TRANSPARENT,
        (true, ButtonKind::Primary, true) => blend(palette.accent_fill, Color32::WHITE, 0.08),
        (true, ButtonKind::Primary, false) => palette.accent_fill,
        (true, ButtonKind::Secondary, true) => palette.raised_hover,
        (true, ButtonKind::Secondary, false) => palette.raised,
        (true, ButtonKind::Quiet, true) => palette.raised,
        (true, ButtonKind::Quiet, false) => Color32::TRANSPARENT,
        (true, ButtonKind::Danger, true) => {
            Color32::from_rgba_unmultiplied(palette.red.r(), palette.red.g(), palette.red.b(), 28)
        }
        (true, ButtonKind::Danger, false) => Color32::TRANSPARENT,
    };

    let painter = ui.painter();
    if bg.a() > 0 {
        painter.rect_filled(rect, 8.0, bg);
    }
    if matches!(kind, ButtonKind::Secondary) || (!enabled && matches!(kind, ButtonKind::Primary)) {
        painter.rect_stroke(
            rect,
            8.0,
            Stroke::new(1.0, palette.hairline),
            StrokeKind::Inside,
        );
    }
    if enabled && response.has_focus() {
        painter.rect_stroke(
            rect,
            8.0,
            Stroke::new(1.0, palette.accent),
            StrokeKind::Inside,
        );
    }
    painter.galley(rect.center() - galley.size() * 0.5, galley, text_color);

    response.on_hover_cursor(if enabled {
        CursorIcon::PointingHand
    } else {
        CursorIcon::Default
    })
}

pub(crate) fn tab_button(ui: &mut Ui, selected: bool, text: &str) -> Response {
    let palette = palette(ui.ctx());
    let color = if selected {
        palette.text
    } else {
        palette.secondary
    };
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(14.0), color);
    let (rect, response) =
        ui.allocate_exact_size(galley.size() + egui::vec2(20.0, 14.0), Sense::click());

    let bg = if selected {
        palette.raised
    } else if response.hovered() {
        palette.card
    } else {
        Color32::TRANSPARENT
    };
    if bg.a() > 0 {
        ui.painter().rect_filled(rect, 8.0, bg);
    }
    if selected {
        let bar = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 8.0, rect.bottom() - 2.0),
            egui::pos2(rect.right() - 8.0, rect.bottom()),
        );
        ui.painter().rect_filled(bar, 1.0, palette.accent);
    }
    ui.painter()
        .galley(rect.center() - galley.size() * 0.5, galley, color);

    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub(crate) struct Row<'a> {
    pub title: &'a str,
    pub meta: &'a str,
    pub led: Color32,
    pub leading: Option<&'a str>,
    pub right: Option<(&'a str, Color32)>,
}

pub(crate) fn list_row(ui: &mut Ui, selected: bool, row: Row<'_>) -> Response {
    let palette = palette(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 48.0), Sense::click());

    let hovered = response.hovered();
    let bg = if selected {
        palette.raised
    } else if hovered {
        palette.card
    } else {
        Color32::TRANSPARENT
    };
    if bg.a() > 0 {
        ui.painter().rect_filled(rect, 8.0, bg);
    }
    if selected {
        let bar = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 1.0, rect.top() + 9.0),
            egui::pos2(rect.left() + 3.0, rect.bottom() - 9.0),
        );
        ui.painter().rect_filled(bar, 1.0, palette.accent);
    }

    let painter = ui.painter().with_clip_rect(rect);
    let mut x = rect.left() + 14.0;

    if let Some(leading) = row.leading {
        painter.text(
            egui::pos2(x, rect.center().y),
            Align2::LEFT_CENTER,
            leading,
            FontId::monospace(12.0),
            palette.muted,
        );
        x += 30.0;
    }

    painter.circle_filled(egui::pos2(x + 4.0, rect.top() + 20.0), 3.5, row.led);
    painter.text(
        egui::pos2(x + 14.0, rect.top() + 8.0),
        Align2::LEFT_TOP,
        row.title,
        FontId::proportional(14.0),
        palette.text,
    );
    painter.text(
        egui::pos2(x + 14.0, rect.bottom() - 8.0),
        Align2::LEFT_BOTTOM,
        row.meta,
        FontId::proportional(12.0),
        palette.secondary,
    );

    if let Some((right, color)) = row.right {
        painter.text(
            egui::pos2(rect.right() - 14.0, rect.center().y),
            Align2::RIGHT_CENTER,
            right,
            FontId::monospace(12.0),
            color,
        );
    }

    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub(crate) fn divider(ui: &mut Ui) {
    let palette = palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(1.0, palette.hairline),
    );
}

pub(crate) fn section_title(ui: &mut Ui, title: &str) {
    let palette = palette(ui.ctx());
    ui.add_space(14.0);
    divider(ui);
    ui.add_space(8.0);
    ui.label(RichText::new(title).size(12.0).color(palette.muted));
    ui.add_space(2.0);
}

pub(crate) fn detail(ui: &mut Ui, label: &str, value: &str) {
    let palette = palette(ui.ctx());
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(RichText::new(label).size(11.0).color(palette.muted));
        ui.label(RichText::new(value).size(13.0).color(palette.text));
    });
}

pub(crate) fn status_line(ui: &mut Ui, color: Color32, text: &str) {
    let palette = palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 3.5, color);
        ui.add(Label::new(RichText::new(text).size(12.0).color(palette.secondary)).truncate());
    });
}

pub(crate) fn stat_card(
    ui: &mut Ui,
    width: f32,
    label: &str,
    figure: &str,
    detail: &str,
    ratio: Option<f32>,
) {
    let palette = palette(ui.ctx());
    let frame = Frame::NONE
        .fill(palette.card)
        .stroke(Stroke::new(1.0, palette.hairline))
        .corner_radius(12.0)
        .inner_margin(Margin::same(16));

    frame.show(ui, |ui| {
        ui.set_width((width - 32.0).max(80.0));
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(RichText::new(label).size(12.0).color(palette.muted));
        ui.label(
            RichText::new(figure)
                .monospace()
                .size(26.0)
                .color(palette.text),
        );
        if let Some(ratio) = ratio {
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 4.0), Sense::hover());
            ui.painter().rect_filled(rect, 2.0, palette.raised);
            let filled = egui::Rect::from_min_max(
                rect.min,
                egui::pos2(
                    rect.left() + rect.width() * ratio.clamp(0.0, 1.0),
                    rect.bottom(),
                ),
            );
            ui.painter().rect_filled(filled, 2.0, palette.accent);
        }
        if !detail.is_empty() {
            ui.add_space(2.0);
            ui.label(RichText::new(detail).size(12.0).color(palette.secondary));
        }
    });
}

pub(crate) fn empty_state(ui: &mut Ui, title: &str, hint: &str) {
    let palette = palette(ui.ctx());
    ui.add_space(48.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(title).size(15.0).color(palette.secondary));
        if !hint.is_empty() {
            ui.add_space(4.0);
            ui.label(RichText::new(hint).size(12.0).color(palette.muted));
        }
    });
}

pub(crate) fn field(ui: &mut Ui, label: &str, value: &mut String) {
    let palette = palette(ui.ctx());
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(RichText::new(label).size(12.0).color(palette.muted));
        ui.add(
            egui::TextEdit::singleline(value)
                .desired_width(f32::INFINITY)
                .margin(Margin {
                    left: 10,
                    right: 10,
                    top: 8,
                    bottom: 8,
                }),
        );
    });
}

pub(crate) fn field_multiline(ui: &mut Ui, label: &str, value: &mut String, rows: usize) {
    let palette = palette(ui.ctx());
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(RichText::new(label).size(12.0).color(palette.muted));
        ui.add(
            egui::TextEdit::multiline(value)
                .desired_width(f32::INFINITY)
                .desired_rows(rows)
                .margin(Margin {
                    left: 10,
                    right: 10,
                    top: 8,
                    bottom: 8,
                }),
        );
    });
}

pub(crate) fn modal<R>(
    ctx: &egui::Context,
    id: &str,
    width: f32,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> (R, bool) {
    let palette = palette(ctx);
    let frame = Frame::NONE
        .fill(palette.card)
        .stroke(Stroke::new(1.0, palette.hairline))
        .corner_radius(14.0)
        .inner_margin(Margin::same(20))
        .shadow(Shadow {
            offset: [0, 10],
            blur: 28,
            spread: 0,
            color: if ctx.theme() == Theme::Dark {
                Color32::from_black_alpha(140)
            } else {
                Color32::from_black_alpha(28)
            },
        });

    let response = egui::Modal::new(Id::unique(id))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(width);
            add_contents(ui)
        });

    let should_close = response.should_close();
    (response.inner, should_close)
}

pub(crate) fn modal_title(ui: &mut Ui, title: &str) {
    let palette = palette(ui.ctx());
    ui.label(RichText::new(title).size(18.0).color(palette.text));
}

pub(crate) fn form_footer(
    ui: &mut Ui,
    save_label: &str,
    save_kind: ButtonKind,
    save_enabled: bool,
) -> FormAction {
    let mut action = FormAction::default();

    ui.add_space(16.0);
    ui.horizontal(|ui| {
        if button(ui, tr("Отмена"), ButtonKind::Quiet, true).clicked() {
            action.cancel = true;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if button(ui, save_label, save_kind, save_enabled).clicked() {
                action.save = true;
            }
        });
    });

    action
}

pub(crate) fn link(ui: &mut Ui, text: &str, url: &str) {
    ui.add(egui::Hyperlink::from_label_and_url(
        RichText::new(text).size(12.0),
        url,
    ));
}

pub(crate) fn label_value_grid(
    ui: &mut Ui,
    id_salt: &str,
    rows: &[(&str, String)],
    label_width: f32,
) {
    let palette = palette(ui.ctx());
    egui::Grid::new(id_salt)
        .num_columns(2)
        .spacing(egui::vec2(12.0, 6.0))
        .show(ui, |ui| {
            for (label, value) in rows {
                ui.add_sized(
                    [label_width, 16.0],
                    Label::new(RichText::new(*label).size(12.0).color(palette.muted)),
                );
                ui.add(Label::new(RichText::new(value).size(13.0).color(palette.text)).wrap());
                ui.end_row();
            }
        });
}
