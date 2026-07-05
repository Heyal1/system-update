//! Best-effort parsers that turn raw process output (winget, PowerShell)
//! into structured events for the live activity view. Anything that cannot
//! be parsed is still forwarded as a raw `Line` so nothing is lost.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum TaskEvent {
    #[serde(rename_all = "camelCase")]
    Line { text: String },
    #[serde(rename_all = "camelCase")]
    ItemFound {
        name: String,
        id: Option<String>,
        current_version: Option<String>,
        new_version: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Progress {
        item: Option<String>,
        percent: Option<f32>,
        detail: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Phase { name: String },
    #[serde(rename_all = "camelCase")]
    Done { exit_code: i32, summary: String },
}

pub trait LineParser: Send {
    fn parse_line(&mut self, line: &str) -> Vec<TaskEvent>;
    fn summary(&self, exit_code: i32) -> String;
}

// ---------------------------------------------------------------- winget

/// Char offsets of the columns in winget's upgrade table header.
struct TableColumns {
    id: usize,
    version: usize,
    available: usize,
    source: Option<usize>,
}

#[derive(Default)]
pub struct WingetParser {
    columns: Option<TableColumns>,
    in_table: bool,
    current_item: Option<String>,
    found: usize,
    installed: usize,
    upgrades_available: Option<usize>,
}

impl WingetParser {
    fn parse_table_row(&mut self, line: &str) -> Option<TaskEvent> {
        let cols = self.columns.as_ref()?;
        let chars: Vec<char> = line.chars().collect();
        if chars.len() <= cols.version {
            return None;
        }
        let slice = |from: usize, to: usize| -> String {
            chars[from.min(chars.len())..to.min(chars.len())]
                .iter()
                .collect::<String>()
                .trim()
                .to_string()
        };
        let name = slice(0, cols.id);
        let id = slice(cols.id, cols.version);
        let version = slice(cols.version, cols.available);
        let available = slice(cols.available, cols.source.unwrap_or(chars.len()));
        if name.is_empty() || id.is_empty() || id.contains(' ') {
            return None;
        }
        self.found += 1;
        Some(TaskEvent::ItemFound {
            name,
            id: Some(id),
            current_version: (!version.is_empty()).then_some(version),
            new_version: (!available.is_empty()).then_some(available),
        })
    }

    /// Parses `Found 7-Zip [7zip.7zip] Version 24.09`-style lines emitted
    /// while winget walks through the packages it is upgrading.
    fn parse_found_line(&mut self, line: &str) -> Option<TaskEvent> {
        let mut rest = line.trim();
        if let Some(prefix) = counter_prefix(rest) {
            rest = rest
                .strip_prefix(prefix.as_str())
                .unwrap_or(rest)
                .trim_start();
        }
        let rest = rest.strip_prefix("Found ")?;
        let bracket_open = rest.find('[')?;
        let bracket_close = rest[bracket_open..].find(']')? + bracket_open;
        let name = rest[..bracket_open].trim().to_string();
        let id = rest[bracket_open + 1..bracket_close].trim().to_string();
        if name.is_empty() || id.is_empty() {
            return None;
        }
        let new_version = rest[bracket_close + 1..]
            .split_whitespace()
            .skip_while(|t| *t != "Version")
            .nth(1)
            .map(str::to_string);
        self.current_item = Some(name.clone());
        Some(TaskEvent::ItemFound {
            name,
            id: Some(id),
            current_version: None,
            new_version,
        })
    }
}

/// Returns the `(i/n)` token (with trailing space trimmed off) if the line
/// starts with a progress counter, e.g. `(3/12) Found …`.
fn counter_prefix(line: &str) -> Option<String> {
    let token = line.split_whitespace().next()?;
    let inner = token.strip_prefix('(')?.strip_suffix(')')?;
    let (i, n) = inner.split_once('/')?;
    i.parse::<usize>().ok()?;
    n.parse::<usize>().ok()?;
    Some(token.to_string())
}

fn parse_counter(line: &str) -> Option<(usize, usize)> {
    let token = counter_prefix(line)?;
    let inner = &token[1..token.len() - 1];
    let (i, n) = inner.split_once('/')?;
    Some((i.parse().ok()?, n.parse().ok()?))
}

/// Finds a `NN%` or `NN.N%` token anywhere in the line.
fn find_percent(line: &str) -> Option<f32> {
    line.split_whitespace()
        .filter_map(|token| token.strip_suffix('%'))
        .find_map(|token| token.parse::<f32>().ok())
        .filter(|p| (0.0..=100.0).contains(p))
}

fn size_to_bytes(value: f32, unit: &str) -> Option<f32> {
    let factor = match unit {
        "B" => 1.0,
        "KB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        _ => return None,
    };
    Some(value * factor)
}

/// Parses `1.5 MB / 3.0 MB` download progress into a percentage.
fn find_size_progress(line: &str) -> Option<f32> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    tokens.windows(5).find_map(|w| {
        if w[2] != "/" {
            return None;
        }
        let current = size_to_bytes(w[0].parse().ok()?, w[1])?;
        let total = size_to_bytes(w[3].parse().ok()?, w[4])?;
        if total <= 0.0 {
            return None;
        }
        Some((current / total * 100.0).clamp(0.0, 100.0))
    })
}

fn is_progress_noise(line: &str) -> bool {
    line.chars()
        .any(|c| matches!(c, '█' | '▒' | '░' | '▓' | '\u{2800}'..='\u{28FF}'))
}

impl LineParser for WingetParser {
    fn parse_line(&mut self, raw: &str) -> Vec<TaskEvent> {
        let line = raw.trim_end();
        let trimmed = line.trim();
        if trimmed.is_empty() {
            // A blank line ends the upgrade table.
            self.in_table = false;
            return vec![];
        }
        // Lone -\|/ chars are spinner frames (the table separator is longer).
        if trimmed.len() <= 2 && trimmed.chars().all(|c| matches!(c, '-' | '\\' | '|' | '/')) {
            return vec![];
        }

        let mut events = Vec::new();

        // Table header: "Name   Id   Version   Available   Source"
        if trimmed.starts_with("Name")
            && line.contains(" Id")
            && line.contains("Version")
            && line.contains("Available")
        {
            self.columns = Some(TableColumns {
                id: line.find(" Id").map(|i| i + 1).unwrap_or(0),
                version: line.find("Version").unwrap_or(0),
                available: line.find("Available").unwrap_or(0),
                source: line.find("Source"),
            });
            self.in_table = false;
            return vec![TaskEvent::Line { text: line.into() }];
        }
        if trimmed.len() >= 5 && trimmed.chars().all(|c| c == '-') {
            self.in_table = self.columns.is_some();
            return vec![];
        }

        // "2 upgrades available." closes the table and gives us a count.
        if trimmed.contains("upgrade") && trimmed.contains("available") {
            self.in_table = false;
            if let Some(n) = trimmed
                .split_whitespace()
                .next()
                .and_then(|t| t.parse::<usize>().ok())
            {
                self.upgrades_available = Some(n);
                events.push(TaskEvent::Progress {
                    item: None,
                    percent: None,
                    detail: Some(format!("{n} upgrades available")),
                });
            }
            events.push(TaskEvent::Line { text: line.into() });
            return events;
        }

        if self.in_table {
            if let Some(item) = self.parse_table_row(line) {
                events.push(item);
                events.push(TaskEvent::Line { text: line.into() });
                return events;
            }
            self.in_table = false;
        }

        if let Some((i, n)) = parse_counter(trimmed) {
            events.push(TaskEvent::Progress {
                item: None,
                percent: Some(((i.saturating_sub(1)) as f32 / n.max(1) as f32) * 100.0),
                detail: Some(format!("{i} / {n} packages")),
            });
        }

        if let Some(item) = self.parse_found_line(trimmed) {
            events.push(item);
            events.push(TaskEvent::Line { text: line.into() });
            return events;
        }

        if trimmed.starts_with("Downloading") {
            events.push(TaskEvent::Phase {
                name: "Downloading".into(),
            });
        } else if trimmed.starts_with("Installing")
            || trimmed.starts_with("Starting package install")
        {
            events.push(TaskEvent::Phase {
                name: "Installing".into(),
            });
        } else if trimmed.starts_with("Successfully installed") {
            self.installed += 1;
            events.push(TaskEvent::Progress {
                item: None,
                percent: None,
                detail: Some(format!("{} installed", self.installed)),
            });
        }

        let percent = find_percent(trimmed).or_else(|| find_size_progress(trimmed));
        if let Some(p) = percent {
            events.push(TaskEvent::Progress {
                item: self.current_item.clone(),
                percent: Some(p),
                detail: None,
            });
        }

        // Suppress raw progress-bar frames; forward everything else verbatim.
        let progress_only = percent.is_some() && events.len() == 1;
        if !is_progress_noise(line) && !progress_only {
            events.push(TaskEvent::Line { text: line.into() });
        }
        events
    }

    fn summary(&self, exit_code: i32) -> String {
        if exit_code != 0 {
            return format!("winget exited with code {exit_code}");
        }
        if self.installed > 0 {
            let n = self.installed;
            format!("{n} package{} upgraded", if n == 1 { "" } else { "s" })
        } else if self.upgrades_available == Some(0) || self.found == 0 {
            "Everything is up to date".into()
        } else {
            let n = self.upgrades_available.unwrap_or(self.found);
            format!("{n} upgrade{} available", if n == 1 { "" } else { "s" })
        }
    }
}

// ------------------------------------------------- PowerShell marker lines

/// Splits `#MARKER|a|b` control lines emitted by our PowerShell scripts.
fn marker<'a>(line: &'a str, tag: &str) -> Option<Vec<&'a str>> {
    let rest = line.trim().strip_prefix('#')?.strip_prefix(tag)?;
    let rest = rest.strip_prefix('|')?;
    Some(rest.split('|').collect())
}

// ---------------------------------------------------------------- store

#[derive(Default)]
pub struct StoreParser {
    return_value: Option<i64>,
    error: Option<String>,
}

impl LineParser for StoreParser {
    fn parse_line(&mut self, raw: &str) -> Vec<TaskEvent> {
        let line = raw.trim_end();
        if line.trim().is_empty() {
            return vec![];
        }
        if let Some(parts) = marker(line, "PHASE") {
            return vec![TaskEvent::Phase {
                name: parts.join("|"),
            }];
        }
        if let Some(parts) = marker(line, "RETURN") {
            self.return_value = parts.first().and_then(|v| v.trim().parse().ok());
        }
        if let Some(parts) = marker(line, "ERROR") {
            self.error = Some(parts.join("|"));
        }
        vec![TaskEvent::Line { text: line.into() }]
    }

    fn summary(&self, exit_code: i32) -> String {
        if let Some(err) = &self.error {
            return format!("Store scan failed: {err}");
        }
        match self.return_value {
            Some(0) => "Store update scan triggered — apps will update in the background".into(),
            Some(code) => format!("Store scan returned code {code}"),
            None if exit_code == 0 => "Store update scan triggered".into(),
            None => format!("PowerShell exited with code {exit_code}"),
        }
    }
}

// -------------------------------------------------------- Windows Update

#[derive(Default)]
pub struct WindowsUpdateParser {
    count: Option<usize>,
    error: Option<String>,
}

impl LineParser for WindowsUpdateParser {
    fn parse_line(&mut self, raw: &str) -> Vec<TaskEvent> {
        let line = raw.trim_end();
        if line.trim().is_empty() {
            return vec![];
        }
        if let Some(parts) = marker(line, "PHASE") {
            return vec![TaskEvent::Phase {
                name: parts.join("|"),
            }];
        }
        if let Some(parts) = marker(line, "UPDATE") {
            let name = parts
                .first()
                .copied()
                .unwrap_or_default()
                .trim()
                .to_string();
            let kb = parts
                .get(1)
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            if !name.is_empty() {
                return vec![
                    TaskEvent::ItemFound {
                        name,
                        id: kb,
                        current_version: None,
                        new_version: None,
                    },
                    TaskEvent::Line { text: line.into() },
                ];
            }
        }
        if let Some(parts) = marker(line, "COUNT") {
            self.count = parts.first().and_then(|v| v.trim().parse().ok());
            if let Some(n) = self.count {
                return vec![
                    TaskEvent::Progress {
                        item: None,
                        percent: None,
                        detail: Some(format!("{n} update{} found", if n == 1 { "" } else { "s" })),
                    },
                    TaskEvent::Line { text: line.into() },
                ];
            }
        }
        if let Some(parts) = marker(line, "ERROR") {
            self.error = Some(parts.join("|"));
        }
        vec![TaskEvent::Line { text: line.into() }]
    }

    fn summary(&self, exit_code: i32) -> String {
        if let Some(err) = &self.error {
            return format!("Windows Update scan failed: {err}");
        }
        match self.count {
            Some(0) => "No recommended updates found".into(),
            Some(n) => format!(
                "{n} recommended update{} found — Windows Update scan started",
                if n == 1 { "" } else { "s" }
            ),
            None if exit_code == 0 => "Windows Update scan triggered".into(),
            None => format!("PowerShell exited with code {exit_code}"),
        }
    }
}

// ------------------------------------------------------------------ tests

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(parser: &mut impl LineParser, text: &str) -> Vec<TaskEvent> {
        text.lines().flat_map(|l| parser.parse_line(l)).collect()
    }

    fn items(events: &[TaskEvent]) -> Vec<(&str, Option<&str>)> {
        events
            .iter()
            .filter_map(|e| match e {
                TaskEvent::ItemFound { name, id, .. } => Some((name.as_str(), id.as_deref())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn winget_upgrade_table_is_parsed_into_items() {
        let output = "\
Name               Id                   Version   Available  Source
-------------------------------------------------------------------
7-Zip 24.08 (x64)  7zip.7zip            24.08     24.09      winget
Microsoft Edge     Microsoft.Edge       126.0.1   127.0.2    winget
2 upgrades available.";
        let mut parser = WingetParser::default();
        let events = feed(&mut parser, output);

        assert_eq!(
            items(&events),
            vec![
                ("7-Zip 24.08 (x64)", Some("7zip.7zip")),
                ("Microsoft Edge", Some("Microsoft.Edge")),
            ]
        );
        let versions: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                TaskEvent::ItemFound {
                    current_version,
                    new_version,
                    ..
                } => Some((current_version.as_deref(), new_version.as_deref())),
                _ => None,
            })
            .collect();
        assert_eq!(versions[0], (Some("24.08"), Some("24.09")));
        assert_eq!(parser.upgrades_available, Some(2));
        assert_eq!(parser.summary(0), "2 upgrades available");
    }

    #[test]
    fn winget_found_lines_and_installs_are_tracked() {
        let output = "\
(1/2) Found 7-Zip [7zip.7zip] Version 24.09
Downloading https://example.com/7z.exe
Successfully installed
(2/2) Found PowerToys [Microsoft.PowerToys] Version 0.87.0
Successfully installed";
        let mut parser = WingetParser::default();
        let events = feed(&mut parser, output);

        assert_eq!(
            items(&events),
            vec![
                ("7-Zip", Some("7zip.7zip")),
                ("PowerToys", Some("Microsoft.PowerToys")),
            ]
        );
        assert!(events.iter().any(|e| matches!(
            e,
            TaskEvent::Phase { name } if name == "Downloading"
        )));
        assert_eq!(parser.installed, 2);
        assert_eq!(parser.summary(0), "2 packages upgraded");
    }

    #[test]
    fn winget_percent_progress_is_attached_to_current_item() {
        let mut parser = WingetParser::default();
        feed(&mut parser, "(1/1) Found 7-Zip [7zip.7zip] Version 24.09");
        let events = parser.parse_line("  ██████████████░░░░░░░░░░░░  52%");
        assert_eq!(
            events,
            vec![TaskEvent::Progress {
                item: Some("7-Zip".into()),
                percent: Some(52.0),
                detail: None,
            }]
        );
    }

    #[test]
    fn winget_size_progress_becomes_percent() {
        let mut parser = WingetParser::default();
        let events = parser.parse_line("  1.50 MB / 3.00 MB");
        let percent = events.iter().find_map(|e| match e {
            TaskEvent::Progress { percent, .. } => *percent,
            _ => None,
        });
        assert_eq!(percent, Some(50.0));
    }

    #[test]
    fn winget_up_to_date_summary() {
        let mut parser = WingetParser::default();
        feed(
            &mut parser,
            "No installed package found matching input criteria.",
        );
        assert_eq!(parser.summary(0), "Everything is up to date");
    }

    #[test]
    fn store_return_value_zero_means_success() {
        let mut parser = StoreParser::default();
        let events = feed(
            &mut parser,
            "#PHASE|Triggering Microsoft Store update scan\n#RETURN|0",
        );
        assert!(matches!(&events[0], TaskEvent::Phase { name } if name.contains("Store")));
        assert!(parser.summary(0).contains("triggered"));
    }

    #[test]
    fn store_error_marker_wins() {
        let mut parser = StoreParser::default();
        feed(&mut parser, "#ERROR|Access denied");
        assert_eq!(parser.summary(1), "Store scan failed: Access denied");
    }

    #[test]
    fn windows_update_markers_produce_items_and_summary() {
        let output = "\
#PHASE|Scanning for recommended updates
#COUNT|2
#UPDATE|2026-06 Cumulative Update for Windows 11|KB5039212
#UPDATE|Security Intelligence Update for Microsoft Defender|
#PHASE|Windows Update scan started";
        let mut parser = WindowsUpdateParser::default();
        let events = feed(&mut parser, output);

        assert_eq!(
            items(&events),
            vec![
                (
                    "2026-06 Cumulative Update for Windows 11",
                    Some("KB5039212")
                ),
                ("Security Intelligence Update for Microsoft Defender", None),
            ]
        );
        assert_eq!(
            parser.summary(0),
            "2 recommended updates found — Windows Update scan started"
        );
    }

    #[test]
    fn task_events_serialize_camel_case_tagged() {
        let json = serde_json::to_string(&TaskEvent::ItemFound {
            name: "7-Zip".into(),
            id: Some("7zip.7zip".into()),
            current_version: None,
            new_version: Some("24.09".into()),
        })
        .unwrap();
        assert!(json.contains("\"type\":\"itemFound\""));
        assert!(json.contains("\"newVersion\":\"24.09\""));
        assert!(json.contains("\"currentVersion\":null"));
    }
}
