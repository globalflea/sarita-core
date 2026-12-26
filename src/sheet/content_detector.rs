// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Typographical and mathematical scanner identifying rich formatting constructs in spreadsheet strings.

/// Scanner identifying Markdown and LaTeX tokens in cell strings.
pub struct ContentDetector;

impl ContentDetector {
    /// Inspects whether the input text contains Markdown or LaTeX markup tokens.
    #[must_use]
    pub fn contains_rich_content(text: &str) -> bool {
        if text.len() < 2 {
            return false;
        }

        let has_triggers = text.contains('$')
            || text.contains('*')
            || text.contains('_')
            || text.contains('`')
            || text.contains('~')
            || text.contains('[')
            || text.contains('<');

        if !has_triggers {
            return false;
        }

        // 1. LaTeX Math ($...$ or $$...$$)
        if Self::contains_latex_math(text) {
            return true;
        }

        // 2. Bold (**...** or __...__)
        if (text.contains("**") && text.split("**").count() >= 3)
            || (text.contains("__") && text.split("__").count() >= 3)
        {
            return true;
        }

        // 3. Inline code (`...`)
        if text.contains('`') && text.split('`').count() >= 3 {
            return true;
        }

        // 4. Strikethrough (~~...~~ or ~...~)
        if (text.contains("~~") && text.split("~~").count() >= 3)
            || (text.contains('~') && text.split('~').count() >= 3)
        {
            return true;
        }

        // 5. Markdown Link ([text](url))
        if let Some(open_b) = text.find('[') {
            if let Some(close_b) = text[open_b..].find(']') {
                let close_idx = open_b + close_b;
                if text[close_idx..].starts_with("](") && text[close_idx..].contains(')') {
                    return true;
                }
            }
        }

        // 6. Italic (*...* or _..._)
        if Self::contains_emphasis(text, '*') || Self::contains_emphasis(text, '_') {
            return true;
        }

        // 7. Safe HTML tags
        if text.contains("<kbd>")
            || text.contains("<sub>")
            || text.contains("<sup>")
            || text.contains("<mark>")
            || text.contains("<ins>")
        {
            return true;
        }

        false
    }

    /// Strips Markdown and LaTeX formatting syntax tokens from text for plain geometry estimation.
    #[must_use]
    pub fn strip_markup_tokens(text: &str) -> String {
        if text.is_empty() {
            return String::new();
        }
        let mut result = text.to_string();

        result = result.replace("$$", "").replace('$', "");

        for cmd in latex_commands() {
            result = result.replace(cmd, "");
        }

        for token in ["***", "**", "*", "___", "__", "~~", "~", "`", "{", "}"] {
            result = result.replace(token, "");
        }

        // Strip markdown links: [text](url) -> text
        while let Some(open_b) = result.find('[') {
            if let Some(close_b) = result[open_b..].find(']') {
                let close_idx = open_b + close_b;
                if result[close_idx..].starts_with("](") {
                    if let Some(close_p) = result[close_idx..].find(')') {
                        let link_text = &result[open_b + 1..close_idx];
                        let full_end = close_idx + close_p + 1;
                        result = format!("{}{}{}", &result[..open_b], link_text, &result[full_end..]);
                        continue;
                    }
                }
            }
            break;
        }

        result.trim().to_string()
    }

    fn contains_latex_math(text: &str) -> bool {
        let bytes = text.as_bytes();
        let len = bytes.len();
        let mut i = 0;
        while i < len {
            if bytes[i] == b'$' {
                if i + 1 < len && bytes[i + 1] == b'$' {
                    // Display math $$...$$
                    if let Some(rest) = text[i + 2..].find("$$") {
                        if rest > 0 {
                            return true;
                        }
                    }
                    i += 2;
                    continue;
                }
                // Inline math: char after must not be whitespace or '$'
                if i + 1 < len && !bytes[i + 1].is_ascii_whitespace() && bytes[i + 1] != b'$' {
                    let mut j = i + 1;
                    while j < len {
                        if bytes[j] == b'$' && bytes[j - 1] != b'\\' && !bytes[j - 1].is_ascii_whitespace() {
                            return true;
                        }
                        j += 1;
                    }
                }
            }
            i += 1;
        }
        false
    }

    fn contains_emphasis(text: &str, delim: char) -> bool {
        let bytes = text.as_bytes();
        let d = delim as u8;
        let len = bytes.len();
        for i in 0..len {
            if bytes[i] == d && i + 1 < len && !bytes[i + 1].is_ascii_whitespace() {
                for j in (i + 2)..len {
                    if bytes[j] == d && !bytes[j - 1].is_ascii_whitespace() {
                        return true;
                    }
                }
            }
        }
        false
    }
}

fn latex_commands() -> &'static [&'static str] {
    &[
        "\\frac", "\\sqrt", "\\sum", "\\int", "\\prod", "\\mathbf", "\\text", "\\alpha", "\\beta", "\\gamma",
        "\\sigma", "\\mu", "\\pi", "\\theta", "\\left", "\\right", "\\cdot", "\\times", "\\pm", "\\infty",
    ]
}
