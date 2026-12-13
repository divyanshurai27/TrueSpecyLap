# Releasing a new version

Installed copies of TrueSpecyLap check GitHub for a new version when they start. When you publish a release, every user with auto-update on sees **"TrueSpecyLap X.Y.Z is available → Update and restart"**. The portable exe shows the same notice with a **Download** button.

Every update is signed. The app only installs a file signed with the TrueSpecyLap private key, so nobody else can push a fake update.

## One-time setup

1. Create the repository `divyanshurai27/TrueSpecyLap` on GitHub and push this code.
2. Add the signing key as a repository secret: **Settings → Secrets and variables → Actions → New repository secret**
   - Name: `TAURI_SIGNING_PRIVATE_KEY`
   - Value: the full contents of `%USERPROFILE%\.truespecylap\updater.key`
   - The key has no password, so `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` is not needed.
3. **Back up `%USERPROFILE%\.truespecylap\updater.key`** somewhere safe (password manager, encrypted drive). If it is lost, installed copies can never be updated again; users would have to reinstall by hand. Never commit it or share it.

## Each release

1. Set the new version (for example `0.2.0`) in all three files:
   - `package.json` → `"version"`
   - `src-tauri/tauri.conf.json` → `"version"`
   - `src-tauri/Cargo.toml` → `version`
2. Write the notes for this version in `RELEASE_NOTES.md`. The first line is shown in the in-app update banner, so make it a short sentence (not a heading).
3. Commit, then tag and push:
   ```sh
   git commit -am "Release 0.2.0"
   git tag v0.2.0
   git push origin main --tags
   ```
4. GitHub Actions runs the tests and builds a **draft** release with:
   - `TrueSpecyLap-setup.exe` and `TrueSpecyLap-portable.exe`: stable names used by the README download links
   - `TrueSpecyLap_0.2.0_x64-setup.exe`: the versioned installer the updater installs
   - `latest.json` and `.sig`: what the updater reads
5. Open the draft on GitHub, check it, and press **Publish release**. Edit the notes in `RELEASE_NOTES.md`, not on GitHub: the in-app banner reads the copy made at build time.

Users get the update only after step 5. To stop a bad release, delete it or mark it as a pre-release; the updater only reads the latest published release.

## How it works

- `src-tauri/tauri.conf.json` → `plugins.updater`: the public key and the URL of `latest.json` on the latest GitHub release.
- `src/updates.tsx`: checks 3 seconds after start (if auto-update is on), shows the banner, downloads with progress, installs and restarts.
- The update check sends only a normal download request to GitHub. No hardware data or scan results are sent.
