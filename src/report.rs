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
