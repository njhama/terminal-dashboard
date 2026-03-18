mod github;
mod notes;
mod sysinfo_panel;

use anyhow::Result;
use chrono::{Local, NaiveDate};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
    Frame, Terminal,
};
use std::{
    io,
    time::{Duration, Instant},
};
use tokio::sync::mpsc;

// ── Graduation date ──────────────────────────────────────────────────────────
const GRADUATION_DATE: (i32, u32, u32) = (2026, 5, 15); // YYYY, MM, DD — update as needed

// ── App state ────────────────────────────────────────────────────────────────
struct App {
    notifications: Vec<github::Notification>,
    notif_state: ListState,
    cpu_usage: Vec<f32>,
    cpu_temp: Option<f32>,
    memory_used_gb: f32,
    memory_total_gb: f32,
    notes: Vec<String>,
    note_input: String,
    note_editing: bool,
    active_tab: usize, // 0=GitHub 1=System 2=Notes 3=Countdown
    last_refresh: Instant,
    status_msg: String,
}

impl App {
    fn new(notes: Vec<String>) -> Self {
        let mut notif_state = ListState::default();
        notif_state.select(Some(0));
        Self {
            notifications: vec![],
            notif_state,
            cpu_usage: vec![],
            cpu_temp: None,
            memory_used_gb: 0.0,
            memory_total_gb: 0.0,
            notes,
            note_input: String::new(),
            note_editing: false,
            active_tab: 0,
            last_refresh: Instant::now() - Duration::from_secs(60),
            status_msg: String::from("Press r to refresh  |  Tab to switch panes  |  q to quit"),
        }
    }
}

// ── Messages from background tasks ──────────────────────────────────────────
enum Msg {
    Notifications(Vec<github::Notification>),
    SysStats {
        cpu: Vec<f32>,
        temp: Option<f32>,
        mem_used: f32,
        mem_total: f32,
    },
    Error(String),
}

// ── Entry point ──────────────────────────────────────────────────────────────
#[tokio::main]
async fn main() -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let notes = notes::load();
    let mut app = App::new(notes);

    let (tx, mut rx) = mpsc::channel::<Msg>(32);

    // Initial fetch
    trigger_refresh(tx.clone());

    let tick_rate = Duration::from_millis(250);
    let mut last_tick = Instant::now();

    loop {
        terminal.draw(|f| ui(f, &mut app))?;

        // Drain background messages
        while let Ok(msg) = rx.try_recv() {
            match msg {
                Msg::Notifications(n) => {
                    app.notifications = n;
                    app.status_msg = format!(
                        "{} GitHub notification(s) | Tab=switch  r=refresh  q=quit",
                        app.notifications.len()
                    );
                }
                Msg::SysStats { cpu, temp, mem_used, mem_total } => {
                    app.cpu_usage = cpu;
                    app.cpu_temp = temp;
                    app.memory_used_gb = mem_used;
                    app.memory_total_gb = mem_total;
                }
                Msg::Error(e) => {
                    app.status_msg = format!("Error: {e}");
                }
            }
        }

        let timeout = tick_rate.saturating_sub(last_tick.elapsed());
        if event::poll(timeout)? {
            if let Event::Key(key) = event::read()? {
                // Global quit
                if key.code == KeyCode::Char('q') && !app.note_editing {
                    break;
                }
                if key.code == KeyCode::Char('c')
                    && key.modifiers.contains(KeyModifiers::CONTROL)
                {
                    break;
                }

                // Tab switch
                if key.code == KeyCode::Tab && !app.note_editing {
                    app.active_tab = (app.active_tab + 1) % 4;
                }

                // Refresh
                if key.code == KeyCode::Char('r') && !app.note_editing {
                    trigger_refresh(tx.clone());
                    app.status_msg = String::from("Refreshing…");
                }

                // Notes editing
                if app.active_tab == 2 {
                    match key.code {
                        KeyCode::Char('i') if !app.note_editing => {
                            app.note_editing = true;
                            app.status_msg = String::from("Editing note — Enter=save  Esc=cancel");
                        }
                        KeyCode::Esc if app.note_editing => {
                            app.note_editing = false;
                            app.note_input.clear();
                            app.status_msg = String::from("i=new note  d=delete  Tab=switch  q=quit");
                        }
                        KeyCode::Enter if app.note_editing => {
                            let note = app.note_input.trim().to_string();
                            if !note.is_empty() {
                                app.notes.push(note);
                                notes::save(&app.notes);
                            }
                            app.note_input.clear();
                            app.note_editing = false;
                            app.status_msg = String::from("Note saved.");
                        }
                        KeyCode::Char(c) if app.note_editing => {
                            app.note_input.push(c);
                        }
                        KeyCode::Backspace if app.note_editing => {
                            app.note_input.pop();
                        }
                        KeyCode::Char('d') if !app.note_editing => {
                            if let Some(i) = app.notif_state.selected() {
                                if i < app.notes.len() {
                                    app.notes.remove(i);
                                    notes::save(&app.notes);
                                }
                            }
                        }
                        _ => {}
                    }
                }

                // GitHub list navigation
                if app.active_tab == 0 {
                    match key.code {
                        KeyCode::Down | KeyCode::Char('j') => {
                            let i = app.notif_state.selected().unwrap_or(0);
                            let next = if i + 1 < app.notifications.len() { i + 1 } else { i };
                            app.notif_state.select(Some(next));
                        }
                        KeyCode::Up | KeyCode::Char('k') => {
                            let i = app.notif_state.selected().unwrap_or(0);
                            let prev = if i > 0 { i - 1 } else { 0 };
                            app.notif_state.select(Some(prev));
                        }
                        _ => {}
                    }
                }
            }
        }

        if last_tick.elapsed() >= tick_rate {
            last_tick = Instant::now();
        }

        // Auto-refresh every 60s
        if app.last_refresh.elapsed() > Duration::from_secs(60) {
            trigger_refresh(tx.clone());
            app.last_refresh = Instant::now();
        }
    }

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;
    Ok(())
}

fn trigger_refresh(tx: mpsc::Sender<Msg>) {
    let tx2 = tx.clone();
    tokio::spawn(async move {
        match github::fetch_notifications().await {
            Ok(n) => { let _ = tx2.send(Msg::Notifications(n)).await; }
            Err(e) => { let _ = tx2.send(Msg::Error(e.to_string())).await; }
        }
    });
    tokio::spawn(async move {
        let stats = sysinfo_panel::get_stats();
        let _ = tx.send(Msg::SysStats {
            cpu: stats.0,
            temp: stats.1,
            mem_used: stats.2,
            mem_total: stats.3,
        }).await;
    });
}

// ── UI ───────────────────────────────────────────────────────────────────────
fn ui(f: &mut Frame, app: &mut App) {
    let size = f.area();

    // Outer layout: top tabs + body + status bar
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .split(size);

    render_tabs(f, app, outer[0]);

    match app.active_tab {
        0 => render_github(f, app, outer[1]),
        1 => render_system(f, app, outer[1]),
        2 => render_notes(f, app, outer[1]),
        3 => render_countdown(f, outer[1]),
        _ => {}
    }

    // Status bar
    let status = Paragraph::new(app.status_msg.as_str())
        .style(Style::default().fg(Color::DarkGray));
    f.render_widget(status, outer[2]);
}

fn render_tabs(f: &mut Frame, app: &App, area: Rect) {
    let tab_names = ["  GitHub  ", "  System  ", "  Notes  ", "  Countdown  "];
    let mut spans: Vec<Span> = vec![];
    for (i, name) in tab_names.iter().enumerate() {
        if i == app.active_tab {
            spans.push(Span::styled(
                *name,
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            spans.push(Span::styled(
                *name,
                Style::default().fg(Color::Gray),
            ));
        }
        spans.push(Span::raw(" "));
    }
    let tabs = Paragraph::new(Line::from(spans))
        .block(Block::default().borders(Borders::ALL).title(" Terminal Dashboard "));
    f.render_widget(tabs, area);
}

fn render_github(f: &mut Frame, app: &mut App, area: Rect) {
    let items: Vec<ListItem> = if app.notifications.is_empty() {
        vec![ListItem::new("No notifications (or token not set)")]
    } else {
        app.notifications
            .iter()
            .map(|n| {
                let line = format!("[{}] {} — {}", n.subject_type, n.repo, n.title);
                ListItem::new(line)
            })
            .collect()
    };

    let list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title(" GitHub Notifications (j/k to scroll) "))
        .highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▶ ");

    f.render_stateful_widget(list, area, &mut app.notif_state);
}

fn render_system(f: &mut Frame, app: &App, area: Rect) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);

    // CPU
    let cpu_text: Vec<Line> = app
        .cpu_usage
        .iter()
        .enumerate()
        .map(|(i, pct)| {
            let bar_len = (pct / 100.0 * 30.0) as usize;
            let bar = "█".repeat(bar_len) + &"░".repeat(30 - bar_len);
            let color = if *pct > 80.0 {
                Color::Red
            } else if *pct > 50.0 {
                Color::Yellow
            } else {
                Color::Green
            };
            Line::from(vec![
                Span::raw(format!("CPU {:>2}: ", i)),
                Span::styled(bar, Style::default().fg(color)),
                Span::raw(format!(" {:>5.1}%", pct)),
            ])
        })
        .collect();

    let temp_line = match app.cpu_temp {
        Some(t) => format!("\nTemp: {:.1}°C", t),
        None => String::from("\nTemp: N/A"),
    };

    let mut all_lines = cpu_text;
    all_lines.push(Line::from(Span::raw(temp_line)));

    let cpu_widget = Paragraph::new(all_lines)
        .block(Block::default().borders(Borders::ALL).title(" CPU "))
        .wrap(Wrap { trim: false });
    f.render_widget(cpu_widget, cols[0]);

    // Memory
    let mem_pct = if app.memory_total_gb > 0.0 {
        app.memory_used_gb / app.memory_total_gb * 100.0
    } else {
        0.0
    };
    let bar_len = (mem_pct / 100.0 * 30.0) as usize;
    let bar = "█".repeat(bar_len) + &"░".repeat(30 - bar_len);
    let color = if mem_pct > 80.0 { Color::Red } else if mem_pct > 50.0 { Color::Yellow } else { Color::Green };

    let mem_text = vec![
        Line::from(Span::raw(format!("Used:  {:.2} GB / {:.2} GB", app.memory_used_gb, app.memory_total_gb))),
        Line::from(vec![
            Span::styled(bar, Style::default().fg(color)),
            Span::raw(format!(" {:.1}%", mem_pct)),
        ]),
    ];
    let mem_widget = Paragraph::new(mem_text)
        .block(Block::default().borders(Borders::ALL).title(" Memory "));
    f.render_widget(mem_widget, cols[1]);
}

fn render_notes(f: &mut Frame, app: &App, area: Rect) {
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(3)])
        .split(area);

    let items: Vec<ListItem> = app
        .notes
        .iter()
        .map(|n| ListItem::new(format!("• {n}")))
        .collect();

    let list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title(" Quick Notes (i=add  d=delete) "));
    f.render_widget(list, layout[0]);

    let input_block = Paragraph::new(app.note_input.as_str())
        .block(Block::default().borders(Borders::ALL).title(if app.note_editing { " New Note (Enter=save  Esc=cancel) " } else { " Input " }))
        .style(if app.note_editing {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default().fg(Color::DarkGray)
        });
    f.render_widget(input_block, layout[1]);
}

fn render_countdown(f: &mut Frame, area: Rect) {
    let (y, m, d) = GRADUATION_DATE;
    let grad = NaiveDate::from_ymd_opt(y, m, d).unwrap();
    let today = Local::now().date_naive();
    let days_left = (grad - today).num_days();

    let (msg, color) = if days_left > 0 {
        (
            format!(
                "{} days until graduation\n({}/{}/{})",
                days_left, m, d, y
            ),
            Color::Cyan,
        )
    } else if days_left == 0 {
        (String::from("Graduation Day!"), Color::Yellow)
    } else {
        (
            format!("Graduated {} days ago!", -days_left),
            Color::Green,
        )
    };

    // Big ASCII-style display
    let weeks = days_left / 7;
    let remaining_days = days_left % 7;

    let lines = vec![
        Line::from(Span::styled(
            format!("{} days", days_left),
            Style::default()
                .fg(color)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::raw(format!("= {} weeks + {} days", weeks, remaining_days))),
        Line::from(Span::raw("")),
        Line::from(Span::raw(msg)),
        Line::from(Span::raw("")),
        Line::from(Span::styled(
            "Keep going.",
            Style::default().fg(Color::Gray).add_modifier(Modifier::ITALIC),
        )),
    ];

    let widget = Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL).title(" Graduation Countdown "))
        .wrap(Wrap { trim: false });
    f.render_widget(widget, area);
}
