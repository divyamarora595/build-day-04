//! The report format shared by the binary, the tests and the HTML page.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub command: String,
    pub exit_code: i32,
    pub signal: Option<i32>,
    pub verdict: Verdict,
    pub proof: String,
    pub culprit: Option<Culprit>,
    pub kernel_peak_mb: u64,
    pub limit_mb: Option<u64>,
    pub sample_ms: u64,
    pub timeline: Vec<Point>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Memory,
    Likely,
    Unknown,
    Ok,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Culprit {
    pub pid: i32,
    pub cmd: String,
    pub peak_mb: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub t_ms: u64,
    pub total_mb: u64,
    pub top: Vec<Usage>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    pub pid: i32,
    pub mb: u64,
}

const SECRET_WORDS: [&str; 7] = ["token", "key", "password", "passwd", "secret", "auth", "bearer"];

fn is_secret_word(s: &str) -> bool {
    let s = s.to_lowercase();
    SECRET_WORDS.iter().any(|w| s.contains(w))
}

/// Hide the values after words like token, key and password. Not complete.
pub fn redact(cmd: &str) -> String {
    let mut out = Vec::new();
    let mut hide_next = false;
    for tok in cmd.split_whitespace() {
        if hide_next {
            hide_next = is_secret_word(tok); // "Authorization: Bearer xyz"
            out.push("[redacted]".to_string());
            continue;
        }
        match tok.find(['=', ':']) {
            Some(i) if is_secret_word(&tok[..i]) => {
                if tok.len() > i + 1 {
                    out.push(format!("{}[redacted]", &tok[..=i]));
                } else {
                    out.push(tok.to_string());
                    hide_next = true;
                }
            }
            Some(_) => out.push(tok.to_string()),
            None => {
                hide_next = is_secret_word(tok);
                out.push(tok.to_string());
            }
        }
    }
    out.join(" ")
}

/// Write whykilled-report.json and whykilled-report.html into the current directory.
pub fn write_files(r: &Report) -> std::io::Result<()> {
    std::fs::write("whykilled-report.json", serde_json::to_string_pretty(r)?)?;
    // Every '<' becomes < so a command line cannot close the script tag.
    let json = serde_json::to_string(r)?.replace('<', "\\u003c");
    let html = include_str!("report.html").replacen("__REPORT_JSON__", &json, 1);
    std::fs::write("whykilled-report.html", html)
}

/// The short text for stderr. Empty when the command was not killed.
pub fn summary(r: &Report) -> Vec<String> {
    let head = match r.verdict {
        Verdict::Ok => return Vec::new(),
        Verdict::Memory => "killed by the kernel for low memory",
        Verdict::Likely => "probably killed for low memory",
        Verdict::Unknown => "killed, cause unknown",
    };
    let mut lines = vec![format!("whykilled: `{}` was {head} ({})", r.command, r.proof)];
    if matches!(r.verdict, Verdict::Memory | Verdict::Likely) {
        lines.push(match &r.culprit {
            Some(c) => format!("whykilled: grew most: {} (pid {}), peak {} MB", c.cmd, c.pid, c.peak_mb),
            None => "whykilled: no process can be named with confidence".to_string(),
        });
        let limit = r.limit_mb.map_or("no limit".to_string(), |l| format!("limit {l} MB"));
        lines.push(format!("whykilled: kernel peak {} MB, {limit}; totals count shared pages twice", r.kernel_peak_mb));
    }
    lines.push("whykilled: report in whykilled-report.html (command lines are redacted, not perfectly)".to_string());
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_values_after_secret_words() {
        assert_eq!(redact("curl --token abc123 x"), "curl --token [redacted] x");
        assert_eq!(redact("API_KEY=abc run"), "API_KEY=[redacted] run");
        assert_eq!(redact("login --password=hunter2"), "login --password=[redacted]");
        assert_eq!(redact("-H Authorization: Bearer xyz go"), "-H Authorization: [redacted] [redacted] go");
        assert_eq!(redact("npm run build"), "npm run build");
    }

    #[test]
    fn json_in_html_has_no_raw_lt() {
        let r = Report {
            command: "echo </script>".into(),
            exit_code: 0,
            signal: None,
            verdict: Verdict::Ok,
            proof: String::new(),
            culprit: None,
            kernel_peak_mb: 0,
            limit_mb: None,
            sample_ms: 50,
            timeline: vec![],
        };
        let json = serde_json::to_string(&r).unwrap().replace('<', "\\u003c");
        assert!(!json.contains('<'));
        assert!(serde_json::from_str::<Report>(&json).unwrap().command.contains("</script>"));
    }
}
