<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="assets/banner-light.png">
    <img alt="Simona Loader" src="assets/banner-dark.png" height="72">
  </picture>

  <p>Desktop client for authenticating against a Simona Server instance, launching distributed products, inspecting script links, and applying signed self-updates.</p>
</div>

## Overview

- **Native `simona-ui` interface**: built on `simona-ui` (`winit` + `glium` + `imgui 0.12.0`) with GPU-rasterized SVG icons, dynamic metric-driven layout, customizable accent colours, and animated toast notifications.
- **Zero-hardcode server contract**: roles, catalogs, script hubs, and user profile portal links (`/u/<nick>/<token>`) are fetched dynamically from the server via `loader-api`.
- **Secure session storage**: Remember-me tokens use the OS credential store (`keyring`) with automatic token rotation and zero local secret files.
- **Verified self-updater**: checks for newer semver releases on startup, streams binaries with SHA-256 verification, and performs atomic executable replacement on Linux and Windows.
- **Process hardening**: inherits `loader-protection` runtime anti-debug, memory zeroization, and private `0700` temporary workspaces.

## Configuration

Copy `loader.toml.example` to `loader.toml` (gitignored) or pass `SIMONA_SERVER_URL` at build time:

```sh
SIMONA_SERVER_URL=https://api.example.com ./build.sh
```

At runtime, override the server origin with `LOADER_URL=https://api.example.com`.

## Build & Test

```sh
# Run client unit and headless UI render tests
cd tests/client && cargo test

# Build release binaries for Linux and Windows into build/
./build.sh
```
