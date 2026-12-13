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

// CPU load test (src-tauri/src/cputest.rs)

export interface CpuSample {
  t: number;
  mhz: number | null;
  load: number | null;
  onAc: boolean;
  battery: number | null;
}

export type StopReason = "completed" | "userStopped" | "chargerRemoved" | "batteryLow";

export interface CpuTestOutcome {
  check: CheckResult;
  stopReason: StopReason;
  baseMhz: number | null;
  report: ScanReport | null;
}

export interface PowerStatus {
  onAc: boolean;
  battery: number | null;
  hasBattery: boolean;
}

// GPU load test (src-tauri/src/gputest.rs)

export interface GpuSample {
  t: number;
  gpu: string;
  load: number | null;
  tempC: number | null;
  clockMhz: number | null;
  onAc: boolean;
  battery: number | null;
}

export interface GpuTestOutcome {
  check: CheckResult;
  stopReason: string | null;
  report: ScanReport | null;
}

// SSD speed test (src-tauri/src/ssdtest.rs)

export interface SsdProgress {
  phase: "write" | "read" | "random";
  done: number;
  mbps: number;
}

export interface SsdSpeeds {
  seqWrite: number;
  seqRead: number;
  randomRead: number;
  randomIops: number;
  freeBytes: number;
  totalBytes: number;
}

export interface SsdTestOutcome {
  check: CheckResult;
  speeds: SsdSpeeds | null;
  report: ScanReport | null;
}
