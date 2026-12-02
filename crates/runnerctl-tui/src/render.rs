//! Rendering: header, per-screen content and the key-binding footer.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph, Row, Table};
use runnerctl_domain::{Id, Runner};

use crate::app::{App, AuthState, Detail, NOT_LOGGED_IN, ReposState, Screen, overview_counts};

/// Style applied to the selected row of a list.
const SELECTED: Style = Style::new()
    .fg(Color::Black)
    .bg(Color::Cyan)
    .add_modifier(Modifier::BOLD);

/// Draws the whole frame: header, the active screen's content, footer.
pub fn draw(frame: &mut Frame, app: &App) {
    let chunks = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .split(frame.area());

    let header = Block::bordered().title(format!(" runnerctl — {} ", app.screen.title()));
    frame.render_widget(header, chunks[0]);

    if let Some(detail) = &app.detail {
        draw_detail(frame, app, detail, chunks[1]);
    } else {
        match app.screen {
            Screen::Overview => draw_overview(frame, app, chunks[1]),
            Screen::Fleet => draw_fleet(frame, app, chunks[1]),
            Screen::SshProfiles => draw_profiles(frame, app, chunks[1]),
            Screen::Repos => draw_repos(frame, app, chunks[1]),
        }
    }

    let footer = Paragraph::new(Line::from(
        " Tab: screen | Up/Down: select | Enter: details | Esc: back | r: reload | q: quit ",
    ));
    frame.render_widget(footer, chunks[2]);
}

/// The Overview screen: auth status, runner counts by state, profile count.
fn draw_overview(frame: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let auth = match &app.auth {
        AuthState::Pending => "auth: checking…".to_string(),
        AuthState::Authenticated(login) => format!("auth: authenticated as @{login}"),
        AuthState::NotLoggedIn => format!("auth: {NOT_LOGGED_IN}"),
        AuthState::Error(message) => format!("auth error: {message}"),
    };
    let mut lines = vec![
        Line::from(auth),
        Line::from(""),
        Line::from("Runners by state:"),
    ];
    for (state, count) in overview_counts(&app.fleet) {
        lines.push(Line::from(format!("  {state}: {count}")));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(format!("SSH profiles: {}", app.profiles.len())));
    let block = Block::bordered().title(" Overview ");
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

/// The Fleet screen: a table of runners with the selected row highlighted.
fn draw_fleet(frame: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let header = Row::new(vec!["ID", "LABEL", "STATE", "PROFILE"])
        .style(Style::new().add_modifier(Modifier::BOLD));
    let rows = app.fleet.iter().enumerate().map(|(i, runner)| {
        let mut row = Row::new(vec![
            runner.id.to_string(),
            runner.label.clone(),
            runner.state.to_string(),
            runner.profile.clone(),
        ]);
        if i == app.selection {
            row = row.style(SELECTED);
        }
        row
    });
    let table = Table::new(
        rows,
        [
            Constraint::Length(30),
            Constraint::Length(20),
            Constraint::Length(14),
            Constraint::Min(10),
        ],
    )
    .header(header)
    .block(Block::bordered().title(" Fleet (r: reload, Enter: details) "));
    frame.render_widget(table, area);
}

/// The SSH profiles screen: a table of profiles with the selected row highlighted.
fn draw_profiles(frame: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let header = Row::new(vec!["LABEL", "HOST", "PORT", "USER"])
        .style(Style::new().add_modifier(Modifier::BOLD));
    let rows = app.profiles.iter().enumerate().map(|(i, profile)| {
        let mut row = Row::new(vec![
            profile.label.clone(),
            profile.host.clone(),
            profile.port.to_string(),
            profile.user.clone().unwrap_or_else(|| "-".to_string()),
        ]);
        if i == app.selection {
            row = row.style(SELECTED);
        }
        row
    });
    let table = Table::new(
        rows,
        [
            Constraint::Length(20),
            Constraint::Length(30),
            Constraint::Length(8),
            Constraint::Min(10),
        ],
    )
    .header(header)
    .block(Block::bordered().title(" SSH Profiles (Enter: details) "));
    frame.render_widget(table, area);
}

/// The Repositories screen: loading, error or the loaded table.
fn draw_repos(frame: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    match &app.repos {
        ReposState::Loading => {
            let block = Block::bordered().title(" Repositories ");
            frame.render_widget(Paragraph::new("Loading repositories…").block(block), area);
        }
        ReposState::Error(message) => {
            let block = Block::bordered().title(" Repositories ");
            frame.render_widget(
                Paragraph::new(format!("Error: {message}")).block(block),
                area,
            );
        }
        ReposState::Loaded(repos) => {
            let header = Row::new(vec!["REPOSITORY", "VISIBILITY", "URL"])
                .style(Style::new().add_modifier(Modifier::BOLD));
            let rows = repos.iter().enumerate().map(|(i, repo)| {
                let mut row = Row::new(vec![
                    repo.full_name(),
                    repo.visibility.clone(),
                    repo.url.clone(),
                ]);
                if i == app.selection {
                    row = row.style(SELECTED);
                }
                row
            });
            let table = Table::new(
                rows,
                [
                    Constraint::Length(30),
                    Constraint::Length(12),
                    Constraint::Min(20),
                ],
            )
            .header(header)
            .block(Block::bordered().title(" Repositories "));
            frame.render_widget(table, area);
        }
    }
}

/// A detail sub-view opened with Enter: runner or SSH profile fields.
fn draw_detail(frame: &mut Frame, app: &App, detail: &Detail, area: ratatui::layout::Rect) {
    let (title, lines) = match detail {
        Detail::Runner(i) => {
            let runner: &Runner = &app.fleet[*i];
            (
                " Runner details (Esc: back) ",
                vec![
                    format!("ID: {}", runner.id),
                    format!("LABEL: {}", runner.label),
                    format!("STATE: {}", runner.state),
                    format!("PROFILE: {}", runner.profile),
                    format!("REPOSITORY: {}", opt_id(&runner.repository_id)),
                    format!("WORKFLOW: {}", opt_id(&runner.workflow_id)),
                ],
            )
        }
        Detail::SshProfile(i) => {
            let profile = &app.profiles[*i];
            let path = |p: &Option<std::path::PathBuf>| {
                p.as_ref()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "-".to_string())
            };
            (
                " SSH profile details (Esc: back) ",
                vec![
                    format!("LABEL: {}", profile.label),
                    format!("HOST: {}", profile.host),
                    format!("PORT: {}", profile.port),
                    format!("USER: {}", profile.user.as_deref().unwrap_or("-")),
                    format!("IDENTITY_FILE: {}", path(&profile.identity_file)),
                    format!("KNOWN_HOSTS_FILE: {}", path(&profile.known_hosts_file)),
                    format!(
                        "EXTRA_ARGS: {}",
                        if profile.extra_args.is_empty() {
                            "-".to_string()
                        } else {
                            profile.extra_args.join(" ")
                        }
                    ),
                ],
            )
        }
    };
    let lines = lines.into_iter().map(Line::from).collect::<Vec<_>>();
    let block = Block::bordered().title(title);
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

/// Formats an optional typed ID, using `-` when absent (like the CLI).
fn opt_id<T>(id: &Option<Id<T>>) -> String {
    id.as_ref()
        .map(|i| i.to_string())
        .unwrap_or_else(|| "-".to_string())
}
