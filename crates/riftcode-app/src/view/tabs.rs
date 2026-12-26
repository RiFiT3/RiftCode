use iced::widget::{button, container, row, scrollable, text};
use iced::{Alignment, Element, Length};
use riftcode_core::SplitMode;

use crate::state::{AppState, Message};
use crate::theme::{Palette, flat_bg, ghost_btn_style, lerp_color};

pub fn view(state: &AppState, p: Palette) -> Element<'_, Message> {
    let mut left_tools = row![].spacing(4).align_y(Alignment::Center);
    if !state.config.sidebar_visible {
        left_tools = left_tools.push(
            button(text("◧").size(14).color(p.text_secondary))
                .padding([4, 8])
                .style(ghost_btn_style(p, false))
                .on_press(Message::ToggleSidebar),
        );
    }

    // Minimal airy tab strip — only show pill borders on active tab when multiple tabs exist
    let mut tabs_row = row![].spacing(4).align_y(Alignment::Center);
    let show_multiple = state.open_tabs.len() > 1;
    let pulse = state.motion.pulse();

    if show_multiple {
        for tab_id in &state.open_tabs {
            let title = state
                .thread_by_id(tab_id)
                .map(|t| t.title.as_str())
                .unwrap_or("Chat");
            let active = state.active_thread_id.as_deref() == Some(tab_id.as_str());
            let running = state.live_turns.contains_key(tab_id);
            let dot_color = lerp_color(p.accent, p.link_lavender, pulse);

            let label_row = if running {
                row![
                    text("●").size(9).color(dot_color),
                    text(title).size(12).color(if active {
                        p.text_primary
                    } else {
                        p.text_secondary
                    }),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
            } else {
                row![text(title).size(12).color(if active {
                    p.text_primary
                } else {
                    p.text_secondary
                })]
            };

            let tab_btn = button(label_row)
                .padding([4, 10])
                .style(ghost_btn_style(p, active))
                .on_press(Message::SelectThread(tab_id.clone()));
            let close_btn = button(text("×").size(12).color(p.text_muted))
                .padding([4, 5])
                .style(ghost_btn_style(p, false))
                .on_press(Message::CloseTab(tab_id.clone()));

            tabs_row = tabs_row.push(
                row![tab_btn, close_btn]
                    .spacing(0)
                    .align_y(Alignment::Center),
            );
        }
        tabs_row = tabs_row.push(
            button(text("+").size(13).color(p.text_muted))
                .padding([3, 8])
                .style(ghost_btn_style(p, false))
                .on_press(Message::NewThread),
        );
    }

    let split_btn = button(
        text(if state.split_mode == SplitMode::SplitRight {
            "Single"
        } else {
            "Split"
        })
        .size(11)
        .color(if state.split_mode == SplitMode::SplitRight {
            p.link_lavender
        } else {
            p.text_muted
        }),
    )
    .padding([4, 9])
    .style(ghost_btn_style(
        p,
        state.split_mode == SplitMode::SplitRight,
    ))
    .on_press(Message::SetSplitMode(
        if state.split_mode == SplitMode::SplitRight {
            SplitMode::Single
        } else {
            SplitMode::SplitRight
        },
    ));

    let diff_count = state
        .active_thread_id
        .as_deref()
        .and_then(|id| state.file_changes.get(id))
        .map(|v| v.len())
        .unwrap_or(0);
    let diff_lbl = if diff_count > 0 {
        format!("Changes ({diff_count})")
    } else {
        "Changes".to_string()
    };
    let diff_btn = button(text(diff_lbl).size(11).color(if state.show_diff_pane {
        p.link_lavender
    } else {
        p.text_muted
    }))
    .padding([4, 9])
    .style(ghost_btn_style(p, state.show_diff_pane))
    .on_press(Message::ToggleDiffPane);

    container(
        row![
            left_tools,
            container(
                scrollable(tabs_row).direction(scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::hidden()
                ))
            )
            .width(Length::Fill)
            .clip(true),
            split_btn,
            diff_btn,
        ]
        .spacing(8)
        .padding([8, 16])
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .style(flat_bg(p.bg_base))
    .into()
}
