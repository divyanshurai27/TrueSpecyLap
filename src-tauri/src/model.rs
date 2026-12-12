//! The result format every check returns, shared with the UI (see `src/types.ts`).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// A laptop the user just bought or received: strict thresholds, "is it really new?".
    New,
    /// A second-hand or refurbished laptop: wear is expected, look for problems.
    Used,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Pass,
    /// A fact worth showing that carries no judgement.
    Info,
    Warning,
    Fail,
    /// This laptop does not expose the data. Never counted against it.
    NotSupported,
    /// The test exists but was not run (yet).
    NotTested,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckResult {
    pub id: String,
    pub category: String,
    pub title: String,
    pub status: Status,
    /// Short value for the results list, e.g. "79.6%".
    pub value: String,
    /// One or two plain-language sentences on what the value means.
    pub detail: String,
    pub recommendation: Option<String>,
    /// Where the data came from, so a reader can check it.
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum VerdictLevel {
    Good,
    Caution,
    Bad,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Verdict {
    pub level: VerdictLevel,
    pub headline: String,
    pub reasons: Vec<String>,
    /// True while some planned tests have not run, so the verdict is provisional.
    pub partial: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecSummary {
    pub laptop: String,
    pub cpu: String,
    pub gpu: String,
    pub ram: String,
    pub storage: String,
    pub os: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub mode: Mode,
    pub summary: SpecSummary,
    pub checks: Vec<CheckResult>,
    pub verdict: Verdict,
}
