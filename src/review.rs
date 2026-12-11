use std::collections::BTreeSet;
use std::io::{self, IsTerminal};

use chrono::{DateTime, Utc};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style, Stylize};
use ratatui::widgets::{Block, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::Frame;

use crate::actions::Mutation;
use crate::models::UnifiedItem;

pub fn require_terminal() -> io::Result<()> {
    if io::stdin().is_terminal() && io::stdout().is_terminal() {
        Ok(())
    } else {
        Err(io::Error::other(
            "--interactive requires a terminal on stdin and stdout.",
        ))
    }
}

pub fn select(
    items: &[UnifiedItem],
    action: Option<Mutation<'_>>,
) -> io::Result<Option<Vec<usize>>> {
    let mut app = Review::new(items, action);
    let mut terminal = ratatui::init();
    // Unsupported terminals ignore this sequence. The plain 'r' key works on every terminal.
    #[cfg(unix)]
    let enhanced_keys = crossterm::execute!(
        terminal.backend_mut(),
        event::PushKeyboardEnhancementFlags(
            event::KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
                | event::KeyboardEnhancementFlags::REPORT_EVENT_TYPES,
        ),
    )
    .is_ok();
    let result = (|| loop {
        terminal.draw(|frame| app.render(frame))?;
        if let Event::Key(key) = event::read()? {
            match app.key(key) {
                Flow::Continue => {}
                Flow::Cancel => return Ok(None),
                Flow::Interrupt => {
                    return Err(io::Error::new(
                        io::ErrorKind::Interrupted,
                        "Review interrupted. Nothing changed.",
                    ));
                }
                Flow::Apply(selection) => return Ok(Some(selection)),
            }
        }
    })();
    #[cfg(unix)]
    if enhanced_keys {
        let _ = crossterm::execute!(terminal.backend_mut(), event::PopKeyboardEnhancementFlags);
    }
    let restored = ratatui::try_restore();
    result.and_then(|selection| restored.map(|()| selection))
}

enum Flow {
    Continue,
    Cancel,
    Interrupt,
    Apply(Vec<usize>),
}

struct Confirmation {
    items: Vec<usize>,
    cursor: ListState,
}

struct Details {
    text: String,
    link: Option<String>,
    scroll: u16,
}

struct Review<'a> {
    items: &'a [UnifiedItem],
    action: Option<Mutation<'a>>,
    visible: Vec<usize>,
    checked: BTreeSet<usize>,
    cursor: ListState,
    query: String,
    searching: bool,
    confirmation: Option<Confirmation>,
    details: Option<Details>,
    message: Option<String>,
}

impl<'a> Review<'a> {
    fn new(items: &'a [UnifiedItem], action: Option<Mutation<'a>>) -> Self {
        Self {
            items,
            action,
            visible: (0..items.len()).collect(),
            checked: BTreeSet::new(),
            cursor: ListState::default().with_selected((!items.is_empty()).then_some(0)),
            query: String::new(),
            searching: false,
            confirmation: None,
            details: None,
            message: None,
        }
    }

    fn filter(&mut self) {
        let query = self.query.to_lowercase();
        self.visible.clear();
        self.visible
            .extend(self.items.iter().enumerate().filter_map(|(i, item)| {
                (query.is_empty()
                    || [&item.subreddit, &item.title, &item.content, &item.id]
                        .iter()
                        .any(|value| value.to_lowercase().contains(&query)))
                .then_some(i)
            }));
        self.cursor = ListState::default().with_selected((!self.visible.is_empty()).then_some(0));
    }

    fn key(&mut self, key: KeyEvent) -> Flow {
        use KeyCode::*;

        if key.kind == KeyEventKind::Release {
            return Flow::Continue;
        }
        if key.code == Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Flow::Interrupt;
        }
        if key.kind == KeyEventKind::Repeat
            && !matches!(key.code, Up | Down | PageUp | PageDown | Backspace)
        {
            return Flow::Continue;
        }
        self.message = None;

        if let Some(details) = &mut self.details {
            match key.code {
                Esc => self.details = None,
                Up => details.scroll = details.scroll.saturating_sub(1),
                Down => details.scroll = details.scroll.saturating_add(1),
                PageUp => details.scroll = details.scroll.saturating_sub(10),
                PageDown => details.scroll = details.scroll.saturating_add(10),
                Char('o') => {
                    if let Some(link) = &details.link {
                        if let Err(error) = open::that_detached(link) {
                            self.message = Some(format!("Could not open the link: {error}"));
                        }
                    }
                }
                _ => {}
            }
        } else if let Some(confirmation) = &mut self.confirmation {
            match key.code {
                Esc => self.confirmation = None,
                Char('q') => return Flow::Cancel,
                Char('y') if key.modifiers.is_empty() => {
                    return Flow::Apply(std::mem::take(&mut confirmation.items));
                }
                Enter => {
                    if let Some(index) = current(&confirmation.cursor, &confirmation.items) {
                        self.details = Some(Details::new(&self.items[index]));
                    }
                }
                key => navigate(&mut confirmation.cursor, confirmation.items.len(), key),
            }
        } else if self.searching {
            match key.code {
                Enter | Esc => self.searching = false,
                Backspace => {
                    self.query.pop();
                    self.filter();
                }
                Char(ch)
                    if !key
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    self.query.push(ch);
                    self.filter();
                }
                code => navigate(&mut self.cursor, self.visible.len(), code),
            }
        } else {
            match key.code {
                Esc | Char('q') => return Flow::Cancel,
                Char('/') => self.searching = true,
                Char(' ') => {
                    if let Some(index) = current(&self.cursor, &self.visible) {
                        toggle(&mut self.checked, index);
                    }
                }
                Char('a') => self.checked.extend(self.visible.iter().copied()),
                Char('i') => {
                    for &index in &self.visible {
                        toggle(&mut self.checked, index);
                    }
                }
                Char('r') => self.confirm(),
                Enter if key.modifiers.contains(KeyModifiers::CONTROL) => self.confirm(),
                Enter => {
                    if let Some(index) = current(&self.cursor, &self.visible) {
                        self.details = Some(Details::new(&self.items[index]));
                    }
                }
                code => navigate(&mut self.cursor, self.visible.len(), code),
            }
        }
        Flow::Continue
    }

    fn confirm(&mut self) {
        if self.action.is_none() {
            self.message = Some("Browse only. Use --overwrite or --delete to make changes.".into());
        } else if self.checked.is_empty() {
            self.message = Some("Check at least one item to review it.".into());
        } else {
            self.confirmation = Some(Confirmation {
                items: self.checked.iter().copied().collect(),
                cursor: ListState::default().with_selected(Some(0)),
            });
        }
    }

    fn render(&mut self, frame: &mut Frame<'_>) {
        let [top, body, footer] = Layout::vertical([
            Constraint::Length(2),
            Constraint::Min(0),
            Constraint::Length(2),
        ])
        .areas(frame.area());

        let help = if let Some(details) = &mut self.details {
            frame.render_widget("Details (read only)".bold(), top);
            let block = Block::bordered();
            let text_area = block.inner(body);
            let paragraph = Paragraph::new(details.text.as_str()).wrap(Wrap { trim: false });
            let max_scroll = paragraph
                .line_count(text_area.width)
                .saturating_sub(usize::from(text_area.height));
            details.scroll = details
                .scroll
                .min(u16::try_from(max_scroll).unwrap_or(u16::MAX));
            frame.render_widget(paragraph.scroll((details.scroll, 0)).block(block), body);
            if details.link.is_some() {
                "↑/↓ or PgUp/PgDn scroll   o open link   Esc back"
            } else {
                "↑/↓ or PgUp/PgDn scroll   Esc back"
            }
        } else if let (Some(confirmation), Some(action)) = (&mut self.confirmation, self.action) {
            let mut title = format!(
                "{} {} checked item(s)?",
                action.label(),
                confirmation.items.len()
            );
            if let Some(text) = action.replacement() {
                title.push_str(&format!("\nReplacement: {text:?}"));
            }
            frame.render_widget(Paragraph::new(title).bold(), top);
            render_rows(
                frame,
                body,
                "Items to change",
                self.items,
                &confirmation.items,
                &self.checked,
                &mut confirmation.cursor,
            );
            "y confirm and apply   Enter details   Esc back   q cancel"
        } else {
            let hidden = self.checked.len()
                - self
                    .visible
                    .iter()
                    .filter(|i| self.checked.contains(i))
                    .count();
            let mode = self.action.map_or("Browse only", Mutation::label);
            let hint = if self.searching { "▏" } else { "" };
            frame.render_widget(
                Paragraph::new(format!(
                    "{mode} | {} shown | {} checked ({hidden} hidden)\nFilter: {}{hint}",
                    self.visible.len(),
                    self.checked.len(),
                    self.query,
                )),
                top,
            );
            render_rows(
                frame,
                body,
                "Posts and comments",
                self.items,
                &self.visible,
                &self.checked,
                &mut self.cursor,
            );
            if self.searching {
                "Type to filter by subreddit, title, body, or ID. Enter or Esc finishes."
            } else if self.action.is_some() {
                "↑/↓ move   Space check   a check shown   i invert shown   / filter\nEnter details   r or Ctrl+Enter review   q quit"
            } else {
                "↑/↓ move   / filter   Enter details   q quit"
            }
        };
        frame.render_widget(
            Paragraph::new(self.message.as_deref().unwrap_or(help)).wrap(Wrap { trim: true }),
            footer,
        );
    }
}

impl Details {
    fn new(item: &UnifiedItem) -> Self {
        let link = item
            .permalink
            .starts_with('/')
            .then(|| format!("https://www.reddit.com{}", item.permalink));
        let date = DateTime::<Utc>::from_timestamp(item.created_utc as i64, 0).map_or_else(
            || "Unknown date".to_owned(),
            |d| d.format("%Y-%m-%d %H:%M UTC").to_string(),
        );
        let body = if item.content.is_empty() {
            "No text."
        } else {
            &item.content
        };
        Self {
            text: format!(
                "{}\n{} {} | r/{} | Score: {} | {}\n{}\n\n{}",
                item.title,
                item.item_type,
                item.id,
                item.subreddit,
                item.upvotes,
                date,
                link.as_deref().unwrap_or("No link available."),
                body
            ),
            link,
            scroll: 0,
        }
    }
}

fn current(cursor: &ListState, indices: &[usize]) -> Option<usize> {
    cursor.selected().and_then(|row| indices.get(row)).copied()
}

fn navigate(cursor: &mut ListState, len: usize, code: KeyCode) {
    if let Some(row) = cursor.selected() {
        let next = match code {
            KeyCode::Up => row.saturating_sub(1),
            KeyCode::Down => row + 1,
            KeyCode::PageUp => row.saturating_sub(10),
            KeyCode::PageDown => row + 10,
            KeyCode::Home => 0,
            KeyCode::End => len - 1,
            _ => return,
        };
        cursor.select(Some(next.min(len - 1)));
    }
}

fn toggle(checked: &mut BTreeSet<usize>, index: usize) {
    if !checked.remove(&index) {
        checked.insert(index);
    }
}

fn render_rows(
    frame: &mut Frame<'_>,
    area: Rect,
    title: &str,
    items: &[UnifiedItem],
    indices: &[usize],
    checked: &BTreeSet<usize>,
    cursor: &mut ListState,
) {
    let block = Block::bordered().title(title);
    let rows = usize::from(block.inner(area).height);
    if rows == 0 || indices.is_empty() {
        frame.render_widget(Paragraph::new("No matching items.").block(block), area);
        return;
    }
    let row = cursor.selected().unwrap_or(0);
    let offset = cursor
        .offset()
        .clamp((row + 1).saturating_sub(rows), row)
        .min(indices.len().saturating_sub(rows));
    *cursor.offset_mut() = offset;
    let rows = indices.iter().skip(offset).take(rows).map(|&index| {
        let item = &items[index];
        let mark = if checked.contains(&index) {
            "[x]"
        } else {
            "[ ]"
        };
        let summary = if item.item_type == "Comment" && !item.content.trim().is_empty() {
            &item.content
        } else {
            &item.title
        };
        let title = summary.trim_start().lines().next().unwrap_or("(no text)");
        ListItem::new(format!(
            "{mark} {:7} {:>5}  r/{}  {title}",
            item.item_type, item.upvotes, item.subreddit
        ))
    });
    let mut window = ListState::default().with_selected(Some(row - offset));
    let list = List::new(rows)
        .block(block)
        .highlight_symbol("> ")
        .highlight_style(Style::new().add_modifier(Modifier::REVERSED));
    frame.render_stateful_widget(list, area, &mut window);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{backend::TestBackend, Terminal};

    fn comment(id: &str, body: &str) -> UnifiedItem {
        UnifiedItem {
            id: id.into(),
            item_type: "Comment".into(),
            subreddit: "rust".into(),
            title: "Parent post".into(),
            content: body.into(),
            upvotes: -2,
            num_comments: 0,
            permalink: format!("/r/rust/comments/parent/post/{id}/"),
            created_utc: 1_700_000_000.0,
        }
    }

    fn press(app: &mut Review<'_>, code: KeyCode) -> Flow {
        app.key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[test]
    fn review_preserves_hidden_checks_and_applies_only_the_confirmed_selection() {
        let items = [
            comment("t1_one", "first"),
            comment("t1_two", "shared two"),
            comment("t1_three", "shared three"),
        ];
        let mut app = Review::new(&items, Some(Mutation::OverwriteThenDelete("...")));
        assert!(matches!(
            press(&mut app, KeyCode::Char('r')),
            Flow::Continue
        ));
        assert!(app.confirmation.is_none());
        press(&mut app, KeyCode::Char(' ')); // Check item one, then hide it.
        press(&mut app, KeyCode::Char('/'));
        for ch in "shared".chars() {
            press(&mut app, KeyCode::Char(ch));
        }
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('a')); // Check two and three, not just the visible cursor.
        press(&mut app, KeyCode::Char('i')); // Uncheck two and three, but leave one checked.
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Char(' ')); // Check three.
        assert!(matches!(
            app.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::CONTROL)),
            Flow::Continue
        ));
        press(&mut app, KeyCode::Esc);
        assert!(matches!(
            press(&mut app, KeyCode::Char('y')),
            Flow::Continue
        ));
        press(&mut app, KeyCode::Char('r'));
        assert!(matches!(press(&mut app, KeyCode::Char('y')), Flow::Apply(ids) if ids == [0, 2]));
    }

    #[test]
    fn details_show_the_focused_comments_body_and_permalink_without_checking_it() {
        let items = [
            comment("t1_one", "First content"),
            comment("t1_two", "Second content"),
        ];
        let mut app = Review::new(&items, Some(Mutation::Delete));
        press(&mut app, KeyCode::Down);
        assert!(matches!(press(&mut app, KeyCode::Enter), Flow::Continue));
        let mut terminal = Terminal::new(TestBackend::new(90, 12)).unwrap();
        terminal.draw(|frame| app.render(frame)).unwrap();
        let screen = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>();
        assert!(screen.contains("Second content"));
        assert!(screen.contains("https://www.reddit.com/r/rust/comments/parent/post/t1_two/"));
        assert!(!screen.contains("First content"));
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('r'));
        assert!(app.confirmation.is_none());
    }
}
