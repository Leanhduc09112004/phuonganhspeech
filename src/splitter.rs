/// Smart English sentence and clause splitter tailored for C1 translation & interpreting practice.

const TITLE_ABBREVIATIONS: &[&str] = &[
    "mr.", "mrs.", "ms.", "dr.", "prof.", "sr.", "jr.", "st.", "vs.", "e.g.", "i.e.",
    "ph.d.", "m.a.", "b.a.", "no.", "fig.", "al.", "inc.", "ltd.", "corp.",
    "jan.", "feb.", "mar.", "apr.", "jun.", "jul.", "aug.", "sep.", "sept.",
    "oct.", "nov.", "dec.", "approx.", "est.", "dept.", "gov.", "gen.", "col.", "lt.", "sgt.",
];

const SENTENCE_ENDING_ABBREVIATIONS: &[&str] = &[
    "etc.", "p.m.", "a.m.", "u.s.", "u.k.", "u.n.", "e.u.",
];

/// Split input English text into clean, speakable segments.
/// When `split_clauses` is true, sentences longer than 18 words are further split
/// at natural clause boundaries (semicolons, colons, em-dashes, or commas).
pub fn split_text(input: &str, split_clauses: bool) -> Vec<String> {
    let mut results = Vec::new();

    // Process paragraph by paragraph so explicit line breaks always create a boundary
    for raw_para in input.lines() {
        let para = normalize_whitespace(raw_para);
        if para.is_empty() {
            continue;
        }

        let sentences = split_sentences(&para);
        for sentence in sentences {
            if split_clauses && word_count(&sentence) > 18 {
                let clauses = split_long_sentence(&sentence);
                for clause in clauses {
                    let clean = clause.trim();
                    if !clean.is_empty() {
                        results.push(clean.to_string());
                    }
                }
            } else {
                let clean = sentence.trim();
                if !clean.is_empty() {
                    results.push(clean.to_string());
                }
            }
        }
    }

    results
}

fn normalize_whitespace(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn word_count(s: &str) -> usize {
    s.split_whitespace().count()
}

fn should_keep_attached(token: &str, next_token: Option<&&str>) -> bool {
    let trimmed = token
        .trim_start_matches(|c: char| matches!(c, '"' | '\'' | '(' | '[' | '“' | '‘'))
        .trim_end_matches(|c: char| matches!(c, '"' | '\'' | ')' | ']' | '”' | '’' | ',' | ';' | ':'))
        .to_lowercase();

    if TITLE_ABBREVIATIONS.contains(&trimmed.as_str()) {
        return true;
    }

    let next_starts_upper = next_token
        .and_then(|t| t.chars().find(|c| c.is_alphabetic()))
        .map(|c| c.is_uppercase())
        .unwrap_or(false);

    if SENTENCE_ENDING_ABBREVIATIONS.contains(&trimmed.as_str()) {
        // Keep attached unless followed by a capitalized new sentence starter
        return !next_starts_upper;
    }

    // Single capital letter with period (e.g., "J." in "J. K. Rowling")
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() == 2 && chars[0].is_ascii_alphabetic() && chars[1] == '.' {
        return true;
    }

    // Acronyms with internal dots like "U.S.A."
    if trimmed.ends_with('.') && trimmed.matches('.').count() >= 2 && trimmed.len() <= 8 {
        return !next_starts_upper;
    }

    false
}

fn split_sentences(paragraph: &str) -> Vec<String> {
    let tokens: Vec<&str> = paragraph.split_whitespace().collect();
    let mut sentences = Vec::new();
    let mut current: Vec<&str> = Vec::new();

    for (idx, token) in tokens.iter().enumerate() {
        current.push(token);

        let clean_end = token.trim_end_matches(|c: char| {
            matches!(c, '"' | '\'' | ')' | ']' | '”' | '’')
        });

        let ends_with_terminal = clean_end.ends_with('.')
            || clean_end.ends_with('?')
            || clean_end.ends_with('!');

        if ends_with_terminal {
            let next_token = tokens.get(idx + 1);
            let is_ellipsis = clean_end.ends_with("...");
            let next_starts_lower = next_token
                .and_then(|t| t.chars().next())
                .map(|c| c.is_lowercase())
                .unwrap_or(false);

            if should_keep_attached(token, next_token) || (is_ellipsis && next_starts_lower) {
                continue;
            }

            sentences.push(current.join(" "));
            current.clear();
        }
    }

    if !current.is_empty() {
        sentences.push(current.join(" "));
    }

    sentences
}

fn split_long_sentence(sentence: &str) -> Vec<String> {
    let mut chunks = Vec::new();
    let tokens: Vec<&str> = sentence.split_whitespace().collect();
    let mut current: Vec<&str> = Vec::new();

    for (idx, token) in tokens.iter().enumerate() {
        current.push(token);
        let remaining = tokens.len().saturating_sub(idx + 1);

        let is_strong_clause_break = token.ends_with(';')
            || token.ends_with(':')
            || token.ends_with('—')
            || *token == "—"
            || *token == "-";

        let is_comma_break = token.ends_with(',');

        // Only split if both the current chunk and remaining text have enough words to form a meaningful sense group
        if (is_strong_clause_break && current.len() >= 5 && remaining >= 5)
            || (is_comma_break && current.len() >= 8 && remaining >= 7)
        {
            chunks.push(current.join(" "));
            current.clear();
        }
    }

    if !current.is_empty() {
        chunks.push(current.join(" "));
    }

    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_abbreviations_intact() {
        let text = "Dr. Smith visited the U.S. in Jan. 2026. He met Prof. Lee at 3.14 p.m. Was it useful?";
        let parts = split_text(text, false);
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0], "Dr. Smith visited the U.S. in Jan. 2026.");
        assert_eq!(parts[1], "He met Prof. Lee at 3.14 p.m.");
        assert_eq!(parts[2], "Was it useful?");
    }

    #[test]
    fn splits_long_sentence_on_clauses() {
        let text = "Although economic indicators suggest a gradual recovery across major markets, policymakers remain cautious about persistent inflationary pressures, which could undermine long-term consumer confidence.";
        let parts = split_text(text, true);
        assert!(parts.len() >= 2);
    }
}
