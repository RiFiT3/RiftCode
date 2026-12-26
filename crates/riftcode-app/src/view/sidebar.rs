use iced::widget::{Space, button, column, container, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::icons;
use crate::state::{AppState, MainScreen, Message};
use crate::theme::{
    Palette, accent_pill_style, bold_font, flat_bg, ghost_btn_style, lerp_color, panel_style,
    search_input_style,
};

pub fn view(state: &AppState, p: Palette) -> Element<'_, Message> {
    let w = state.motion.sidebar_width();
    if w < 2.0 {
        return Space::new().width(0).height(Length::Fill).into();
    }

    // Ultra-clean top bar: collapse sidebar + history back/forward vector icons
    let can_back = state.nav_cursor > 0;
    let can_fwd = state.nav_cursor + 1 < state.nav_history.len();
    let top_controls = row![
        button(icons::sidebar(15.0, p.text_secondary))
            .padding([5, 6])
            .style(ghost_btn_style(p, false))
            .on_press(Message::ToggleSidebar),
        button(icons::chev_left(
            15.0,
            if can_back {
                p.text_secondary
            } else {
                p.text_muted
            },
        ))
        .padding([5, 5])
        .style(ghost_btn_style(p, false))
        .on_press_maybe(can_back.then_some(Message::NavBack)),
        button(icons::chev_right(
            15.0,
            if can_fwd {
                p.text_secondary
            } else {
                p.text_muted
            },
        ))
        .padding([5, 5])
        .style(ghost_btn_style(p, false))
        .on_press_maybe(can_fwd.then_some(Message::NavForward)),
        Space::new().width(Length::Fill),
    ]
    .spacing(2)
    .align_y(Alignment::Center);

    // Brand row: crisp transparent flat orange curved whale mark + RiftCode + search vector icon
    let pulse = state.motion.pulse();
    let whale_mark = iced::widget::svg(iced::widget::svg::Handle::from_memory(
        include_bytes!("../../../../assets/logo.svg").as_slice(),
    ))
    .width(24)
    .height(24);
    let status_dot_color = if !state.live_turns.is_empty() {
        lerp_color(p.accent, p.link_lavender, pulse)
    } else {
        iced::Color::TRANSPARENT
    };
    let brand_row = row![
        whale_mark,
        row![
            text("Rift")
                .size(16.5)
                .font(bold_font())
                .color(p.text_primary),
            text("Code").size(16.5).color(p.text_secondary),
        ]
        .spacing(0),
        if !state.live_turns.is_empty() {
            Element::from(text("●").size(8).color(status_dot_color))
        } else {
            Element::from(Space::new().width(0))
        },
        Space::new().width(Length::Fill),
        button(icons::search(
            15.5,
            if state.search_open {
                p.link_lavender
            } else {
                p.text_muted
            },
        ))
        .padding([4, 6])
        .style(ghost_btn_style(p, state.search_open))
        .on_press(Message::ToggleSearch),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    // Clean "New chat" action row with crisp vector compose icon
    let new_chat = button(
        row![
            icons::compose(14.0, p.text_secondary),
            text("New chat").size(13).color(p.text_primary),
        ]
        .spacing(9)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([7, 8])
    .style(ghost_btn_style(p, false))
    .on_press(Message::NewThread);

    // Smoothly animated search input reveal
    let search_widget: Element<'_, Message> = if state.motion.search_bar.current > 0.05 {
        container(
            text_input("Search chats…", &state.search_query)
                .size(12)
                .padding([6, 9])
                .style(search_input_style(p))
                .on_input(Message::SearchChanged),
        )
        .padding([2, 2])
        .into()
    } else {
        Space::new().height(0).into()
    };

    // Grouped "Projects" tree: clean folder vector icon -> indented rounded active thread pill
    let query = state.search_query.trim().to_lowercase();
    let mut tree = column![].spacing(3).width(Length::Fill);

    if state.projects.is_empty() {
        let cwd_name = state
            .active_thread()
            .map(|t| state.workspace_name_for_thread(t))
            .unwrap_or_else(|| "local-workspace".to_string());
        tree = tree.push(
            button(
                row![
                    icons::folder(14.0, p.text_muted),
                    text(cwd_name).size(12.5).color(p.text_secondary),
                ]
                .spacing(9)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([6, 8])
            .style(ghost_btn_style(p, false))
            .on_press(Message::OpenFolderDialog),
        );
        push_threads(&mut tree, state, p, None, &query);
    } else {
        for proj in &state.projects {
            tree = tree.push(
                button(
                    row![
                        icons::folder(14.0, p.text_muted),
                        text(&proj.name).size(12.5).color(p.text_secondary),
                    ]
                    .spacing(9)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([6, 8])
                .style(ghost_btn_style(p, false))
                .on_press(Message::OpenFolderDialog),
            );
            push_threads(&mut tree, state, p, Some(proj.id.as_str()), &query);
        }
        push_threads(&mut tree, state, p, Some("__unassigned__"), &query);
    }

    // Bottom pinned footer: Settings gear + theme/help icon + electric-violet pill CTA
    let settings_row = row![
        button(
            row![
                icons::settings(14.5, p.text_muted),
                text(if state.screen == MainScreen::Settings {
                    "Back to chat"
                } else {
                    "Settings"
                })
                .size(12.5)
                .color(p.text_secondary),
            ]
            .spacing(9)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([6, 8])
        .style(ghost_btn_style(p, state.screen == MainScreen::Settings))
        .on_press(if state.screen == MainScreen::Settings {
            Message::CloseSettings
        } else {
            Message::OpenSettings
        }),
        button(match state.config.theme {
            riftcode_core::ThemeMode::Dark => icons::sun(14.0, p.text_muted),
            riftcode_core::ThemeMode::Light => icons::moon(14.0, p.text_muted),
        })
        .padding([5, 6])
        .style(ghost_btn_style(p, false))
        .on_press(Message::ToggleTheme),
        button(icons::help(14.5, p.text_muted))
            .padding([5, 6])
            .style(ghost_btn_style(p, false))
            .on_press(Message::OpenSettings),
    ]
    .spacing(2)
    .align_y(Alignment::Center);

    let has_any_key = state.config.providers.iter().any(|pr| {
        pr.enabled
            && pr.protocol != riftcode_core::ProviderProtocol::CliHarness
            && riftcode_core::api_key_status(pr).is_present()
    });
    let cta_label = if has_any_key {
        "Providers"
    } else {
        "Connect API key"
    };
    let cta_btn = button(
        container(
            text(cta_label)
                .size(13.5)
                .font(bold_font())
                .color(p.accent_text),
        )
        .width(Length::Fill)
        .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([10, 14])
    .style(accent_pill_style(p, 11.0))
    .on_press(Message::OpenSettings);

    container(
        column![
            top_controls,
            Space::new().height(4),
            brand_row,
            Space::new().height(2),
            new_chat,
            search_widget,
            Space::new().height(6),
            container(text("Projects").size(11.5).color(p.text_muted)).padding([0, 6]),
            scrollable(tree).height(Length::Fill),
            container(Space::new().height(1))
                .width(Length::Fill)
                .height(1)
                .style(flat_bg(p.border_subtle)),
            settings_row,
            cta_btn,
        ]
        .spacing(7)
        .padding([10, 12])
        .height(Length::Fill),
    )
    .width(w)
    .height(Length::Fill)
    .clip(true)
    .style(panel_style(p.bg_sidebar, p.border_subtle, 0.0))
    .into()
}

fn push_threads<'a>(
    col: &mut iced::widget::Column<'a, Message>,
    state: &'a AppState,
    p: Palette,
    project_filter: Option<&str>,
    query: &str,
) {
    for t in &state.threads {
        let matches_proj = match project_filter {
            None => true,
            Some("__unassigned__") => t.project_id.is_none(),
            Some(pid) => t.project_id.as_deref() == Some(pid),
        };
        if !matches_proj {
            continue;
        }
        if !query.is_empty() && !t.title.to_lowercase().contains(query) {
            continue;
        }
        let active = state.screen == MainScreen::Workspace
            && state.active_thread_id.as_deref() == Some(t.id.as_str());
        let running = state.live_turns.contains_key(&t.id);
        let prefix = if running { "● " } else { "" };
        let truncated = if t.title.chars().count() > 26 {
            let s: String = t.title.chars().take(25).collect();
            format!("{prefix}{s}…")
        } else {
            format!("{prefix}{}", t.title)
        };

        let btn = button(text(truncated).size(12.2).color(if active {
            p.text_primary
        } else {
            p.text_secondary
        }))
        .width(Length::Fill)
        .padding([7, 10])
        .style(ghost_btn_style(p, active))
        .on_press(Message::SelectThread(t.id.clone()));

        let indented = if active {
            let del = button(text("×").size(12).color(p.text_muted))
                .padding([4, 5])
                .style(ghost_btn_style(p, false))
                .on_press(Message::DeleteThread(t.id.clone()));
            row![Space::new().width(10), btn, del]
                .spacing(1)
                .align_y(Alignment::Center)
        } else {
            row![Space::new().width(10), btn]
                .spacing(0)
                .align_y(Alignment::Center)
        };

        *col = std::mem::replace(col, column![].spacing(3)).push(indented);
    }
}
