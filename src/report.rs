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
    /// The sampling process was killed, so there are no samples.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sampler_killed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Memory,
    Likely,
    Unknown,
    /// The command ended by itself, but a process was killed for low memory.
    Child,
    Ok,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Culprit {
    pub pid: i32,
    pub cmd: String,
    pub peak_mb: u64,
    /// Process name, set only when the culprit is a group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

/// Memory held together by processes with one name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupUsage {
    pub name: String,
    pub mb: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub t_ms: u64,
    pub total_mb: u64,
    pub top: Vec<Usage>,
    /// The largest group of three or more same-named processes at this moment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<GroupUsage>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    pub pid: i32,
    pub mb: u64,
}

const SECRET_WORDS: [&str; 14] = [
    "token", "key", "password", "passwd", "pwd", "secret", "auth", "bearer", "credential", "cookie", "session", "sk", "pass", "cert",
];
const SECRET_PREFIXES: [&str; 7] = ["ghp_", "gho_", "ghs_", "github_pat_", "sk-", "xox", "AKIA"];

fn is_secret_word(s: &str) -> bool {
    let s = s.to_lowercase();
    SECRET_WORDS.iter().any(|w| s.contains(w))
}

/// "user:pw@host" inside a URL or connection string.
fn hide_userinfo(tok: &str) -> String {
    match (tok.find("://"), tok.find('@')) {
        (Some(i), Some(at)) if at > i + 3 && !tok[i + 3..at].contains('/') => {
            format!("{}[redacted]{}", &tok[..i + 3], &tok[at..])
        }
        _ => tok.to_string(),
    }
}

/// Hide the values after words like token, key and password. Not complete.
pub fn redact(cmd: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut hide_next = 0u8; // how many following tokens to hide
    for tok in cmd.split_whitespace() {
        let tok: String = tok.chars().filter(|c| !c.is_control()).collect();
        if hide_next > 0 && (tok == "=" || tok == ":") {
            out.push(tok);
            continue;
        }
        if hide_next > 0 {
            // "Authorization: Bearer xyz", "TOKEN = xyz": keep hiding while the word is a keyword
            hide_next = if is_secret_word(&tok) && !tok.contains('=') { 1 } else { hide_next - 1 };
            out.push("[redacted]".to_string());
            continue;
        }
        let prev = out.last().map(String::as_str).unwrap_or("");
        if matches!(prev, "-u" | "--user" | "--proxy-user") && tok.contains(':') {
            out.push("[redacted]".to_string());
            continue;
        }
        if SECRET_PREFIXES.iter().any(|p| tok.starts_with(p)) {
            out.push("[redacted]".to_string());
            continue;
        }
        if tok.len() > 2 && tok.starts_with("-p") && !tok.starts_with("--") {
            out.push("-p[redacted]".to_string()); // mysql -pSECRET; over-hides -pedantic
            continue;
        }
        let tok = hide_userinfo(&tok);
        match tok.find(['=', ':']) {
            Some(i) if is_secret_word(&tok[..i]) => {
                if tok.len() > i + 1 {
                    out.push(format!("{}[redacted]", &tok[..=i]));
                } else {
                    out.push(tok.to_string());
                    hide_next = if tok.ends_with(':') { 2 } else { 1 };
                }
            }
            Some(_) => out.push(tok.to_string()),
            None => {
                hide_next = if is_secret_word(&tok) { 1 + u8::from(tok.ends_with(':')) } else { 0 };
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
        Verdict::Memory => "was killed by the kernel for low memory",
        Verdict::Likely => "was probably killed for low memory",
        Verdict::Unknown => "was killed, cause unknown",
        Verdict::Child => "ended by itself, but a process was killed for low memory",
    };
    let mut lines = vec![format!("whykilled: `{}` {head} ({})", r.command, r.proof)];
    if matches!(r.verdict, Verdict::Memory | Verdict::Likely | Verdict::Child) {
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
        assert_eq!(redact("git clone https://user:pw@host/r"), "git clone https://[redacted]@host/r");
        assert_eq!(redact("curl -u me:pw x"), "curl -u [redacted] x");
        assert_eq!(redact("curl -H Cookie: session=X y"), "curl -H Cookie: [redacted] [redacted]");
        assert_eq!(redact("TOKEN = abc run"), "TOKEN = [redacted] run");
        assert_eq!(redact("a Authorization: Basic QWxh b"), "a Authorization: [redacted] [redacted] b");
        assert_eq!(redact("push ghp_abcdef"), "push [redacted]");
        assert_eq!(redact("mysql -pSECRET db"), "mysql -p[redacted] db");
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
            sampler_killed: false,
        };
        let json = serde_json::to_string(&r).unwrap().replace('<', "\\u003c");
        assert!(!json.contains('<'));
        assert!(serde_json::from_str::<Report>(&json).unwrap().command.contains("</script>"));
    }
}
