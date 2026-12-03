//! Lexical sanitizer and balanced-delimiter validator for Rust source files.

use crate::{Error, MAX_AST_DEPTH};

/// Source code with comments and string contents masked out, preserving line numbers.
#[derive(Debug, Clone)]
pub struct SanitizedSource {
    /// Original lines of the file.
    pub raw_lines: Vec<String>,
    /// Comment- and string-stripped lines (1-to-1 with `raw_lines`).
    pub clean_lines: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Code,
    LineComment,
    BlockComment(usize),
    StringLit,
}

/// Strips comments and replaces string literal contents with spaces while validating balanced
/// delimiters and [`MAX_AST_DEPTH`].
///
/// # Errors
///
/// Returns [`Error::Syntax`] on unterminated strings, unterminated block comments, or mismatched
/// delimiters; returns [`Error::LimitExceeded`] if delimiter nesting exceeds [`MAX_AST_DEPTH`].
#[allow(clippy::too_many_lines)]
pub fn sanitize_and_validate(file_label: &str, source: &str) -> Result<SanitizedSource, Error> {
    let mut clean = String::with_capacity(source.len());
    let chars: Vec<char> = source.chars().collect();
    let mut idx = 0;
    let mut line = 1usize;
    let mut mode = Mode::Code;
    let mut delim_stack: Vec<(char, usize)> = Vec::new();

    while idx < chars.len() {
        let ch = chars[idx];
        let next = chars.get(idx + 1).copied();
        match mode {
            Mode::Code => {
                if ch == '/' && next == Some('/') {
                    clean.push_str("  ");
                    idx += 2;
                    mode = Mode::LineComment;
                    continue;
                }
                if ch == '/' && next == Some('*') {
                    clean.push_str("  ");
                    idx += 2;
                    mode = Mode::BlockComment(1);
                    continue;
                }
                if ch == '"' {
                    clean.push('"');
                    idx += 1;
                    mode = Mode::StringLit;
                    continue;
                }
                if ch == '\'' {
                    idx = skip_char_or_lifetime(&chars, idx, &mut clean, &mut line);
                    continue;
                }
                handle_delimiter(file_label, ch, line, &mut delim_stack)?;
                if ch == '\n' {
                    line += 1;
                }
                clean.push(ch);
                idx += 1;
            }
            Mode::LineComment => {
                if ch == '\n' {
                    line += 1;
                    clean.push('\n');
                    mode = Mode::Code;
                } else {
                    clean.push(' ');
                }
                idx += 1;
            }
            Mode::BlockComment(depth) => {
                if ch == '/' && next == Some('*') {
                    clean.push_str("  ");
                    idx += 2;
                    mode = Mode::BlockComment(depth + 1);
                } else if ch == '*' && next == Some('/') {
                    clean.push_str("  ");
                    idx += 2;
                    mode = if depth == 1 {
                        Mode::Code
                    } else {
                        Mode::BlockComment(depth - 1)
                    };
                } else {
                    if ch == '\n' {
                        line += 1;
                        clean.push('\n');
                    } else {
                        clean.push(' ');
                    }
                    idx += 1;
                }
            }
            Mode::StringLit => {
                if ch == '\\' {
                    clean.push_str("  ");
                    if next == Some('\n') {
                        line += 1;
                    }
                    idx += usize::from(next.is_some()) + 1;
                } else if ch == '"' {
                    clean.push('"');
                    idx += 1;
                    mode = Mode::Code;
                } else {
                    if ch == '\n' {
                        line += 1;
                        clean.push('\n');
                    } else {
                        clean.push(' ');
                    }
                    idx += 1;
                }
            }
        }
    }

    match mode {
        Mode::StringLit => {
            return Err(Error::Syntax {
                file: file_label.to_string(),
                line,
                detail: "unterminated string literal".to_string(),
            });
        }
        Mode::BlockComment(_) => {
            return Err(Error::Syntax {
                file: file_label.to_string(),
                line,
                detail: "unterminated block comment".to_string(),
            });
        }
        Mode::Code | Mode::LineComment => {}
    }

    if let Some((open, open_line)) = delim_stack.pop() {
        return Err(Error::Syntax {
            file: file_label.to_string(),
            line: open_line,
            detail: format!("unclosed delimiter '{open}'"),
        });
    }

    Ok(SanitizedSource {
        raw_lines: source.lines().map(ToString::to_string).collect(),
        clean_lines: clean.lines().map(ToString::to_string).collect(),
    })
}

fn skip_char_or_lifetime(
    chars: &[char],
    start: usize,
    clean: &mut String,
    line: &mut usize,
) -> usize {
    clean.push(' ');
    let Some(next) = chars.get(start + 1).copied() else {
        return start + 1;
    };
    if next == '\\' {
        clean.push_str("   ");
        return (start + 4).min(chars.len());
    }
    if chars.get(start + 2).copied() == Some('\'') {
        if next == '\n' {
            *line += 1;
            clean.push('\n');
        } else {
            clean.push(' ');
        }
        clean.push(' ');
        return start + 3;
    }
    start + 1
}

fn handle_delimiter(
    file_label: &str,
    ch: char,
    line: usize,
    stack: &mut Vec<(char, usize)>,
) -> Result<(), Error> {
    match ch {
        '{' | '(' | '[' => {
            stack.push((ch, line));
            if stack.len() > MAX_AST_DEPTH {
                return Err(Error::LimitExceeded(format!(
                    "AST delimiter depth in '{file_label}' exceeds {MAX_AST_DEPTH}"
                )));
            }
        }
        '}' | ')' | ']' => {
            let expected = match ch {
                '}' => '{',
                ')' => '(',
                ']' => '[',
                _ => unreachable!(),
            };
            let Some((open, _)) = stack.pop() else {
                return Err(Error::Syntax {
                    file: file_label.to_string(),
                    line,
                    detail: format!("unexpected closing delimiter '{ch}'"),
                });
            };
            if open != expected {
                return Err(Error::Syntax {
                    file: file_label.to_string(),
                    line,
                    detail: format!("mismatched delimiter: opened '{open}' but closed '{ch}'"),
                });
            }
        }
        _ => {}
    }
    Ok(())
}
