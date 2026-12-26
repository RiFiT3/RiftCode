pub mod chat;
pub mod diff_pane;
pub mod settings;
pub mod sidebar;
pub mod tabs;

use iced::widget::{Space, button, column, container, row, text};
use iced::{Alignment, Element, Length};
use riftcode_core::SplitMode;

use crate::state::{AppState, MainScreen, Message};
use crate::theme::{Palette, accent_pill_style, flat_bg, ghost_btn_style, panel_style};

pub fn view(state: &AppState) -> Element<'_, Message> {
    let p = Palette::for_mode(state.theme_mode());

    let mut root = row![sidebar::view(state, p)]
        .height(Length::Fill)
        .width(Length::Fill);

    let main_col = match state.screen {
        MainScreen::Settings => column![banner(state, p), settings::view(state, p)]
            .height(Length::Fill)
            .width(Length::Fill),
        MainScreen::Workspace => {
            let workspace_body: Element<'_, Message> =
                if let Some(active_id) = state.active_thread_id.as_deref() {
                    let primary = chat::view_pane(state, p, active_id, false);
                    let panes: Element<'_, Message> = if state.split_mode == SplitMode::SplitRight
                        && let Some(sec_id) = state.secondary_thread_id.as_deref()
                    {
                        row![
                            primary,
                            container(Space::new().width(1))
                                .width(1)
                                .height(Length::Fill)
                                .style(flat_bg(p.border_subtle)),
                            chat::view_pane(state, p, sec_id, true),
                        ]
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into()
                    } else {
                        primary
                    };

                    row![panes, diff_pane::view(state, p)]
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into()
                } else {
                    container(
                        column![
                            text("No open chats").size(16).color(p.text_primary),
                            button(text("+ New chat").size(12.5))
                                .padding([9, 16])
                                .style(accent_pill_style(p, 10.0))
                                .on_press(Message::NewThread),
                        ]
                        .spacing(12)
                        .align_x(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .into()
                };

            column![tabs::view(state, p), banner(state, p), workspace_body]
                .height(Length::Fill)
                .width(Length::Fill)
        }
    };

    root = root.push(main_col);

    container(root)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(flat_bg(p.bg_base))
        .into()
}

fn banner(state: &AppState, p: Palette) -> Element<'_, Message> {
    if let Some(ref err) = state.error_banner {
        container(
            row![
                text(err).size(12).color(p.danger).width(Length::Fill),
                button(text("×").size(12).color(p.danger))
                    .padding([2, 6])
                    .style(ghost_btn_style(p, false))
                    .on_press(Message::DismissBanner),
            ]
            .align_y(Alignment::Center),
        )
        .padding([6, 14])
        .width(Length::Fill)
        .style(panel_style(p.danger_soft, p.danger, 0.0))
        .into()
    } else if let Some(ref ok) = state.status_banner {
        container(
            row![
                text(ok)
                    .size(11.5)
                    .color(p.text_secondary)
                    .width(Length::Fill),
                button(text("×").size(12).color(p.text_muted))
                    .padding([2, 6])
                    .style(ghost_btn_style(p, false))
                    .on_press(Message::DismissBanner),
            ]
            .align_y(Alignment::Center),
        )
        .padding([5, 14])
        .width(Length::Fill)
        .style(panel_style(p.bg_panel, p.border_subtle, 0.0))
        .into()
    } else {
        Space::new().height(0).into()
    }
}
