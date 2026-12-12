// Mirrors src-tauri/src/model.rs. Keep the two in sync.

export type Mode = "new" | "used";

export type Status =
  | "pass"
  | "info"
  | "warning"
  | "fail"
  | "notSupported"
  | "notTested";

export interface CheckResult {
  id: string;
  category: string;
  title: string;
  status: Status;
  value: string;
  detail: string;
  recommendation: string | null;
  source: string;
}

export type VerdictLevel = "good" | "caution" | "bad";

export interface Verdict {
  level: VerdictLevel;
  headline: string;
  reasons: string[];
  partial: boolean;
}

export interface SpecSummary {
  laptop: string;
  cpu: string;
  gpu: string;
  ram: string;
  storage: string;
  os: string;
}

export interface ScanReport {
  mode: Mode;
  summary: SpecSummary;
  checks: CheckResult[];
  verdict: Verdict;
}
