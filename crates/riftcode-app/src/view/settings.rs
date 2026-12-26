use iced::widget::{
    Space, button, checkbox, column, container, pick_list, row, scrollable, text, text_input,
};
use iced::{Alignment, Element, Length};
use riftcode_agent::is_command_available;
use riftcode_core::{AccessMode, ProviderProtocol, ReasoningEffort, api_key_status};

use crate::state::{AppState, Message};
use crate::theme::{
    Palette, accent_btn_style, bold_font, composer_menu_style, composer_pick_style, flat_bg,
    ghost_btn_style, panel_style, search_input_style, subtle_btn_style,
};

pub fn view(state: &AppState, p: Palette) -> Element<'_, Message> {
    let header = row![
        column![
            text("Settings")
                .size(22)
                .font(bold_font())
                .color(p.text_primary),
            text("Providers, OS keyring credentials, models, and defaults.")
                .size(12)
                .color(p.text_muted),
        ]
        .spacing(2),
        Space::new().width(Length::Fill),
        button(text("Done").size(12))
            .padding([7, 16])
            .style(accent_btn_style(p))
            .on_press(Message::CloseSettings),
    ]
    .align_y(Alignment::Center);

    let general = container(
        column![
            text("GENERAL").size(10).color(p.text_muted),
            row![
                text("Default access mode")
                    .size(13)
                    .color(p.text_secondary)
                    .width(200),
                pick_list(
                    AccessMode::ALL,
                    Some(state.config.default_access_mode),
                    Message::SetDefaultAccessMode,
                )
                .text_size(12)
                .padding([6, 10])
                .style(composer_pick_style(p))
                .menu_style(composer_menu_style(p)),
            ]
            .align_y(Alignment::Center),
            row![
                text("Default reasoning effort")
                    .size(13)
                    .color(p.text_secondary)
                    .width(200),
                pick_list(
                    ReasoningEffort::ALL,
                    Some(state.config.default_reasoning_effort),
                    Message::SetDefaultReasoning,
                )
                .text_size(12)
                .padding([6, 10])
                .style(composer_pick_style(p))
                .menu_style(composer_menu_style(p)),
            ]
            .align_y(Alignment::Center),
            checkbox(state.config.auto_git_checkpoints)
                .label("Create automatic Git stash checkpoint before first edit in a turn")
                .on_toggle(Message::ToggleAutoCheckpoints)
                .size(16)
                .text_size(12),
        ]
        .spacing(12),
    )
    .padding(16)
    .width(Length::Fill)
    .style(panel_style(p.bg_panel, p.border, 12.0));

    let mut prov_list = column![].spacing(4).width(196);
    for prov in &state.config.providers {
        let selected = state.selected_provider_id == prov.id;
        let status_dot = if !prov.enabled {
            ("off", p.text_muted)
        } else if prov.protocol == ProviderProtocol::CliHarness {
            let found = prov
                .cli_command
                .as_deref()
                .is_some_and(is_command_available);
            if found {
                ("cli", p.success)
            } else {
                ("missing", p.text_muted)
            }
        } else if api_key_status(prov).is_present() || prov.id == "ollama" {
            ("ready", p.success)
        } else {
            ("key", p.warning)
        };
        prov_list = prov_list.push(
            button(
                row![
                    text(&prov.name)
                        .size(12)
                        .color(p.text_primary)
                        .width(Length::Fill),
                    text(status_dot.0).size(10).color(status_dot.1),
                ]
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([8, 10])
            .style(ghost_btn_style(p, selected))
            .on_press(Message::SelectSettingsProvider(prov.id.clone())),
        );
    }

    let detail = if let Some(prov) = state.config.provider(&state.selected_provider_id) {
        let key_info = if prov.protocol == ProviderProtocol::CliHarness {
            let bin = prov.cli_command.as_deref().unwrap_or("");
            if is_command_available(bin) {
                format!("Found `{bin}` on PATH")
            } else {
                format!("`{bin}` not found on PATH")
            }
        } else {
            api_key_status(prov).label()
        };

        let mut models_col = column![].spacing(4);
        for m in &prov.models {
            models_col = models_col.push(
                container(
                    row![
                        checkbox(m.visible)
                            .on_toggle({
                                let pid = prov.id.clone();
                                let mid = m.id.clone();
                                move |_| Message::ToggleModelVisibility {
                                    provider_id: pid.clone(),
                                    model_id: mid.clone(),
                                }
                            })
                            .size(15),
                        column![
                            text(&m.display_name).size(12).color(p.text_primary),
                            text(&m.id).size(10).color(p.text_muted),
                        ]
                        .width(Length::Fill),
                        button(
                            text(if m.favorite { "★" } else { "☆" })
                                .size(13)
                                .color(if m.favorite { p.warning } else { p.text_muted }),
                        )
                        .padding([2, 6])
                        .style(ghost_btn_style(p, false))
                        .on_press(Message::ToggleModelFavorite {
                            provider_id: prov.id.clone(),
                            model_id: m.id.clone(),
                        }),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([6, 8])
                .style(flat_bg(p.bg_composer)),
            );
        }

        let mut body = column![
            row![
                column![
                    text(&prov.name)
                        .size(16)
                        .font(bold_font())
                        .color(p.text_primary),
                    text(format!("{} · {}", prov.protocol.label(), key_info))
                        .size(11)
                        .color(p.text_muted),
                ]
                .spacing(2),
                Space::new().width(Length::Fill),
                button(text(if prov.enabled { "Enabled" } else { "Disabled" }).size(11))
                    .padding([5, 10])
                    .style(subtle_btn_style(
                        p,
                        if prov.enabled {
                            p.success_soft
                        } else {
                            p.bg_elevated
                        },
                        if prov.enabled {
                            p.success
                        } else {
                            p.text_muted
                        },
                        p.border,
                    ))
                    .on_press(Message::ToggleProviderEnabled(prov.id.clone())),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(12);

        if prov.protocol != ProviderProtocol::CliHarness {
            body = body.push(
                column![
                    text("API key (OS Keychain / Credential Manager / Secret Service)")
                        .size(11)
                        .color(p.text_secondary),
                    row![
                        text_input("Paste API key…", &state.api_key_input)
                            .secure(true)
                            .size(12)
                            .padding([7, 10])
                            .width(Length::Fill)
                            .style(search_input_style(p))
                            .on_input(Message::ApiKeyInputChanged),
                        button(text("Save").size(11))
                            .padding([7, 12])
                            .style(accent_btn_style(p))
                            .on_press(Message::SaveApiKey),
                        button(text("Clear").size(11))
                            .padding([7, 10])
                            .style(subtle_btn_style(p, p.bg_elevated, p.danger, p.border))
                            .on_press(Message::ClearApiKey),
                    ]
                    .spacing(6),
                ]
                .spacing(5),
            );
            body = body.push(
                column![
                    text("Base URL").size(11).color(p.text_secondary),
                    row![
                        text_input("https://...", &state.endpoint_url_input)
                            .size(12)
                            .padding([7, 10])
                            .width(Length::Fill)
                            .style(search_input_style(p))
                            .on_input(Message::EndpointUrlChanged),
                        button(text("Save URL").size(11))
                            .padding([7, 12])
                            .style(subtle_btn_style(p, p.bg_elevated, p.text_primary, p.border))
                            .on_press(Message::SaveEndpointUrl),
                    ]
                    .spacing(6),
                ]
                .spacing(5),
            );
        }

        body = body.push(text("MODELS").size(10).color(p.text_muted));
        body = body.push(models_col);
        body = body.push(
            row![
                text_input("model-id", &state.custom_model_id_input)
                    .size(12)
                    .padding([6, 9])
                    .width(Length::Fill)
                    .style(search_input_style(p))
                    .on_input(Message::CustomModelIdChanged),
                text_input("Display name", &state.custom_model_name_input)
                    .size(12)
                    .padding([6, 9])
                    .width(Length::Fill)
                    .style(search_input_style(p))
                    .on_input(Message::CustomModelNameChanged),
                button(text("+ Add").size(11))
                    .padding([6, 12])
                    .style(accent_btn_style(p))
                    .on_press(Message::AddCustomModel),
            ]
            .spacing(6),
        );

        container(body)
            .padding(16)
            .width(Length::Fill)
            .style(panel_style(p.bg_panel, p.border, 12.0))
    } else {
        container(text("Select a provider.").color(p.text_muted))
            .padding(16)
            .width(Length::Fill)
    };

    let providers_card = row![
        container(prov_list)
            .padding(8)
            .style(panel_style(p.bg_panel, p.border, 12.0)),
        detail,
    ]
    .spacing(12)
    .width(Length::Fill);

    container(
        scrollable(
            column![header, general, providers_card]
                .spacing(16)
                .padding([20, 24])
                .width(Length::Fill),
        )
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(flat_bg(p.bg_base))
    .into()
}
