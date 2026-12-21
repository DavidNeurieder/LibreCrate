//! Output formatting shared by every CLI command.

use std::io::IsTerminal;

/// How command results are rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum OutputFormat {
    Table,
    Json,
}

/// Output settings resolved from global flags.
#[derive(Debug, Clone, Copy)]
pub struct Output {
    pub format: OutputFormat,
    pub color: bool,
    pub quiet: bool,
}

impl Output {
    pub fn new(format: OutputFormat, no_color: bool, quiet: bool) -> Self {
        Self {
            format,
            color: !no_color && std::io::stdout().is_terminal(),
            quiet,
        }
    }

    pub fn json(&self) -> bool {
        self.format == OutputFormat::Json
    }

    /// Print informational output unless `--quiet` is set.
    pub fn info(&self, message: impl std::fmt::Display) {
        if !self.quiet {
            println!("{message}");
        }
    }

    pub fn print_json(&self, value: &serde_json::Value) {
        match serde_json::to_string_pretty(value) {
            Ok(text) => println!("{text}"),
            Err(error) => eprintln!("Error: could not encode JSON: {error}"),
        }
    }

    pub fn bold(&self, text: &str) -> String {
        self.wrap(text, "1")
    }

    /// Render FTS snippets: bold highlights in a terminal, plain text otherwise.
    pub fn snippet(&self, snippet: &str) -> String {
        let flat = snippet.replace(['\n', '\r'], " ");
        if self.color {
            flat.replace("<b>", "\x1b[1m").replace("</b>", "\x1b[0m")
        } else {
            flat.replace("<b>", "").replace("</b>", "")
        }
    }

    fn wrap(&self, text: &str, code: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }
}

impl Default for Output {
    fn default() -> Self {
        Self {
            format: OutputFormat::Table,
            color: std::io::stdout().is_terminal(),
            quiet: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(color: bool) -> Output {
        Output {
            format: OutputFormat::Table,
            color,
            quiet: false,
        }
    }

    #[test]
    fn snippet_strips_markers_without_color() {
        assert_eq!(output(false).snippet("a <b>match</b> b\nc"), "a match b c");
    }

    #[test]
    fn snippet_bolds_markers_with_color() {
        let rendered = output(true).snippet("a <b>match</b> b");
        assert!(rendered.contains("\x1b[1m"));
        assert!(!rendered.contains("<b>"));
    }
}
