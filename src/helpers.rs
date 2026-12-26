use std::path::PathBuf;

pub fn default_downloads_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| PathBuf::from(h).join("Downloads"))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn format_bytes(num_bytes: f64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut value = num_bytes.max(0.0);
    for unit in &units[..units.len() - 1] {
        if value < 1024.0 {
            return format!("{value:.1} {unit}");
        }
        value /= 1024.0;
    }
    format!("{value:.1} TB")
}

pub fn format_eta(seconds: f64) -> String {
    if seconds <= 0.0 || !seconds.is_finite() {
        return "--:--".to_string();
    }
    let total = seconds as u64;
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let secs = total % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes:02}:{secs:02}")
    }
}

pub fn normalize_source(raw: &str) -> String {
    let mut cleaned = raw.trim().to_string();
    if let Some(rest) = cleaned.strip_prefix("& ") {
        cleaned = rest.trim().to_string();
    }
    if ((cleaned.starts_with('"') && cleaned.ends_with('"'))
        || (cleaned.starts_with('\'') && cleaned.ends_with('\'')))
        && cleaned.len() >= 2
    {
        cleaned = cleaned[1..cleaned.len() - 1].trim().to_string();
    }
    if cleaned.to_ascii_lowercase().starts_with("file:///") {
        cleaned = cleaned[8..].replace("%20", " ");
    }
    cleaned
}

fn push_token(results: &mut Vec<String>, raw_token: &str) {
    let token = normalize_source(raw_token);
    if !token.is_empty() && token != "&" {
        results.push(token);
    }
}

pub fn extract_sources(raw: &str) -> Vec<String> {
    let mut results = Vec::new();

    for line in raw.lines() {
        let text = line.trim();
        if text.is_empty() {
            continue;
        }
        if text.to_ascii_lowercase().starts_with("magnet:") {
            results.push(text.to_string());
            continue;
        }

        let whole = normalize_source(text);
        let has_quotes = text.contains('"') || text.contains('\'');
        let torrent_count = text.to_ascii_lowercase().matches(".torrent").count();
        if (!has_quotes && torrent_count <= 1) || PathBuf::from(&whole).exists() {
            push_token(&mut results, &whole);
            continue;
        }

        let (mut in_double, mut in_single) = (false, false);
        let mut current = String::new();
        for ch in text.chars() {
            if ch == '"' && !in_single {
                in_double = !in_double;
                continue;
            }
            if ch == '\'' && !in_double {
                in_single = !in_single;
                continue;
            }
            if ch.is_whitespace() && !in_double && !in_single {
                push_token(&mut results, &current);
                current.clear();
                continue;
            }
            current.push(ch);
        }
        push_token(&mut results, &current);
    }

    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_bytes_and_eta() {
        assert_eq!(format_bytes(0.0), "0.0 B");
        assert_eq!(format_bytes(1024.0), "1.0 KB");
        assert_eq!(format_bytes(5.0 * 1024.0 * 1024.0), "5.0 MB");
        assert_eq!(format_eta(0.0), "--:--");
        assert_eq!(format_eta(65.0), "01:05");
        assert_eq!(format_eta(3661.0), "1:01:01");
    }

    #[test]
    fn test_normalize_and_extract_sources() {
        assert_eq!(
            normalize_source(r#"  "C:\Users\Axel Mis\file.torrent"  "#),
            r"C:\Users\Axel Mis\file.torrent"
        );
        assert_eq!(
            normalize_source(r"& 'C:\Users\Axel Mis\file.torrent'"),
            r"C:\Users\Axel Mis\file.torrent"
        );
        assert_eq!(
            extract_sources(r#""C:\a\one.torrent" "C:\b\two.torrent""#),
            vec![r"C:\a\one.torrent", r"C:\b\two.torrent"]
        );
        assert_eq!(
            extract_sources(r"C:\Users\Axel Mis\Downloads\sintel.torrent"),
            vec![r"C:\Users\Axel Mis\Downloads\sintel.torrent"]
        );
        assert_eq!(
            extract_sources(
                r#""C:\Users\Axel Mis\Downloads\a.torrent" "C:\Users\Axel Mis\Downloads\b.torrent""#
            ),
            vec![
                r"C:\Users\Axel Mis\Downloads\a.torrent",
                r"C:\Users\Axel Mis\Downloads\b.torrent"
            ]
        );
    }
}
