use iced::Color;
use riftcode_core::ThemeMode;

/// Deep plum-obsidian palette matching the ultra-clean aesthetic of modern AI coding agents,
/// paired with crisp electric-violet accents and a high-contrast light mode.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_base: Color,
    pub bg_sidebar: Color,
    pub bg_panel: Color,
    pub bg_elevated: Color,
    pub bg_composer: Color,
    pub bg_code: Color,
    pub bg_hover: Color,
    pub border: Color,
    pub border_subtle: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_text: Color,
    pub link_lavender: Color,
    pub success: Color,
    pub success_soft: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub warning: Color,
    pub info: Color,
}

impl Palette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self {
                bg_base: Color::from_rgb8(15, 11, 22), // deep velvety plum-black (#0F0B16)
                bg_sidebar: Color::from_rgb8(21, 17, 31), // subtle lifted sidebar (#15111F)
                bg_panel: Color::from_rgb8(26, 22, 36), // edited-files card (#1A1624)
                bg_elevated: Color::from_rgb8(42, 36, 56), // active thread / buttons (#2A2438)
                bg_composer: Color::from_rgb8(31, 27, 44), // floating composer pill (#1F1B2C)
                bg_code: Color::from_rgb8(34, 29, 48), // inline code chip (#221D30)
                bg_hover: Color::from_rgb8(48, 41, 64), // smooth hover tint
                border: Color::from_rgb8(50, 44, 69),  // crisp 1px hairline (#322C45)
                border_subtle: Color::from_rgb8(38, 32, 51), // row divider (#262033)
                text_primary: Color::from_rgb8(243, 241, 248),
                text_secondary: Color::from_rgb8(186, 179, 204),
                text_muted: Color::from_rgb8(122, 114, 142),
                accent: Color::from_rgb8(126, 58, 242), // electric violet (#7E3AF2)
                accent_hover: Color::from_rgb8(146, 86, 250),
                accent_text: Color::from_rgb8(255, 255, 255),
                link_lavender: Color::from_rgb8(180, 152, 252),
                success: Color::from_rgb8(74, 222, 128), // crisp emerald (+N)
                success_soft: Color::from_rgba8(74, 222, 128, 0.14),
                danger: Color::from_rgb8(248, 113, 113), // soft coral-rose (-M)
                danger_soft: Color::from_rgba8(248, 113, 113, 0.14),
                warning: Color::from_rgb8(251, 191, 36),
                info: Color::from_rgb8(167, 139, 250),
            },
            ThemeMode::Light => Self {
                bg_base: Color::from_rgb8(250, 249, 252),
                bg_sidebar: Color::from_rgb8(242, 240, 247),
                bg_panel: Color::from_rgb8(255, 255, 255),
                bg_elevated: Color::from_rgb8(236, 233, 245),
                bg_composer: Color::from_rgb8(255, 255, 255),
                bg_code: Color::from_rgb8(240, 237, 248),
                bg_hover: Color::from_rgb8(229, 224, 240),
                border: Color::from_rgb8(216, 210, 230),
                border_subtle: Color::from_rgb8(232, 228, 242),
                text_primary: Color::from_rgb8(24, 18, 36),
                text_secondary: Color::from_rgb8(76, 66, 98),
                text_muted: Color::from_rgb8(126, 116, 148),
                accent: Color::from_rgb8(109, 40, 217),
                accent_hover: Color::from_rgb8(124, 58, 237),
                accent_text: Color::from_rgb8(255, 255, 255),
                link_lavender: Color::from_rgb8(109, 40, 217),
                success: Color::from_rgb8(22, 163, 74),
                success_soft: Color::from_rgba8(22, 163, 74, 0.12),
                danger: Color::from_rgb8(220, 38, 38),
                danger_soft: Color::from_rgba8(220, 38, 38, 0.12),
                warning: Color::from_rgb8(217, 119, 6),
                info: Color::from_rgb8(109, 40, 217),
            },
        }
    }
}

pub fn iced_theme(mode: ThemeMode) -> iced::Theme {
    match mode {
        ThemeMode::Dark => iced::Theme::TokyoNightStorm,
        ThemeMode::Light => iced::Theme::Light,
    }
}

pub fn panel_style(
    bg: Color,
    border: Color,
    radius: f32,
) -> impl Fn(&iced::Theme) -> iced::widget::container::Style {
    move |_t| iced::widget::container::Style {
        background: Some(bg.into()),
        border: iced::Border {
            color: border,
            width: 1.0,
            radius: radius.into(),
        },
        ..Default::default()
    }
}

pub fn flat_bg(bg: Color) -> impl Fn(&iced::Theme) -> iced::widget::container::Style {
    move |_t| iced::widget::container::Style {
        background: Some(bg.into()),
        ..Default::default()
    }
}

pub fn accent_btn_style(
    p: Palette,
) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
    accent_pill_style(p, 10.0)
}

pub fn accent_pill_style(
    p: Palette,
    radius: f32,
) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
    move |_t, status| {
        let bg = match status {
            iced::widget::button::Status::Hovered => p.accent_hover,
            iced::widget::button::Status::Pressed => Color {
                r: (p.accent.r - 0.08).max(0.0),
                g: (p.accent.g - 0.08).max(0.0),
                b: (p.accent.b - 0.08).max(0.0),
                a: 1.0,
            },
            iced::widget::button::Status::Disabled => p.bg_elevated,
            _ => p.accent,
        };
        iced::widget::button::Style {
            background: Some(bg.into()),
            text_color: if matches!(status, iced::widget::button::Status::Disabled) {
                p.text_muted
            } else {
                p.accent_text
            },
            border: iced::Border {
                radius: radius.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn ghost_btn_style(
    p: Palette,
    active: bool,
) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
    move |_t, status| {
        let bg = match status {
            iced::widget::button::Status::Hovered => p.bg_hover,
            iced::widget::button::Status::Pressed => p.bg_elevated,
            _ if active => p.bg_elevated,
            _ => Color::TRANSPARENT,
        };
        let text_color = if active {
            p.text_primary
        } else {
            p.text_secondary
        };
        iced::widget::button::Style {
            background: Some(bg.into()),
            text_color,
            border: iced::Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn subtle_btn_style(
    p: Palette,
    bg_idle: Color,
    fg: Color,
    border: Color,
) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
    subtle_pill_style(p, bg_idle, fg, border, 8.0)
}

pub fn subtle_pill_style(
    p: Palette,
    bg_idle: Color,
    fg: Color,
    border: Color,
    radius: f32,
) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
    move |_t, status| {
        let bg = match status {
            iced::widget::button::Status::Hovered => p.bg_hover,
            iced::widget::button::Status::Pressed => p.bg_elevated,
            _ => bg_idle,
        };
        iced::widget::button::Style {
            background: Some(bg.into()),
            text_color: fg,
            border: iced::Border {
                color: border,
                width: 1.0,
                radius: radius.into(),
            },
            ..Default::default()
        }
    }
}

/// Blend two colors smoothly by `t` in `[0.0, 1.0]` for breathing/glow animations.
pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

/// Seamless borderless text input matching the floating plum-obsidian composer pill.
pub fn composer_input_style(
    p: Palette,
) -> impl Fn(&iced::Theme, iced::widget::text_input::Status) -> iced::widget::text_input::Style {
    move |_t, _status| iced::widget::text_input::Style {
        background: Color::TRANSPARENT.into(),
        border: iced::Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 0.0.into(),
        },
        icon: p.text_muted,
        placeholder: p.text_muted,
        value: p.text_primary,
        selection: Color {
            a: 0.35,
            ..p.accent
        },
    }
}

/// Clean translucent dropdown trigger matching the composer toolbar in the reference UI.
pub fn composer_pick_style(
    p: Palette,
) -> impl Fn(&iced::Theme, iced::widget::pick_list::Status) -> iced::widget::pick_list::Style {
    move |_t, status| {
        let bg = match status {
            iced::widget::pick_list::Status::Hovered
            | iced::widget::pick_list::Status::Opened { .. } => p.bg_hover,
            _ => Color::TRANSPARENT,
        };
        iced::widget::pick_list::Style {
            text_color: p.text_secondary,
            placeholder_color: p.text_muted,
            handle_color: p.text_muted,
            background: bg.into(),
            border: iced::Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 8.0.into(),
            },
        }
    }
}

/// Matching plum-obsidian popup menu for dropdown pickers.
pub fn composer_menu_style(
    p: Palette,
) -> impl Fn(&iced::Theme) -> iced::widget::overlay::menu::Style {
    move |_t| iced::widget::overlay::menu::Style {
        background: p.bg_panel.into(),
        border: iced::Border {
            color: p.border,
            width: 1.0,
            radius: 10.0.into(),
        },
        text_color: p.text_secondary,
        selected_text_color: p.text_primary,
        selected_background: p.bg_elevated.into(),
        shadow: iced::Shadow::default(),
    }
}

/// Helper for bold UI font weight.
pub fn bold_font() -> iced::Font {
    iced::Font {
        weight: iced::font::Weight::Semibold,
        ..iced::Font::DEFAULT
    }
}

/// Custom plum-obsidian search input style for sidebar.
pub fn search_input_style(
    p: Palette,
) -> impl Fn(&iced::Theme, iced::widget::text_input::Status) -> iced::widget::text_input::Style {
    move |_t, status| {
        let border_color = match status {
            iced::widget::text_input::Status::Focused { .. } => p.accent,
            _ => p.border,
        };
        iced::widget::text_input::Style {
            background: p.bg_composer.into(),
            border: iced::Border {
                color: border_color,
                width: 1.0,
                radius: 8.0.into(),
            },
            icon: p.text_muted,
            placeholder: p.text_muted,
            value: p.text_primary,
            selection: Color {
                a: 0.35,
                ..p.accent
            },
        }
    }
}
