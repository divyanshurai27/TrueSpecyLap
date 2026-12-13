// Small inline icons (no icon font, no network) drawn on a 24px grid.
import type { ReactNode } from "react";

function Svg({ children, size = 20 }: { children: ReactNode; size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.8}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden
    >
      {children}
    </svg>
  );
}

/** The app icon: blue tile with a laptop and a check mark. Same art as src-tauri/icons. */
export const LogoMark = ({ size = 28 }: { size?: number }) => (
  <svg width={size} height={size} viewBox="0 0 1024 1024" aria-hidden>
    <defs>
      <linearGradient id="logo-bg" x1="0.1" y1="0" x2="0.9" y2="1">
        <stop offset="0" stopColor="#3d8bff" />
        <stop offset="0.55" stopColor="#1f5fd1" />
        <stop offset="1" stopColor="#1a3f9e" />
      </linearGradient>
    </defs>
    <rect x="48" y="48" width="928" height="928" rx="212" fill="url(#logo-bg)" />
    <rect x="236" y="268" width="552" height="372" rx="44" fill="#fff" />
    <path d="M176 676h672v8a40 40 0 0 1-40 40H216a40 40 0 0 1-40-40z" fill="#fff" />
    <path d="M398 456l84 84 150-164" fill="none" stroke="#1f5fd1" strokeWidth={66} strokeLinecap="round" strokeLinejoin="round" />
  </svg>
);

export const IconGrid = () => (
  <Svg size={18}>
    <rect x="3" y="3" width="7" height="7" rx="1.5" />
    <rect x="14" y="3" width="7" height="7" rx="1.5" />
    <rect x="3" y="14" width="7" height="7" rx="1.5" />
    <rect x="14" y="14" width="7" height="7" rx="1.5" />
  </Svg>
);

export const IconList = () => (
  <Svg size={18}>
    <path d="M9 6h12M9 12h12M9 18h12" />
    <path d="m3 6 1.2 1.2L6.5 5M3 12l1.2 1.2 2.3-2.2M3 18l1.2 1.2 2.3-2.2" />
  </Svg>
);

export const IconInfo = () => (
  <Svg size={18}>
    <circle cx="12" cy="12" r="9" />
    <path d="M12 11v5M12 8h.01" />
  </Svg>
);

export const IconSun = () => (
  <Svg size={15}>
    <circle cx="12" cy="12" r="4" />
    <path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" />
  </Svg>
);

export const IconMoon = () => (
  <Svg size={15}>
    <path d="M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5Z" />
  </Svg>
);

export const IconPrint = () => (
  <Svg size={16}>
    <path d="M7 9V3h10v6" />
    <rect x="3" y="9" width="18" height="8" rx="2" />
    <path d="M7 14h10v7H7z" />
  </Svg>
);

export const IconRefresh = () => (
  <Svg size={16}>
    <path d="M20 11a8 8 0 0 0-14.5-4.5L4 8" />
    <path d="M4 3v5h5" />
    <path d="M4 13a8 8 0 0 0 14.5 4.5L20 16" />
    <path d="M20 21v-5h-5" />
  </Svg>
);

/** Filled status glyphs used in chips and the verdict badge. */
export const StatusGlyph = ({ status, size = 16 }: { status: string; size?: number }) => {
  const common = { width: size, height: size, viewBox: "0 0 24 24", "aria-hidden": true } as const;
  switch (status) {
    case "pass":
    case "good":
      return (
        <svg {...common}>
          <circle cx="12" cy="12" r="10" fill="currentColor" />
          <path d="m7.5 12.2 3 3 6-6.4" fill="none" stroke="#fff" strokeWidth={2.2} strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      );
    case "warning":
    case "caution":
      return (
        <svg {...common}>
          <path d="M10.3 3.6a2 2 0 0 1 3.4 0l8 14A2 2 0 0 1 20 20.6H4a2 2 0 0 1-1.7-3l8-14Z" fill="currentColor" />
          <path d="M12 9v4.5M12 17h.01" stroke="#fff" strokeWidth={2.2} strokeLinecap="round" />
        </svg>
      );
    case "fail":
    case "bad":
      return (
        <svg {...common}>
          <circle cx="12" cy="12" r="10" fill="currentColor" />
          <path d="m8.5 8.5 7 7M15.5 8.5l-7 7" stroke="#fff" strokeWidth={2.2} strokeLinecap="round" />
        </svg>
      );
    case "info":
      return (
        <svg {...common}>
          <circle cx="12" cy="12" r="10" fill="currentColor" />
          <path d="M12 11v5.5M12 7.5h.01" stroke="#fff" strokeWidth={2.2} strokeLinecap="round" />
        </svg>
      );
    default:
      return (
        <svg {...common}>
          <circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" strokeWidth={2} />
          <path d="M8 12h8" stroke="currentColor" strokeWidth={2} strokeLinecap="round" />
        </svg>
      );
  }
};

export const IconUsed = () => (
  <Svg size={26}>
    <path d="M3 12a9 9 0 0 1 15.5-6.2L21 8" />
    <path d="M21 3v5h-5" />
    <path d="M21 12a9 9 0 0 1-15.5 6.2L3 16" />
    <path d="M3 21v-5h5" />
  </Svg>
);

export const IconNew = () => (
  <Svg size={26}>
    <path d="M21 8 12 3 3 8v8l9 5 9-5V8Z" />
    <path d="m3 8 9 5 9-5" />
    <path d="M12 13v8" />
  </Svg>
);

export const IconLaptop = () => (
  <Svg>
    <rect x="4" y="4" width="16" height="11" rx="1.5" />
    <path d="M2 19h20" />
  </Svg>
);

export const IconCpu = () => (
  <Svg>
    <rect x="6" y="6" width="12" height="12" rx="1.5" />
    <rect x="9.5" y="9.5" width="5" height="5" />
    <path d="M9 2v3M15 2v3M9 19v3M15 19v3M2 9h3M2 15h3M19 9h3M19 15h3" />
  </Svg>
);

export const IconGpu = () => (
  <Svg>
    <rect x="2" y="6" width="20" height="12" rx="1.5" />
    <circle cx="9" cy="12" r="3" />
    <path d="M15 10h4M15 14h4" />
  </Svg>
);

export const IconRam = () => (
  <Svg>
    <rect x="2" y="7" width="20" height="9" rx="1" />
    <path d="M6 10v3M10 10v3M14 10v3M18 10v3M5 16v3M19 16v3" />
  </Svg>
);

export const IconDisk = () => (
  <Svg>
    <rect x="3" y="4" width="18" height="16" rx="2" />
    <path d="M7 15h4" />
    <circle cx="16.5" cy="15" r="1" />
  </Svg>
);

export const IconWindows = () => (
  <Svg>
    <path d="M3 5.5 10.5 4.5v7H3zM13 4.2 21 3v8.5h-8zM3 13h7.5v7L3 19zM13 13h8v8l-8-1.2z" />
  </Svg>
);

export const IconBattery = () => (
  <Svg>
    <rect x="2" y="7" width="17" height="10" rx="2" />
    <path d="M22 11v2" />
    <path d="M6 10v4M9.5 10v4" />
  </Svg>
);

export const IconDisplay = () => (
  <Svg>
    <rect x="3" y="4" width="18" height="12" rx="1.5" />
    <path d="M8 20h8M12 16v4" />
  </Svg>
);

export const IconPower = () => (
  <Svg>
    <path d="M13 2 4 14h7l-1 8 9-12h-7l1-8Z" />
  </Svg>
);

export const IconHand = () => (
  <Svg>
    <path d="M8 13V5.5a1.5 1.5 0 0 1 3 0V12M11 11.5v-7a1.5 1.5 0 0 1 3 0V12M14 11.5V7a1.5 1.5 0 0 1 3 0v7a7 7 0 0 1-7 7h-.5a6 6 0 0 1-4.6-2.2L4 16.5a1.6 1.6 0 0 1 2.4-2.1L8 16" />
  </Svg>
);

export const IconCheck = () => (
  <Svg size={16}>
    <path d="m5 12 5 5 9-10" />
  </Svg>
);

export const IconArrow = () => (
  <Svg size={16}>
    <path d="M5 12h14M13 6l6 6-6 6" />
  </Svg>
);

export const IconShield = () => (
  <Svg size={16}>
    <path d="M12 2 4 5v6c0 5 3.4 9.4 8 11 4.6-1.6 8-6 8-11V5l-8-3Z" />
  </Svg>
);

export const CATEGORY_ICON: Record<string, () => ReactNode> = {
  System: IconLaptop,
  CPU: IconCpu,
  GPU: IconGpu,
  Memory: IconRam,
  Storage: IconDisk,
  Battery: IconBattery,
  Display: IconDisplay,
  Power: IconPower,
  "Hands-on": IconHand,
};

export const IconGauge = () => (
  <Svg size={18}>
    <path d="M4.5 18a8.5 8.5 0 1 1 15 0" />
    <path d="m12 13 3.5-4" />
    <circle cx="12" cy="13.5" r="1.4" fill="currentColor" stroke="none" />
  </Svg>
);

export const IconPlay = () => (
  <Svg size={16}>
    <path d="M7 5.5v13l11-6.5-11-6.5Z" fill="currentColor" />
  </Svg>
);

export const IconStop = () => (
  <Svg size={16}>
    <rect x="6" y="6" width="12" height="12" rx="2" fill="currentColor" />
  </Svg>
);

export const IconPlug = () => (
  <Svg size={18}>
    <path d="M9 3v5M15 3v5M6.5 8h11v3a5.5 5.5 0 0 1-11 0V8ZM12 16.5V21" />
  </Svg>
);

export const IconKeyboard = () => (
  <Svg>
    <rect x="2.5" y="6" width="19" height="12" rx="2" />
    <path d="M6 9.5h.01M9 9.5h.01M12 9.5h.01M15 9.5h.01M18 9.5h.01M6 12.5h.01M9 12.5h.01M12 12.5h.01M15 12.5h.01M18 12.5h.01M8 15.5h8" />
  </Svg>
);

export const IconSpeaker = () => (
  <Svg>
    <path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5H4Z" />
    <path d="M15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11" />
  </Svg>
);

export const IconMic = () => (
  <Svg>
    <rect x="9" y="3" width="6" height="11" rx="3" />
    <path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21" />
  </Svg>
);

export const IconCamera = () => (
  <Svg>
    <path d="M4 7.5h3l1.5-2h7l1.5 2h3v11H4v-11Z" />
    <circle cx="12" cy="13" r="3.5" />
  </Svg>
);

export const IconUsb = () => (
  <Svg>
    <path d="M12 3v15M12 3l-2 3h4l-2-3ZM12 13l-4-2.5V8M12 15l4-2.5V10" />
    <circle cx="12" cy="19.5" r="1.5" />
    <rect x="6.8" y="6.5" width="2.4" height="2" rx=".4" />
    <circle cx="16" cy="9" r="1.2" />
  </Svg>
);

export const IconScreen = () => (
  <Svg>
    <rect x="3" y="4" width="18" height="12.5" rx="1.5" />
    <path d="M9 20h6M12 16.5V20" />
  </Svg>
);
