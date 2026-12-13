// Real scan output from the development laptop (serial redacted).
// Used only in `npm run dev` outside Tauri, so the UI can be designed in a browser.
import type { ScanReport } from "../types";

export const sampleReport: ScanReport = {
  mode: "used",
  summary: {
    laptop: "LENOVO 82XV",
    cpu: "12th Gen Intel(R) Core(TM) i5-12450H",
    gpu: "NVIDIA GeForce RTX 3050 6GB Laptop GPU",
    ram: "16 GB",
    storage: "512 GB NVMe SSD",
    os: "Microsoft Windows 11 Home Single Language",
  },
  checks: [
    { id: "system", category: "System", title: "Laptop model", status: "info", value: "LENOVO 82XV", detail: "Serial number REDACTED. Enter it on the maker's warranty page to check warranty status and the original configuration. Microsoft Windows 11 Home Single Language installed on 2025-07-11.", recommendation: null, source: "WMI" },
    { id: "cpu", category: "CPU", title: "Processor", status: "info", value: "12th Gen Intel(R) Core(TM) i5-12450H", detail: "8 cores, 12 threads. Check that this matches the listing exactly, including the generation and suffix (H, U, HX).", recommendation: null, source: "WMI Win32_Processor" },
    { id: "gpu", category: "GPU", title: "Dedicated graphics", status: "pass", value: "NVIDIA GeForce RTX 3050 6GB Laptop GPU, 6 GB", detail: "The graphics chip is detected with a working driver and its memory size is confirmed. Driver 621.24.", recommendation: null, source: "nvidia-smi" },
    { id: "gpu-power", category: "GPU", title: "Graphics power limit (TGP)", status: "info", value: "60 W (up to 95 W)", detail: "The same graphics chip ships at very different power limits, and a higher limit usually means more gaming performance. Compare this with the listing or reviews of this exact model.", recommendation: null, source: "nvidia-smi" },
    { id: "gpu-temp", category: "GPU", title: "Graphics temperature", status: "pass", value: "51 °C", detail: "Normal for a laptop that is not under heavy load.", recommendation: null, source: "nvidia-smi" },
    { id: "ram", category: "Memory", title: "Memory (RAM)", status: "info", value: "16 GB", detail: "2 module(s): 8 GB + 8 GB SK Hynix", recommendation: null, source: "WMI Win32_PhysicalMemory" },
    { id: "ram-channels", category: "Memory", title: "Memory channels", status: "pass", value: "Dual channel", detail: "Memory is spread over two channels, which gives the best speed for games and integrated graphics.", recommendation: null, source: "WMI Win32_PhysicalMemory" },
    { id: "ram-speed", category: "Memory", title: "Memory speed", status: "info", value: "4800 of 5600 MT/s", detail: "The memory runs below its module rating. This is normal: it runs at the fastest speed the processor and laptop support.", recommendation: null, source: "WMI Win32_PhysicalMemory" },
    { id: "disk", category: "Storage", title: "Storage health", status: "pass", value: "Healthy, 512 GB NVMe SSD", detail: "SAMSUNG MZAL4512HBLU-00BL2 reports no health problems.", recommendation: null, source: "Windows Storage (Get-PhysicalDisk)" },
    { id: "battery", category: "Battery", title: "Battery health", status: "warning", value: "79.6% (47.8 of 60.0 Wh)", detail: "The battery has lost some of its original capacity, so it will last less on a charge.", recommendation: "Expect shorter battery life. Use it to negotiate the price.", source: "powercfg /batteryreport" },
    { id: "battery-cycles", category: "Battery", title: "Charge cycles", status: "pass", value: "408", detail: "Normal for this kind of laptop.", recommendation: null, source: "powercfg /batteryreport" },
    { id: "display", category: "Display", title: "Screen", status: "info", value: "1920 × 1080 at 120 Hz", detail: "Resolution and refresh rate of the current screen. Check that they match the listing.", recommendation: null, source: "WMI Win32_VideoController" },
    { id: "power", category: "Power", title: "Charger", status: "pass", value: "Connected", detail: "The charger is connected, so performance tests will run at full power.", recommendation: null, source: "WMI BatteryStatus" },
    { id: "test-cpu", category: "CPU", title: "CPU load and throttling test", status: "notTested", value: "Not run yet", detail: "This test is planned for the next TrueSpecyLap build.", recommendation: null, source: "TrueSpecyLap" },
    { id: "test-gpu", category: "GPU", title: "GPU load test", status: "notTested", value: "Not run yet", detail: "This test is planned for the next TrueSpecyLap build.", recommendation: null, source: "TrueSpecyLap" },
    { id: "test-ssd", category: "Storage", title: "SSD speed test", status: "notTested", value: "Not run yet", detail: "This test is planned for the next TrueSpecyLap build.", recommendation: null, source: "TrueSpecyLap" },
    { id: "test-screen", category: "Hands-on", title: "Screen: dead pixels and backlight", status: "notTested", value: "Not run yet", detail: "Open Tests and run this hands-on check. It takes under a minute.", recommendation: null, source: "Your check in TrueSpecyLap" },
    { id: "test-keyboard", category: "Hands-on", title: "Keyboard", status: "notTested", value: "Not run yet", detail: "Open Tests and run this hands-on check. It takes under a minute.", recommendation: null, source: "Your check in TrueSpecyLap" },
    { id: "test-speakers", category: "Hands-on", title: "Speakers", status: "notTested", value: "Not run yet", detail: "Open Tests and run this hands-on check. It takes under a minute.", recommendation: null, source: "Your check in TrueSpecyLap" },
    { id: "test-mic", category: "Hands-on", title: "Microphone", status: "notTested", value: "Not run yet", detail: "Open Tests and run this hands-on check. It takes under a minute.", recommendation: null, source: "Your check in TrueSpecyLap" },
    { id: "test-camera", category: "Hands-on", title: "Camera", status: "notTested", value: "Not run yet", detail: "Open Tests and run this hands-on check. It takes under a minute.", recommendation: null, source: "Your check in TrueSpecyLap" },
    { id: "test-usb", category: "Hands-on", title: "USB ports", status: "notTested", value: "Not run yet", detail: "Open Tests and run this hands-on check. It takes under a minute.", recommendation: null, source: "Your check in TrueSpecyLap" },
  ],
  verdict: {
    level: "caution",
    headline: "Some issues: negotiate the price",
    reasons: ["Battery health: 79.6% (47.8 of 60.0 Wh)"],
    partial: true,
  },
};
