use super::{Flow, Screen, layout, next_input, visible};
use crossterm::event::{Event, KeyCode};
use ratatui::{
    layout::{Constraint, Layout},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, Paragraph, Row, Table, TableState},
};

#[derive(Default)]
pub(in crate::terminal) struct HistoryView {
    filters_focused: bool,
    filter: usize,
    row: usize,
    offset: usize,
}

impl HistoryView {
    pub(in crate::terminal) fn show_results(&mut self) {
        self.filters_focused = false;
        self.row = 0;
        self.offset = 0;
    }
}

impl Screen {
    pub(in crate::terminal) fn history(
        &mut self,
        view: &mut HistoryView,
        values: &[String; 3],
        rows: &[[String; 5]],
    ) -> Flow<Option<usize>> {
        let labels = [
            format!("Account: {}", values[0]),
            format!("Category: {}", values[1]),
            format!("Date: {}", values[2]),
            "Clear filters".to_owned(),
        ];
        let active = Style::default().fg(Color::Cyan);
        let highlight = active.add_modifier(Modifier::REVERSED | Modifier::BOLD);
        let mut page = 1;
        let mut columns = 4;
        loop {
            self.terminal.draw(|frame| {
                let footer = if view.filters_focused {
                    "←/→ ↑/↓ Select filter   Enter Apply   Tab Transactions   Esc Back"
                } else {
                    "↑/↓ Rows   PgUp/PgDn Page   Tab Filters   Esc Back"
                };
                let area = layout(frame, &self.title, footer);
                columns = if area.width >= 128 { 4 } else { 2 };
                let [filters, results] = Layout::vertical([
                    Constraint::Length(2 + (4 / columns) as u16),
                    Constraint::Min(0),
                ])
                .areas(area);
                let block = Block::default()
                    .borders(Borders::ALL)
                    .title(" Filters ")
                    .border_style(if view.filters_focused {
                        active
                    } else {
                        Style::default()
                    });
                let inner = block.inner(filters);
                frame.render_widget(block, filters);
                let lines = Layout::vertical(vec![Constraint::Length(1); 4 / columns]).split(inner);
                for (row, (line, group)) in lines.iter().zip(labels.chunks(columns)).enumerate() {
                    let cells =
                        Layout::horizontal(vec![Constraint::Ratio(1, columns as u32); columns])
                            .spacing(1)
                            .split(*line);
                    for (index, label) in group.iter().enumerate() {
                        let selected = view.filters_focused && view.filter == index + row * columns;
                        let style = if selected {
                            highlight
                        } else {
                            Style::default()
                        };
                        frame.render_widget(
                            Paragraph::new(visible(label)).style(style),
                            cells[index],
                        );
                    }
                }
                let block = Block::default()
                    .borders(Borders::ALL)
                    .title(format!(" Transactions ({}) ", rows.len()))
                    .border_style(if view.filters_focused {
                        Style::default()
                    } else {
                        active
                    });
                let inner = block.inner(results);
                frame.render_widget(block, results);
                if rows.is_empty() {
                    frame.render_widget(Paragraph::new("No matching transactions."), inner);
                    return;
                }
                page = usize::from(inner.height.saturating_sub(1)).max(1);
                let widths = [
                    Constraint::Length(10),
                    Constraint::Percentage(20),
                    Constraint::Percentage(20),
                    Constraint::Length(21),
                    Constraint::Min(0),
                ];
                let header = Row::new(["Date", "Account", "Category", "Amount", "Description"])
                    .style(Style::default().add_modifier(Modifier::BOLD));
                view.offset = view.offset.clamp(
                    (view.row + 1).saturating_sub(page),
                    view.row.min(rows.len().saturating_sub(page)),
                );
                let table = Table::new(
                    rows.iter()
                        .skip(view.offset)
                        .take(page)
                        .map(|row| Row::new(row.iter().map(visible))),
                    widths,
                )
                .header(header)
                .row_highlight_style(if view.filters_focused {
                    Style::default()
                } else {
                    highlight
                });
                let mut state = TableState::default().with_selected(view.row - view.offset);
                frame.render_stateful_widget(table, inner, &mut state);
            })?;
            let Event::Key(key) = next_input()? else {
                continue;
            };
            match key.code {
                KeyCode::Esc => return Ok(None),
                KeyCode::Tab | KeyCode::BackTab => view.filters_focused = !view.filters_focused,
                KeyCode::Enter if view.filters_focused => return Ok(Some(view.filter)),
                KeyCode::Left if view.filters_focused => {
                    view.filter = view.filter.saturating_sub(1)
                }
                KeyCode::Right if view.filters_focused => view.filter = (view.filter + 1).min(3),
                KeyCode::Up if view.filters_focused && view.filter >= columns => {
                    view.filter -= columns
                }
                KeyCode::Down if view.filters_focused && view.filter + columns < 4 => {
                    view.filter += columns
                }
                _ if view.filters_focused || rows.is_empty() => {}
                key => {
                    let row = view.row;
                    let next = match key {
                        KeyCode::Up => row.saturating_sub(1),
                        KeyCode::Down => row + 1,
                        KeyCode::PageUp => row.saturating_sub(page),
                        KeyCode::PageDown => row + page,
                        KeyCode::Home => 0,
                        KeyCode::End => rows.len() - 1,
                        _ => continue,
                    };
                    view.row = next.min(rows.len() - 1);
                }
            }
        }
    }
}
