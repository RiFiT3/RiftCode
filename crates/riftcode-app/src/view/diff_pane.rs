use iced::widget::{Space, button, column, container, row, scrollable, text};
use iced::{Alignment, Element, Font, Length};
use riftcode_core::{ChangeStatus, DiffLineKind, parse_unified_diff};

use crate::state::{AppState, Message};
use crate::theme::{Palette, flat_bg, ghost_btn_style, panel_style, subtle_pill_style};

pub fn view(state: &AppState, p: Palette) -> Element<'_, Message> {
    let w = state.motion.diff_width();
    if w < 2.0 {
        return Space::new().width(0).height(Length::Fill).into();
    }

    let header = row![
        text("Changes").size(13.5).color(p.text_primary),
        Space::new().width(Length::Fill),
        button(text("+ Worktree").size(10.5).color(p.link_lavender))
            .padding([4, 7])
            .style(ghost_btn_style(p, false))
            .on_press(Message::NewWorktreeThread),
        button(text("Refresh git").size(11).color(p.text_secondary))
            .padding([4, 8])
            .style(ghost_btn_style(p, false))
            .on_press(Message::RefreshGitDiff),
        button(text("×").size(14).color(p.text_muted))
            .padding([2, 6])
            .style(ghost_btn_style(p, false))
            .on_press(Message::ToggleDiffPane),
    ]
    .spacing(5)
    .align_y(Alignment::Center);

    let changes = state
        .active_thread_id
        .as_deref()
        .and_then(|id| state.file_changes.get(id))
        .map(|v| v.as_slice())
        .unwrap_or(&[]);

    let mut content = column![].spacing(10).width(Length::Fill);

    if changes.is_empty() {
        if let Some(ref git_diff) = state.git_diff_snapshot {
            content = content.push(text("Working tree git diff").size(11).color(p.text_muted));
            content = content.push(render_diff_lines(p, git_diff));
        } else {
            content = content.push(
                text("No file edits recorded in this thread yet.\nEdit a file or click Refresh git to view uncommitted diffs.")
                    .size(12)
                    .color(p.text_muted),
            );
        }
    } else {
        let mut file_chips = column![].spacing(4);
        let selected_id = state
            .selected_change_id
            .as_deref()
            .or_else(|| changes.first().map(|c| c.id.as_str()));

        for ch in changes {
            let active = selected_id == Some(ch.id.as_str());
            let status_color = match ch.status {
                ChangeStatus::Kept => p.success,
                ChangeStatus::Reverted => p.danger,
                ChangeStatus::PendingReview => p.warning,
            };
            let status_lbl = match ch.status {
                ChangeStatus::Kept => "Kept",
                ChangeStatus::Reverted => "Undone",
                ChangeStatus::PendingReview => "Applied",
            };
            file_chips = file_chips.push(
                button(
                    row![
                        text(&ch.file_path)
                            .size(11.5)
                            .color(p.text_primary)
                            .width(Length::Fill),
                        text(format!("+{}", ch.stats.additions))
                            .size(11)
                            .font(Font::MONOSPACE)
                            .color(p.success),
                        text(format!("−{}", ch.stats.deletions))
                            .size(11)
                            .font(Font::MONOSPACE)
                            .color(p.danger),
                        text(status_lbl).size(10).color(status_color),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([6, 9])
                .style(ghost_btn_style(p, active))
                .on_press(Message::SelectFileChange(ch.id.clone())),
            );
        }
        content = content.push(file_chips);

        if let Some(ch) = changes.iter().find(|c| Some(c.id.as_str()) == selected_id) {
            if ch.status == ChangeStatus::PendingReview {
                content = content.push(
                    row![
                        button(text("Keep").size(11.5))
                            .padding([5, 12])
                            .style(subtle_pill_style(
                                p,
                                p.success_soft,
                                p.success,
                                p.success,
                                99.0
                            ))
                            .on_press(Message::KeepChange(ch.id.clone())),
                        button(text("Undo ↩").size(11.5))
                            .padding([5, 12])
                            .style(subtle_pill_style(
                                p,
                                p.danger_soft,
                                p.danger,
                                p.danger,
                                99.0
                            ))
                            .on_press(Message::RevertChange(ch.id.clone())),
                    ]
                    .spacing(8),
                );
            }
            content = content.push(render_diff_lines(p, &ch.unified_diff));
        }
    }

    container(
        column![
            header,
            scrollable(content).height(Length::Fill).width(Length::Fill),
        ]
        .spacing(10)
        .padding(14)
        .height(Length::Fill),
    )
    .width(w)
    .height(Length::Fill)
    .clip(true)
    .style(panel_style(p.bg_sidebar, p.border_subtle, 0.0))
    .into()
}

fn render_diff_lines<'a>(p: Palette, raw_diff: &'a str) -> Element<'a, Message> {
    let mut lines_col = column![].spacing(1).width(Length::Fill);
    for line in parse_unified_diff(raw_diff).into_iter().take(400) {
        let (fg, bg) = match line.kind {
            DiffLineKind::Added => (p.success, p.success_soft),
            DiffLineKind::Removed => (p.danger, p.danger_soft),
            DiffLineKind::HunkHeader => (p.link_lavender, p.bg_panel),
            DiffLineKind::FileHeader => (p.text_primary, p.bg_panel),
            DiffLineKind::Context => (p.text_secondary, p.bg_base),
        };
        lines_col = lines_col.push(
            container(text(line.text).size(11).font(Font::MONOSPACE).color(fg))
                .padding([1, 7])
                .width(Length::Fill)
                .style(flat_bg(bg)),
        );
    }
    container(lines_col)
        .padding(4)
        .width(Length::Fill)
        .style(panel_style(p.bg_base, p.border_subtle, 10.0))
        .into()
}
