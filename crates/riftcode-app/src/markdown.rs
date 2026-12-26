use iced::widget::{Row, column, container, row, text};
use iced::{Alignment, Element, Font, Length};

use crate::state::Message;
use crate::theme::{Palette, bold_font, flat_bg, panel_style};

/// Lightweight native Markdown-subset renderer for zero-WebView prose, bold text,
/// inline code chips, fenced code blocks, headings, and bullet lists.
pub fn render_markdown<'a>(source: &'a str, p: Palette) -> Element<'a, Message> {
    let mut blocks = column![].spacing(9).width(Length::Fill);
    let mut in_code = false;
    let mut code_lang = String::new();
    let mut code_buf = Vec::<&'a str>::new();

    for line in source.lines() {
        let trimmed = line.trim_start();
        if let Some(fence) = trimmed.strip_prefix("```") {
            if in_code {
                blocks = blocks.push(render_code_block(p, &code_lang, code_buf.join("\n")));
                code_buf.clear();
                code_lang.clear();
                in_code = false;
            } else {
                in_code = true;
                code_lang = fence.trim().to_string();
            }
            continue;
        }
        if in_code {
            code_buf.push(line);
            continue;
        }

        if trimmed.is_empty() {
            continue;
        }

        if let Some(h) = trimmed
            .strip_prefix("### ")
            .or_else(|| trimmed.strip_prefix("## "))
            .or_else(|| trimmed.strip_prefix("# "))
        {
            blocks = blocks.push(
                text(strip_md_markers(h))
                    .size(15)
                    .font(bold_font())
                    .color(p.text_primary),
            );
        } else if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            blocks = blocks.push(
                row![
                    text("•").size(13.5).color(p.text_secondary),
                    render_inline_line(item, p, 13.5),
                ]
                .spacing(9)
                .align_y(Alignment::Start),
            );
        } else {
            blocks = blocks.push(render_inline_line(line, p, 13.5));
        }
    }

    if in_code && !code_buf.is_empty() {
        blocks = blocks.push(render_code_block(p, &code_lang, code_buf.join("\n")));
    }

    blocks.into()
}

fn render_code_block<'a>(p: Palette, lang: &str, code: String) -> Element<'a, Message> {
    let mut col = column![].spacing(6).width(Length::Fill);
    if !lang.is_empty() {
        col = col.push(
            text(lang.to_string())
                .size(10)
                .font(Font::MONOSPACE)
                .color(p.text_muted),
        );
    }
    col = col.push(
        text(code)
            .size(12)
            .font(Font::MONOSPACE)
            .color(p.text_primary),
    );
    container(col)
        .padding([10, 12])
        .width(Length::Fill)
        .style(panel_style(p.bg_code, p.border, 10.0))
        .into()
}

fn render_inline_line<'a>(line: &'a str, p: Palette, size: f32) -> Element<'a, Message> {
    if !line.contains('`') && !line.contains("**") {
        return text(line).size(size).color(p.text_primary).into();
    }

    let mut spans: Vec<Element<'a, Message>> = Vec::new();
    let mut rest = line;

    while !rest.is_empty() {
        let next_tick = rest.find('`');
        let next_bold = rest.find("**");

        match (next_tick, next_bold) {
            (Some(ti), Some(bi)) if ti <= bi => {
                if ti > 0 {
                    push_words(&mut spans, &rest[..ti], size, Font::DEFAULT, p.text_primary);
                }
                let after = &rest[ti + 1..];
                if let Some(end) = after.find('`') {
                    let code = &after[..end];
                    spans.push(
                        container(
                            text(code)
                                .size(size - 1.5)
                                .font(Font::MONOSPACE)
                                .color(p.link_lavender),
                        )
                        .padding([1, 5])
                        .style(flat_bg(p.bg_code))
                        .into(),
                    );
                    rest = &after[end + 1..];
                } else {
                    push_words(&mut spans, rest, size, Font::DEFAULT, p.text_primary);
                    break;
                }
            }
            (Some(ti), None) => {
                if ti > 0 {
                    push_words(&mut spans, &rest[..ti], size, Font::DEFAULT, p.text_primary);
                }
                let after = &rest[ti + 1..];
                if let Some(end) = after.find('`') {
                    let code = &after[..end];
                    spans.push(
                        container(
                            text(code)
                                .size(size - 1.5)
                                .font(Font::MONOSPACE)
                                .color(p.link_lavender),
                        )
                        .padding([1, 5])
                        .style(flat_bg(p.bg_code))
                        .into(),
                    );
                    rest = &after[end + 1..];
                } else {
                    push_words(&mut spans, rest, size, Font::DEFAULT, p.text_primary);
                    break;
                }
            }
            (_, Some(bi)) => {
                if bi > 0 {
                    push_words(&mut spans, &rest[..bi], size, Font::DEFAULT, p.text_primary);
                }
                let after = &rest[bi + 2..];
                if let Some(end) = after.find("**") {
                    push_words(&mut spans, &after[..end], size, bold_font(), p.text_primary);
                    rest = &after[end + 2..];
                } else {
                    push_words(&mut spans, rest, size, Font::DEFAULT, p.text_primary);
                    break;
                }
            }
            (None, None) => {
                push_words(&mut spans, rest, size, Font::DEFAULT, p.text_primary);
                break;
            }
        }
    }

    Row::with_children(spans).spacing(4).wrap().into()
}

fn push_words<'a>(
    spans: &mut Vec<Element<'a, Message>>,
    segment: &'a str,
    size: f32,
    font: Font,
    color: iced::Color,
) {
    let trimmed = segment.trim();
    if trimmed.is_empty() {
        return;
    }
    for word in trimmed.split_whitespace() {
        spans.push(text(word).size(size).font(font).color(color).into());
    }
}

fn strip_md_markers(s: &str) -> String {
    s.replace("**", "").replace('`', "")
}
