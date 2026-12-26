# Development and CI

## Local prerequisites

A complete local Tauri development environment on Windows normally requires Node.js 24, Rust stable, Microsoft C++ Build Tools, and WebView2. Contributors do not need a local Rust installation merely to obtain a Windows build; GitHub Actions supplies cloud runners.

## App icons

The original artwork lives in `branding/orin-icon.png` (PNG source) and `branding/orin-icon.svg` (editable vector source). The PNG is used for generation because it is already square and transparent; the SVG was exported on an A4 page and is not a square app-icon canvas.

After installing npm dependencies, generate the platform icon set with:

```sh
npm run icons
```

This writes the Windows ICO and the configured PNG sizes into `src-tauri/icons`. The build workflows run this step automatically before Rust checks and packaging. If the source artwork changes, rerun the command to refresh the generated files.

## Cloud build paths

- Pull request CI checks frontend types/build, Rust formatting/tests/lints, and the native Windows desktop bundle.
- Run **Manual Windows Build** from the Actions tab to produce a downloadable installer artifact.
- Publishing a GitHub Release triggers a Windows installer build and attaches the NSIS installer.

## Important distinction

A successful frontend build does not prove that the native Windows app works. The Windows job validates Tauri/Rust integration. A downloaded installer still needs to be exercised on a real Windows machine.

## Dependency locking

The first successful Cargo run generates `src-tauri/Cargo.lock`; commit it so future builds resolve the same Rust dependency graph. The first successful npm install generates `package-lock.json`; commit it and switch workflows from `npm install` to `npm ci`.
