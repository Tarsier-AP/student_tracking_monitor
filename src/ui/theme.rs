use eframe::egui;
use egui::style::WidgetVisuals;
use egui::{
    Color32, CornerRadius, FontId, Margin, Shadow, Stroke, TextStyle, Theme, ThemePreference,
    Visuals,
};

/// Colors used by the custom-painted parts of the interface.
///
/// The stock egui widgets read their colors from the [`Visuals`] installed below,
/// so both paths share one palette per theme.
#[derive(Clone, Copy)]
pub(crate) struct Palette {
    pub bg: Color32,
    pub card: Color32,
    pub raised: Color32,
    pub raised_hover: Color32,
    pub hairline: Color32,
    pub hairline_strong: Color32,
    pub text: Color32,
    pub secondary: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_fill: Color32,
    pub on_accent: Color32,
    pub green: Color32,
    pub amber: Color32,
    pub red: Color32,
    pub gray: Color32,
    pub yellow: Color32,
    pub error: Color32,
}

const DARK: Palette = Palette {
    bg: Color32::from_rgb(0x0b, 0x0d, 0x14),
    card: Color32::from_rgb(0x11, 0x14, 0x1c),
    raised: Color32::from_rgb(0x1a, 0x1e, 0x28),
    raised_hover: Color32::from_rgb(0x23, 0x29, 0x36),
    hairline: Color32::from_rgba_premultiplied(19, 20, 20, 20),
    hairline_strong: Color32::from_rgba_premultiplied(27, 28, 30, 34),
    text: Color32::from_rgb(0xee, 0xf0, 0xf5),
    secondary: Color32::from_rgb(0xa3, 0xa9, 0xb8),
    muted: Color32::from_rgb(0x7a, 0x82, 0x96),
    accent: Color32::from_rgb(0x5a, 0xaa, 0xff),
    accent_fill: Color32::from_rgb(0x00, 0x5c, 0x80),
    on_accent: Color32::from_rgb(0xee, 0xf0, 0xf5),
    green: Color32::from_rgb(0x4c, 0xc3, 0x8a),
    amber: Color32::from_rgb(0xe0, 0xa3, 0x3e),
    red: Color32::from_rgb(0xe5, 0x48, 0x4d),
    gray: Color32::from_rgb(0x6b, 0x72, 0x80),
    yellow: Color32::from_rgb(0xc9, 0xb4, 0x31),
    error: Color32::from_rgb(0xe5, 0x48, 0x4d),
};

const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(0xf5, 0xf7, 0xfa),
    card: Color32::from_rgb(0xff, 0xff, 0xff),
    raised: Color32::from_rgb(0xec, 0xef, 0xf4),
    raised_hover: Color32::from_rgb(0xe3, 0xe8, 0xef),
    hairline: Color32::from_rgba_premultiplied(0, 1, 2, 20),
    hairline_strong: Color32::from_rgba_premultiplied(0, 2, 4, 34),
    text: Color32::from_rgb(0x11, 0x18, 0x27),
    secondary: Color32::from_rgb(0x4b, 0x55, 0x65),
    muted: Color32::from_rgb(0x6b, 0x74, 0x87),
    accent: Color32::from_rgb(0x00, 0x69, 0xa8),
    accent_fill: Color32::from_rgb(0x90, 0xd1, 0xff),
    on_accent: Color32::from_rgb(0x00, 0x53, 0x7d),
    green: Color32::from_rgb(0x16, 0xa3, 0x4a),
    amber: Color32::from_rgb(0xb4, 0x53, 0x09),
    red: Color32::from_rgb(0xdc, 0x26, 0x26),
    gray: Color32::from_rgb(0x6b, 0x72, 0x80),
    yellow: Color32::from_rgb(0x8a, 0x6d, 0x00),
    error: Color32::from_rgb(0xdc, 0x26, 0x26),
};

pub(crate) fn palette(ctx: &egui::Context) -> Palette {
    match ctx.theme() {
        Theme::Dark => DARK,
        Theme::Light => LIGHT,
    }
}

pub(crate) fn install(ctx: &egui::Context) {
    ctx.set_theme(ThemePreference::System);

    for (theme, palette) in [(Theme::Dark, DARK), (Theme::Light, LIGHT)] {
        let mut style = (*ctx.style_of(theme)).clone();

        style
            .text_styles
            .insert(TextStyle::Heading, FontId::proportional(22.0));
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(14.0));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(14.0));
        style
            .text_styles
            .insert(TextStyle::Small, FontId::proportional(12.0));
        style
            .text_styles
            .insert(TextStyle::Monospace, FontId::monospace(12.0));

        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
        style.spacing.window_margin = Margin::same(20);
        style.spacing.menu_margin = Margin::same(6);
        style.spacing.indent = 16.0;
        style.spacing.interact_size.y = 28.0;
        style.spacing.combo_width = 160.0;
        style.spacing.text_edit_width = 200.0;
        style.spacing.scroll.floating = true;
        style.spacing.scroll.bar_width = 8.0;
        style.spacing.scroll.floating_width = 4.0;

        style.visuals = visuals(palette, theme == Theme::Dark);
        ctx.set_style_of(theme, style);
    }
}

fn visuals(palette: Palette, dark: bool) -> Visuals {
    let mut visuals = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.panel_fill = palette.bg;
    visuals.window_fill = palette.card;
    visuals.window_stroke = Stroke::new(1.0, palette.hairline);
    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.window_shadow = Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: if dark {
            Color32::from_black_alpha(140)
        } else {
            Color32::from_black_alpha(28)
        },
    };
    visuals.menu_corner_radius = CornerRadius::same(10);
    visuals.popup_shadow = Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: if dark {
            Color32::from_black_alpha(120)
        } else {
            Color32::from_black_alpha(24)
        },
    };

    visuals.extreme_bg_color = palette.raised;
    visuals.text_edit_bg_color = Some(palette.raised);
    visuals.faint_bg_color = palette.card;
    visuals.code_bg_color = palette.raised;
    visuals.hyperlink_color = palette.accent;
    visuals.warn_fg_color = palette.amber;
    visuals.error_fg_color = palette.error;
    visuals.weak_text_alpha = 0.75;
    visuals.disabled_alpha = 0.45;
    visuals.striped = false;
    visuals.button_frame = true;

    visuals.selection.bg_fill = palette.accent_fill;
    visuals.selection.stroke = Stroke::new(1.0, palette.on_accent);

    let hairline = Stroke::new(1.0, palette.hairline);
    let strong = Stroke::new(1.0, palette.hairline_strong);
    let text = Stroke::new(1.0, palette.text);

    visuals.widgets.noninteractive = WidgetVisuals {
        bg_fill: palette.card,
        weak_bg_fill: palette.card,
        bg_stroke: hairline,
        fg_stroke: Stroke::new(1.0, palette.secondary),
        corner_radius: CornerRadius::same(10),
        expansion: 0.0,
    };
    visuals.widgets.inactive = WidgetVisuals {
        bg_fill: palette.raised,
        weak_bg_fill: palette.raised,
        bg_stroke: hairline,
        fg_stroke: text,
        corner_radius: CornerRadius::same(8),
        expansion: 0.0,
    };
    visuals.widgets.hovered = WidgetVisuals {
        bg_fill: palette.raised_hover,
        weak_bg_fill: palette.raised_hover,
        bg_stroke: strong,
        fg_stroke: text,
        corner_radius: CornerRadius::same(8),
        expansion: 0.0,
    };
    visuals.widgets.active = WidgetVisuals {
        bg_fill: palette.raised_hover,
        weak_bg_fill: palette.raised_hover,
        bg_stroke: Stroke::new(1.0, palette.accent),
        fg_stroke: text,
        corner_radius: CornerRadius::same(8),
        expansion: 0.0,
    };
    visuals.widgets.open = visuals.widgets.hovered;

    visuals
}
