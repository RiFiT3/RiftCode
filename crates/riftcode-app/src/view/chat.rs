use std::collections::BTreeMap;

use iced::widget::{
    Space, button, column, container, pick_list, row, scrollable, text, text_input,
};
use iced::{Alignment, Color, Element, Font, Length};
use riftcode_core::{
    AccessMode, ApprovalDecision, ChangeStatus, ChatMessage, DiffLineKind, FileChange, MessageRole,
    ReasoningEffort, ToolCallRecord, ToolStatus, parse_unified_diff,
};

use crate::icons;
use crate::markdown::render_markdown;
use crate::state::{AppState, Message};
use crate::theme::{
    Palette, accent_pill_style, bold_font, composer_input_style, composer_menu_style,
    composer_pick_style, flat_bg, ghost_btn_style, lerp_color, panel_style, subtle_pill_style,
};

pub fn view_pane<'a>(
    state: &'a AppState,
    p: Palette,
    thread_id: &'a str,
    is_secondary: bool,
) -> Element<'a, Message> {
    let Some(thread) = state.thread_by_id(thread_id) else {
        return container(
            text("Select or create a chat.")
                .size(14)
                .color(p.text_muted),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into();
    };

    let ws_name = state.workspace_name_for_thread(thread);
    let ws_root = state.workspace_root_for_thread(thread);
    let branch = if is_secondary {
        thread.worktree_branch.clone()
    } else {
        state.git_branch_label.clone()
    };
    let live = state.live_turns.get(thread_id);
    let is_running = live.is_some();
    let pulse = state.motion.pulse();

    let msgs = state
        .messages
        .get(thread_id)
        .map(|v| v.as_slice())
        .unwrap_or(&[]);
    let changes = state
        .file_changes
        .get(thread_id)
        .map(|v| v.as_slice())
        .unwrap_or(&[]);

    // Centered crisp reading column (tight balanced rhythm so full 4-file card fits cleanly!)
    let mut feed = column![].spacing(12).max_width(780).width(Length::Fill);

    if msgs.is_empty() && live.is_none() {
        feed = feed.push(welcome_card(p, &ws_name));
    } else {
        for msg in msgs {
            if msg.role == MessageRole::Tool {
                continue;
            }
            feed = feed.push(render_message(state, p, msg));
        }
        if !changes.is_empty() {
            feed = feed.push(render_edited_files_card(
                p,
                ws_root.display().to_string(),
                changes,
            ));
        }
    }

    if let Some(l) = live {
        let dot_color = lerp_color(p.accent, p.link_lavender, pulse);
        let label_color = lerp_color(p.text_muted, p.link_lavender, pulse);

        if !l.reasoning.is_empty() {
            feed = feed.push(
                container(
                    column![
                        row![
                            text("●").size(9).color(dot_color),
                            text("Thinking…").size(12).color(label_color),
                        ]
                        .spacing(7)
                        .align_y(Alignment::Center),
                        text(&l.reasoning).size(12).color(p.text_secondary),
                    ]
                    .spacing(6),
                )
                .padding([10, 12])
                .width(Length::Fill)
                .style(panel_style(p.bg_panel, p.border_subtle, 12.0)),
            );
        }
        if !l.text.is_empty() {
            feed = feed.push(
                column![
                    render_markdown(&l.text, p),
                    text("▍").size(13).color(dot_color),
                ]
                .spacing(2),
            );
        } else if l.reasoning.is_empty() && l.active_tools.is_empty() {
            feed = feed.push(
                row![
                    text("●").size(10).color(dot_color),
                    text("Working…").size(13).color(label_color),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        for tc in &l.active_tools {
            feed = feed.push(render_tool_pill(state, p, tc));
        }
        if let Some((req, _)) = &l.pending_approval {
            feed = feed.push(render_approval_bar(p, thread_id, req));
        }
    }

    let centered_feed = container(
        scrollable(
            container(feed)
                .width(Length::Fill)
                .align_x(Alignment::Center)
                .padding([6, 24]),
        )
        .height(Length::Fill)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill);

    // Floating rounded composer pill matching reference geometry & tight inline controls
    let draft = if is_secondary {
        &state.secondary_draft
    } else {
        &state.composer_draft
    };
    let on_input = if is_secondary {
        Message::SecondaryComposerChanged
    } else {
        Message::ComposerChanged
    };
    let on_send = if is_secondary {
        Message::SendSecondaryPrompt
    } else {
        Message::SendPrompt
    };

    let input = text_input("Do something…", draft)
        .size(13.5)
        .padding([8, 6])
        .style(composer_input_style(p))
        .on_input(on_input)
        .on_submit(on_send.clone());

    let plus_btn = button(
        container(icons::plus(14.0, p.text_secondary))
            .width(28)
            .height(28)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
    )
    .padding(0)
    .style(subtle_pill_style(
        p,
        p.bg_elevated,
        p.text_secondary,
        p.border,
        99.0,
    ))
    .on_press(Message::OpenFolderDialog);

    let access_picker = row![
        icons::shield(13.5, p.text_secondary),
        pick_list(
            AccessMode::ALL,
            Some(thread.access_mode),
            Message::SelectAccessMode,
        )
        .text_size(12)
        .padding([3, 4])
        .style(composer_pick_style(p))
        .menu_style(composer_menu_style(p)),
    ]
    .spacing(3)
    .align_y(Alignment::Center);

    let is_plan = thread.access_mode == AccessMode::Plan;
    let plan_btn = button(
        row![
            icons::plan(
                13.5,
                if is_plan {
                    p.link_lavender
                } else {
                    p.text_secondary
                },
            ),
            text("Plan").size(12).color(if is_plan {
                p.link_lavender
            } else {
                p.text_secondary
            }),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding([4, 8])
    .style(ghost_btn_style(p, is_plan))
    .on_press(Message::TogglePlanMode);

    let model_choices = state.model_choices();
    let current_model = state.current_model_choice(thread);
    let model_picker = pick_list(model_choices, current_model, Message::SelectModel)
        .text_size(12)
        .padding([3, 4])
        .style(composer_pick_style(p))
        .menu_style(composer_menu_style(p));

    let effort_picker = pick_list(
        ReasoningEffort::ALL,
        Some(thread.reasoning_effort),
        Message::SelectReasoningEffort,
    )
    .text_size(12)
    .padding([3, 4])
    .style(composer_pick_style(p))
    .menu_style(composer_menu_style(p));

    let can_send = !draft.trim().is_empty();
    let send_bg_idle = Color::from_rgb8(82, 52, 162); // signature soft violet send circle
    let send_btn: Element<'a, Message> = if is_running {
        button(
            container(text("■").size(10).color(p.accent_text))
                .width(34)
                .height(34)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .padding(0)
        .style(accent_pill_style(p, 99.0))
        .on_press(Message::StopTurn(thread_id.to_string()))
        .into()
    } else if can_send {
        button(
            container(icons::arrow_up(16.0, p.accent_text))
                .width(34)
                .height(34)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .padding(0)
        .style(accent_pill_style(p, 99.0))
        .on_press(on_send)
        .into()
    } else {
        button(
            container(icons::arrow_up(16.0, p.accent_text))
                .width(34)
                .height(34)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .padding(0)
        .style(subtle_pill_style(
            p,
            send_bg_idle,
            p.accent_text,
            Color::TRANSPARENT,
            99.0,
        ))
        .on_press(on_send)
        .into()
    };

    let composer_border = if is_running {
        lerp_color(p.border, p.accent, pulse * 0.65)
    } else {
        p.border
    };

    let composer = container(
        column![
            input,
            row![
                plus_btn,
                access_picker,
                plan_btn,
                Space::new().width(Length::Fill),
                model_picker,
                effort_picker,
                send_btn,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(8),
    )
    .padding([10, 14])
    .max_width(780)
    .width(Length::Fill)
    .style(panel_style(p.bg_composer, composer_border, 18.0));

    // Ultra-clean branch + folder strip right underneath composer (exact match!)
    let branch_text = branch.unwrap_or_else(|| "main".to_string());
    let footer_strip = container(
        row![
            row![
                icons::branch(12.5, p.text_muted),
                text(branch_text).size(11.5).color(p.text_muted),
                icons::chev_down(11.0, p.text_muted),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
            button(
                row![
                    icons::folder(12.5, p.text_muted),
                    text(ws_name).size(11.5).color(p.text_muted),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding([2, 6])
            .style(ghost_btn_style(p, false))
            .on_press(Message::OpenFolderDialog),
            Space::new().width(Length::Fill),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .max_width(780)
    .width(Length::Fill);

    let bottom_dock = container(
        column![composer, footer_strip]
            .spacing(6)
            .align_x(Alignment::Center)
            .width(Length::Fill),
    )
    .padding([4, 24])
    .width(Length::Fill)
    .align_x(Alignment::Center);

    container(
        column![centered_feed, bottom_dock]
            .height(Length::Fill)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(flat_bg(p.bg_base))
    .into()
}

fn welcome_card(p: Palette, ws_name: &str) -> Element<'static, Message> {
    let starters = [
        (
            "Explain codebase",
            "List the project files and give me a concise architecture overview.",
        ),
        (
            "Fix a bug",
            "Inspect the repository for potential bugs, panics, or edge-case issues.",
        ),
        (
            "Review changes",
            "Check git status and summarize any pending diffs.",
        ),
    ];

    let mut starter_row = row![].spacing(10).width(Length::Fill);
    for (title, prompt) in starters {
        starter_row = starter_row.push(
            button(
                column![
                    text(title).size(12.5).color(p.text_primary),
                    text("Run task →").size(11).color(p.link_lavender),
                ]
                .spacing(4),
            )
            .padding([14, 16])
            .width(Length::Fill)
            .style(subtle_pill_style(
                p,
                p.bg_panel,
                p.text_primary,
                p.border,
                14.0,
            ))
            .on_press(Message::QuickPrompt(prompt.to_string())),
        );
    }

    container(
        column![
            Space::new().height(80),
            text("RiftCode")
                .size(30)
                .font(bold_font())
                .color(p.text_primary),
            text(format!(
                "Pure Rust coding agent inside {ws_name} — zero Electron, ~25 MiB RAM."
            ))
            .size(13)
            .color(p.text_muted),
            Space::new().height(16),
            starter_row,
        ]
        .spacing(10)
        .align_x(Alignment::Center)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .into()
}

fn render_message<'a>(
    state: &'a AppState,
    p: Palette,
    msg: &'a ChatMessage,
) -> Element<'a, Message> {
    match msg.role {
        MessageRole::User => container(
            container(text(&msg.content).size(13).color(p.text_primary))
                .padding([8, 14])
                .max_width(640)
                .style(panel_style(p.bg_elevated, p.border, 13.0)),
        )
        .width(Length::Fill)
        .align_x(Alignment::End)
        .into(),
        _ => {
            let mut body = column![].spacing(7).width(Length::Fill);

            if let Some(ref reasoning) = msg.reasoning
                && !reasoning.trim().is_empty()
            {
                let expanded = state.expanded_reasoning.contains(&msg.id);
                let time_hint = msg
                    .elapsed_ms
                    .map(|ms| format!("Worked for {:.1}s", ms as f64 / 1000.0))
                    .unwrap_or_else(|| "Reasoning".to_string());
                body = body.push(
                    button(
                        text(if expanded {
                            format!("▾ {time_hint}")
                        } else {
                            format!("▸ {time_hint}")
                        })
                        .size(11.5)
                        .color(p.text_muted),
                    )
                    .padding([1, 2])
                    .style(ghost_btn_style(p, false))
                    .on_press(Message::ToggleReasoning(msg.id.clone())),
                );
                if expanded {
                    body = body.push(
                        container(text(reasoning).size(12).color(p.text_secondary))
                            .padding([8, 12])
                            .width(Length::Fill)
                            .style(panel_style(p.bg_panel, p.border_subtle, 10.0)),
                    );
                }
            }

            if !msg.content.trim().is_empty() {
                body = body.push(render_markdown(&msg.content, p));
            }

            for tc in &msg.tool_calls {
                body = body.push(render_tool_pill(state, p, tc));
            }

            // Crisp vector Copy + Diff icons matching reference action row
            let copy_content = msg.content.clone();
            let action_row = row![
                button(icons::copy(13.5, p.text_muted))
                    .padding([3, 5])
                    .style(ghost_btn_style(p, false))
                    .on_press(Message::CopyText(copy_content)),
                button(icons::diff_split(13.5, p.text_muted))
                    .padding([3, 5])
                    .style(ghost_btn_style(p, false))
                    .on_press(Message::ToggleDiffPane),
            ]
            .spacing(4);

            body = body.push(action_row);
            body.into()
        }
    }
}

/// Signature folder-grouped "Edited N files" card showing nested subdirectories and all files cleanly!
fn render_edited_files_card<'a>(
    p: Palette,
    root_label: String,
    changes: &'a [FileChange],
) -> Element<'a, Message> {
    let count = changes.len();
    let title = if count == 1 {
        "Edited 1 file".to_string()
    } else {
        format!("Edited {count} files")
    };
    let has_pending = changes.iter().any(|c| c.status != ChangeStatus::Reverted);
    let subtitle = if has_pending {
        "Changes applied · View ↗"
    } else {
        "Changes reverted · View ↗"
    };

    let header = row![
        container(icons::edit_file(16.0, p.text_primary))
            .width(32)
            .height(32)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(panel_style(p.bg_elevated, p.border, 9.0)),
        column![
            text(title).size(13).font(bold_font()).color(p.text_primary),
            text(subtitle).size(11).color(p.text_muted),
        ]
        .spacing(1)
        .width(Length::Fill),
        button(
            row![
                text("Undo").size(12).color(p.text_secondary),
                icons::undo(12.5, p.text_secondary),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([5, 10])
        .style(ghost_btn_style(p, false))
        .on_press(Message::RevertAllChanges),
        button(text("View").size(12).color(p.text_primary))
            .padding([5, 14])
            .style(subtle_pill_style(
                p,
                p.bg_elevated,
                p.text_primary,
                p.border,
                99.0,
            ))
            .on_press(Message::ToggleDiffPane),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    // Group file changes by parent directory (subfolders first, root files at bottom — exact match!)
    let mut folders: BTreeMap<String, Vec<&FileChange>> = BTreeMap::new();
    let mut root_files: Vec<&FileChange> = Vec::new();
    for ch in changes.iter().take(12) {
        let norm = ch.file_path.replace('\\', "/");
        if let Some((dir, _name)) = norm.rsplit_once('/') {
            folders.entry(dir.to_string()).or_default().push(ch);
        } else {
            root_files.push(ch);
        }
    }

    let mut rows_col = column![].spacing(0).width(Length::Fill);
    rows_col = rows_col.push(
        container(
            row![
                icons::folder(12.5, p.text_muted),
                text(root_label).size(11).color(p.text_muted),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([7, 14])
        .width(Length::Fill)
        .style(flat_bg(p.bg_panel)),
    );

    for (dir, files) in folders {
        rows_col = rows_col.push(
            container(
                row![
                    Space::new().width(10),
                    icons::folder(12.0, p.text_muted),
                    text(dir).size(11).color(p.text_muted),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([4, 14])
            .width(Length::Fill)
            .style(flat_bg(p.bg_panel)),
        );
        for ch in files {
            let fname = ch
                .file_path
                .replace('\\', "/")
                .rsplit('/')
                .next()
                .unwrap_or(&ch.file_path)
                .to_string();
            rows_col = rows_col.push(file_change_row(p, ch, fname, 24.0));
        }
    }

    for ch in root_files {
        rows_col = rows_col.push(file_change_row(p, ch, ch.file_path.clone(), 0.0));
    }

    container(
        column![
            container(header).padding([10, 14]).width(Length::Fill),
            container(Space::new().height(1))
                .width(Length::Fill)
                .height(1)
                .style(flat_bg(p.border_subtle)),
            rows_col,
        ]
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .clip(true)
    .style(panel_style(p.bg_panel, p.border, 14.0))
    .into()
}

fn file_change_row<'a>(
    p: Palette,
    ch: &'a FileChange,
    display_name: String,
    indent: f32,
) -> Element<'a, Message> {
    let divider = container(Space::new().height(1))
        .width(Length::Fill)
        .height(1)
        .style(flat_bg(p.border_subtle));
    let btn = button(
        row![
            Space::new().width(indent),
            text(display_name)
                .size(12)
                .color(if ch.status == ChangeStatus::Reverted {
                    p.text_muted
                } else {
                    p.text_primary
                }),
            Space::new().width(Length::Fill),
            text(format!("+{}", ch.stats.additions))
                .size(11.5)
                .font(Font::MONOSPACE)
                .color(p.success),
            text(format!("−{}", ch.stats.deletions))
                .size(11.5)
                .font(Font::MONOSPACE)
                .color(p.danger),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([6, 14])
    .style(ghost_btn_style(p, false))
    .on_press(Message::SelectFileChange(ch.id.clone()));

    column![divider, btn].spacing(0).width(Length::Fill).into()
}

fn render_tool_pill<'a>(
    state: &'a AppState,
    p: Palette,
    tc: &'a ToolCallRecord,
) -> Element<'a, Message> {
    let badge_color = match tc.status {
        ToolStatus::Succeeded => p.success,
        ToolStatus::Failed | ToolStatus::Denied => p.danger,
        ToolStatus::PendingApproval | ToolStatus::Blocked => p.warning,
        ToolStatus::Running => p.link_lavender,
    };

    let stats_text = tc
        .diff_stats
        .map(|s| format!("+{} −{}", s.additions, s.deletions))
        .unwrap_or_default();

    let expanded = state.expanded_tools.contains(&tc.id);
    let header_btn = button(
        row![
            text(if expanded { "▾" } else { "▸" })
                .size(11)
                .color(p.text_muted),
            text(&tc.name)
                .size(12)
                .font(Font::MONOSPACE)
                .color(p.link_lavender),
            if !stats_text.is_empty() {
                Element::from(
                    text(stats_text)
                        .size(11)
                        .font(Font::MONOSPACE)
                        .color(p.success),
                )
            } else {
                Element::from(Space::new().width(0))
            },
            Space::new().width(Length::Fill),
            if let Some(ms) = tc.duration_ms {
                Element::from(text(format!("{ms}ms")).size(10.5).color(p.text_muted))
            } else {
                Element::from(Space::new().width(0))
            },
            text(tc.status.label()).size(11).color(badge_color),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([6, 10])
    .style(ghost_btn_style(p, false))
    .on_press(Message::ToggleToolOutput(tc.id.clone()));

    let mut content = column![header_btn].spacing(4);
    if expanded {
        content = content.push(
            container(
                text(&tc.arguments_json)
                    .size(11)
                    .font(Font::MONOSPACE)
                    .color(p.text_secondary),
            )
            .padding([8, 10])
            .width(Length::Fill)
            .style(flat_bg(p.bg_code)),
        );
        if !tc.output.is_empty() {
            content = content.push(
                container(
                    text(&tc.output)
                        .size(11)
                        .font(Font::MONOSPACE)
                        .color(p.text_primary),
                )
                .padding([8, 10])
                .width(Length::Fill)
                .style(flat_bg(p.bg_base)),
            );
        }
    }

    container(content)
        .width(Length::Fill)
        .style(panel_style(p.bg_panel, p.border_subtle, 10.0))
        .into()
}

fn render_approval_bar<'a>(
    p: Palette,
    thread_id: &'a str,
    req: &'a riftcode_core::PendingApproval,
) -> Element<'a, Message> {
    let mut col = column![
        row![
            text("APPROVAL").size(10).color(p.warning),
            text(&req.summary).size(13).color(p.text_primary),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(8);

    if let Some(ref diff) = req.preview_diff {
        let mut diff_col = column![].spacing(1);
        for line in parse_unified_diff(diff).into_iter().take(36) {
            let fg = match line.kind {
                DiffLineKind::Added => p.success,
                DiffLineKind::Removed => p.danger,
                DiffLineKind::HunkHeader => p.info,
                DiffLineKind::FileHeader => p.text_secondary,
                DiffLineKind::Context => p.text_muted,
            };
            diff_col = diff_col.push(text(line.text).size(11).font(Font::MONOSPACE).color(fg));
        }
        col = col.push(
            container(scrollable(diff_col).height(Length::Shrink))
                .padding(8)
                .max_height(210)
                .width(Length::Fill)
                .style(flat_bg(p.bg_base)),
        );
    } else {
        col = col.push(
            container(
                text(&req.arguments_pretty)
                    .size(11)
                    .font(Font::MONOSPACE)
                    .color(p.text_secondary),
            )
            .padding(8)
            .width(Length::Fill)
            .style(flat_bg(p.bg_base)),
        );
    }

    let actions = row![
        button(text("Allow once").size(12))
            .padding([6, 14])
            .style(accent_pill_style(p, 99.0))
            .on_press(Message::RespondApproval {
                thread_id: thread_id.to_string(),
                decision: ApprovalDecision::AllowOnce,
            }),
        button(text("Allow all").size(12))
            .padding([6, 14])
            .style(subtle_pill_style(
                p,
                p.success_soft,
                p.success,
                p.success,
                99.0,
            ))
            .on_press(Message::RespondApproval {
                thread_id: thread_id.to_string(),
                decision: ApprovalDecision::AllowAllInThread,
            }),
        button(text("Deny").size(12))
            .padding([6, 14])
            .style(subtle_pill_style(
                p,
                p.danger_soft,
                p.danger,
                p.danger,
                99.0
            ))
            .on_press(Message::RespondApproval {
                thread_id: thread_id.to_string(),
                decision: ApprovalDecision::Deny,
            }),
    ]
    .spacing(8);

    col = col.push(actions);

    container(col)
        .padding(14)
        .width(Length::Fill)
        .style(panel_style(p.bg_panel, p.warning, 14.0))
        .into()
}
