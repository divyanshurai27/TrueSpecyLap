import type { CheckResult, Status } from "./types";
import { StatusGlyph } from "./icons";

export const STATUS_LABEL: Record<Status, string> = {
  pass: "Pass",
  info: "Info",
  warning: "Warning",
  fail: "Fail",
  notSupported: "Not supported",
  notTested: "Not tested",
};

export function CheckRow({ check }: { check: CheckResult }) {
  return (
    <div className={`check-row ${check.status}`}>
      <div className="check-main">
        <div className="row-title">{check.title}</div>
        {check.detail && <p className="check-detail">{check.detail}</p>}
        {check.recommendation && <p className="check-rec">{check.recommendation}</p>}
        <p className="check-source">Source: {check.source}</p>
      </div>
      <div className="check-side">
        <span className="row-value">{check.value}</span>
        <span className={`chip ${check.status}`}>
          <StatusGlyph status={check.status} size={14} />
          {STATUS_LABEL[check.status]}
        </span>
      </div>
    </div>
  );
}
