# TrueSpecyLap

Open-source laptop health check for Windows 10 and 11. Run it on a laptop you are about to buy (or just bought) and get a plain-language verdict in minutes.

- **Tiny and portable:** a single `.exe`, no install.
- **Plain language:** every result says what it means and what to do.
- **Honest:** Pass, Warning, Fail, Not supported and Not tested are separate. TrueSpecyLap never fails a laptop because data is missing.
- **Local and private:** scan results never leave the laptop. The only network request is the update check to GitHub, which you can turn off.
- **Auto-update:** the installed version updates itself from signed GitHub releases (see [RELEASING.md](RELEASING.md)).

## Download

- **Installer** (`TrueSpecyLap_x.y.z_x64-setup.exe`): for your own laptop. No admin rights needed; keeps itself up to date.
- **Portable** (`TrueSpecyLap_x.y.z_portable.exe`): a single file to run on a laptop you are checking before you buy it. Nothing is installed.

> Status: early development (v0.1 in progress). The hardware scan works; load tests and manual checks are next.

## What v0.1 checks

| Area | Check |
| --- | --- |
| System | Maker, model, serial (for warranty lookup), Windows install date |
| CPU | Model, cores and threads |
| GPU | Dedicated GPU present, real VRAM (not the 4 GB WMI cap), driver, power limit (TGP), idle temperature |
| Memory | Size, dual or single channel, running vs rated speed |
| Storage | Drive health, SSD or HDD |
| Battery | Health (current vs design capacity), charge cycles |
| Display | Resolution and refresh rate |
| Power | Charger connected |

Thresholds differ for **Used** laptops (wear is expected) and **New** laptops (should be close to perfect; more than 20 battery cycles is a warning).

## Safety promise

TrueSpecyLap is designed so that running it cannot harm the laptop or its owner's data.

1. **Read-only by default.** The scan only reads information. Nothing changes without explicit consent.
2. **No drivers, no firmware, no overclocking.** TrueSpecyLap installs no kernel drivers and never touches firmware or clock settings.
3. **Short, guarded load tests** (coming next): at most a few minutes, stopped automatically on high temperature, a collapsing clock speed, low battery or an unplugged charger.
4. **Small disk tests** (coming next): a temporary file of at most 1 GB, deleted afterwards, and skipped when free space is low.
5. **Clean exit.** No services, startup entries or registry changes; temporary files are removed.
6. **Private.** User files are never read, and no scan data leaves the laptop.

## Development

Requirements: Node.js 20+, Rust (stable), and Visual Studio C++ Build Tools. Windows 10/11 with WebView2.

```sh
npm install
npm run tauri dev      # run the app
cd src-tauri && cargo test   # rule tests against real scan data
npm run tauri build    # installer in src-tauri/target/release/bundle/nsis, portable exe in src-tauri/target/release/truespecylap.exe
```

### How it works

- `src-tauri/scripts/collect.ps1` reads raw facts (WMI, registry, `powercfg`, `nvidia-smi`) and prints JSON. Each section fails independently.
- `src-tauri/src/evaluate.rs` turns facts into checks and a verdict. Rules are unit-tested against real scan output in `src-tauri/fixtures/`.
- `src/` is the React + TypeScript UI.

Contributions are welcome, especially scan output from laptops we have not tested yet (remove your serial number first).

## License

[MIT](LICENSE)
