<div align="center">

<img src="src-tauri/icons/128x128.png" width="96" alt="TrueSpecyLap logo" />

# TrueSpecyLap

### Know what you're buying.

A free, open-source health check for Windows laptops.<br />
Run it before you buy a laptop, or right after you get one, and get a clear verdict in plain words, not a wall of numbers.

[![Latest release](https://img.shields.io/github/v/release/divyanshurai27/TrueSpecyLap?label=latest&color=1f5fd1)](https://github.com/divyanshurai27/TrueSpecyLap/releases/latest)
[![Installer downloads](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fdivyanshurai27%2FTrueSpecyLap%2Fbadges%2Finstaller.json)](https://github.com/divyanshurai27/TrueSpecyLap/releases)
[![Portable downloads](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fdivyanshurai27%2FTrueSpecyLap%2Fbadges%2Fportable.json)](https://github.com/divyanshurai27/TrueSpecyLap/releases)
[![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-1f5fd1)](#download)
[![License: MIT](https://img.shields.io/badge/license-MIT-1f5fd1)](LICENSE)
[![CI](https://github.com/divyanshurai27/TrueSpecyLap/actions/workflows/ci.yml/badge.svg)](https://github.com/divyanshurai27/TrueSpecyLap/actions/workflows/ci.yml)

**[⬇️ Download installer](https://github.com/divyanshurai27/TrueSpecyLap/releases/latest/download/TrueSpecyLap-setup.exe)** &nbsp;·&nbsp;
**[⬇️ Download portable](https://github.com/divyanshurai27/TrueSpecyLap/releases/latest/download/TrueSpecyLap-portable.exe)** &nbsp;·&nbsp;
[All releases](https://github.com/divyanshurai27/TrueSpecyLap/releases)

<img src="docs/screenshots/overview.png" width="820" alt="TrueSpecyLap overview: verdict, results and device summary" />

</div>

## Why TrueSpecyLap?

When you buy a laptop, especially a second-hand one, you usually have only the seller's word. Is the graphics card really the one in the listing? How worn is the battery? Is the SSD healthy?

Tools that answer these questions exist, but they show raw numbers that only experts can read. **TrueSpecyLap reads the hardware for you and tells you what it means**, with a simple verdict:

| Verdict | Meaning |
| --- | --- |
| ✅ **Looks healthy** | OK to buy |
| ⚠️ **Some issues** | Negotiate the price, and here is why |
| ❌ **Problems found** | Avoid, or buy only at a big discount |

## What it checks

| | Check | What you learn |
| --- | --- | --- |
| 🔋 | **Battery** | Capacity left compared to new, and charge cycles |
| 🎮 | **Graphics card** | The real GPU and its actual memory (not fooled by Windows' 4 GB reporting limit), driver, power limit (TGP) and temperature |
| 🧠 | **Memory** | Total RAM, dual or single channel, and the speed it really runs at |
| 💾 | **Storage** | Drive health, SSD or HDD |
| ⚙️ | **Processor** | Exact model, cores and threads |
| 🖥️ | **Display** | Resolution and refresh rate |
| 🏷️ | **System** | Laptop model and serial number for a warranty lookup |

### Tests you run

| | Test | What you learn |
| --- | --- | --- |
| ⚙️ | **CPU load** (1 min) | Does the processor keep its speed under full load, or overheat and throttle? |
| 🎮 | **GPU load** (1 min) | How hot the graphics card gets at full load, and whether it holds its clock speed |
| 💾 | **SSD speed** (~15 s) | Real read, write and random-read speeds, judged for that type of drive |
| ✋ | **Hands-on checks** | Dead pixels, every keyboard key, speakers, microphone, camera and USB ports |

### Used or new: different rules

- **Used laptop mode** expects some wear and looks for real problems.
- **New laptop mode** expects near-perfect results. For example, a "new" laptop whose battery already shows many charge cycles gets a warning that it may have been used or returned.

<div align="center">
<img src="docs/screenshots/checks-dark.png" width="820" alt="TrueSpecyLap health checks in dark mode" />
<br /><sub>Every check explains itself, in light or dark mode.</sub>
</div>

## Download

| | For | Download |
| --- | --- | --- |
| 💻 | **Your own laptop.** Installs in seconds without admin rights and updates itself. | **[TrueSpecyLap-setup.exe](https://github.com/divyanshurai27/TrueSpecyLap/releases/latest/download/TrueSpecyLap-setup.exe)** |
| 🔍 | **A laptop you're about to buy.** One file: copy it onto the laptop and run it. Nothing is installed. | **[TrueSpecyLap-portable.exe](https://github.com/divyanshurai27/TrueSpecyLap/releases/latest/download/TrueSpecyLap-portable.exe)** |

Works on Windows 10 and 11.

> **"Windows protected your PC"?** Windows shows this for new apps that aren't widely downloaded yet. Click **More info → Run anyway**. All the source code is in this repository.

## Safe and private

TrueSpecyLap is built so that running it can't harm the laptop or its owner's data. That matters when you run it on someone else's laptop.

- 🔒 **Read-only.** The scan only reads information. It changes nothing.
- 📵 **Nothing uploaded.** Scan results never leave the laptop. The only network request is the update check, which you can turn off.
- 🧰 **No drivers, no admin rights, no overclocking.** Nothing is installed deep in Windows.
- 🧯 **Short, guarded tests.** Load tests last a minute, need the charger, and stop by themselves on high temperature, low battery or an unplugged charger.
- 🎙️ **Camera and microphone stay private.** They run only while their check is open. Nothing is recorded or saved.
- 🧹 **Leaves nothing behind.** No services, startup entries or registry changes.

## Roadmap

- [x] Hardware scan: battery, GPU, memory, storage, CPU, display
- [x] Used and New modes with a clear verdict
- [x] PDF report, light and dark mode
- [x] Signed auto-updates
- [x] **CPU and GPU load tests**: catch overheating and throttling
- [x] **SSD speed test**
- [x] **Hands-on tests**: dead pixels, every keyboard key, speakers, mic, camera, USB ports
- [ ] **Battery drain test**: how long the battery really lasts
- [ ] **Gamer checks**: is the game running on the right GPU? Is your 144 Hz screen really set to 144 Hz?
- [ ] **Health history**: track battery and SSD wear month by month
- [ ] **Resale certificate**: a shareable health report with a QR code when you sell your laptop
- [ ] **Compare with similar laptops**: is yours performing as it should?

Have an idea? [Open an issue](https://github.com/divyanshurai27/TrueSpecyLap/issues).

## FAQ

**Can it harm my laptop?** No. The scan only reads hardware information. The load tests work the laptop about as hard as a game or a video export, for one minute, and stop by themselves if it gets too hot. The SSD test writes a single 1 GB temporary file that Windows deletes afterwards.

**Why does my laptop say "Not supported" for some checks?** Some laptops don't share every detail with Windows (for example, battery cycle counts). TrueSpecyLap never counts missing data against a laptop.

**Is it really free?** Yes. Free and open source under the MIT license.

## For developers

Built with [Tauri](https://tauri.app) (Rust) and React + TypeScript. The app is about 9 MB.

```sh
npm install
npm run tauri dev            # run the app
cd src-tauri && cargo test   # rule tests against real scan data
npm run tauri build          # installer and portable exe in src-tauri/target/release
```

- `src-tauri/scripts/collect.ps1` reads raw facts (WMI, registry, `powercfg`, `nvidia-smi`). Each section fails independently.
- `src-tauri/src/evaluate.rs` turns facts into checks and a verdict. Rules are unit-tested against real scan output in `src-tauri/fixtures/`.
- `src/` is the React UI. Run `npm run dev` to design it in a browser with sample data.
- Releases and auto-update: see [RELEASING.md](RELEASING.md).

**Contributions are welcome**, especially scan output from laptops we haven't tested yet. Remove your serial number first.

## License

[MIT](LICENSE) © TrueSpecyLap contributors
