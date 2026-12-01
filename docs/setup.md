# Development Setup

This guide covers setting up the development environment for nexora-spotlight, including Rust toolchain installation, dependencies, and available commands.

## Prerequisites

- **Windows 11** (build 22000 or newer), 64-bit
- **Administrator access** (for installing Visual Studio Build Tools)
- **Inno Setup 6** (optional, for building installer)

## 1. Install Rust Toolchain

nexora-spotlight uses Rust with the MSVC toolchain for Windows development.

### Install Rust

1. Download and run [rustup](https://rustup.rs) installer
2. During installation, select the **MSVC toolchain** for stable builds:
   ```powershell
   rustup default stable-x86_64-pc-windows-msvc
   ```
3. The project uses a pinned Rust version in `rust-toolchain.toml` (currently 1.100.1). The correct version will be used automatically when building.
4. Verify installation:
   ```powershell
   rustc --version
   cargo --version
   ```

### Install Visual Studio Build Tools

Required for linking with Windows libraries:

1. Download [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/#build-tools-for-visual-studio-2022)
2. Run the installer and select **Desktop development with C++** workload
3. This includes:
   - MSVC linker (`link.exe`)
   - Windows 11 SDK
   - C++ build tools

> **Troubleshooting**: If you encounter "link.exe not found" errors, ensure the C++ workload is installed, or configure Cargo to use `rust-lld` by creating a local `.cargo/config.toml`.

### Install Git

Required for cloning the repository:

1. Download [Git for Windows](https://git-scm.com/download/win)
2. Install with default settings
3. Verify:
   ```powershell
   git --version
   ```

## 2. Clone the Repository

```powershell
git clone <repository-url>
cd nexora-spotlight
```

## 3. Build the Project

### Debug Build

For development with debugging symbols:

```powershell
cargo build
```

The binary will be in `target\debug\`:

- `nexora-spotlight.exe` - Main application

### Release Build

For optimized production builds:

```powershell
cargo build --release
```

The binary will be in `target\release\`:

- `nexora-spotlight.exe` - Main application (stripped, optimized)

### Run the Application

After building:

```powershell
# Debug build
.\target\debug\nexora-spotlight.exe

# Release build
.\target\release\nexora-spotlight.exe
```

> **Note**: The `fonts` folder (`assets\fonts`) must sit next to the executable for the application to work correctly.

### Icon Pack

The icon pack (`assets/icons`, ~35 MB of PNG) is **not built into the exe**. The installer copies it to `%APPDATA%\nexora\icons`; a portable or `cargo run` build copies it there on first start from an `icons` folder next to the exe or the repository's `assets\icons` (set `SPOTLIGHT_ICONS_SRC` to use another folder).

Only the icons that are shown get decoded, and decoded icons are kept for the whole session.

## 4. Available Commands

### Cargo Commands

#### Build Commands

```powershell
# Build all workspace crates (debug)
cargo build

# Build with optimizations (release)
cargo build --release

# Build specific crate
cargo build -p app
cargo build -p spotlight-core
cargo build -p spotlight-platform
cargo build -p spotlight-ui
```

#### Check & Lint

```powershell
# Check for compilation errors without building
cargo check

# Check specific crate
cargo check -p app

# Run Clippy linter
cargo clippy

# Run Clippy with all targets
cargo clippy --all-targets
```

#### Testing

```powershell
# Run all tests
cargo test --workspace

# Run tests for specific crate
cargo test -p spotlight-core

# Run tests with output
cargo test -- --nocapture

# Run tests in release mode
cargo test --release
```

#### Documentation

```powershell
# Generate and open documentation
cargo doc --open

# Generate documentation for all crates
cargo doc --workspace --open
```

#### Clean

```powershell
# Clean build artifacts
cargo clean

# Clean specific crate
cargo clean -p app
```

### Code Formatting

Rust code is formatted using `rustfmt` (part of the Rust toolchain):

```powershell
cargo fmt
cargo fmt --check
```

### Application CLI Flags

The `nexora-spotlight.exe` supports several command-line flags:

```powershell
# Start (or do nothing if already running)
.\target\release\nexora-spotlight.exe

# Toggle - open or close the search panel in the running instance
.\target\release\nexora-spotlight.exe --toggle

# Mode - toggle a specific mode
.\target\release\nexora-spotlight.exe --mode <name>
# Modes: search | apps | files | actions | clipboard

# Reload - re-read settings.cfg in the running instance
.\target\release\nexora-spotlight.exe --reload

# Quit - close the running instance
.\target\release\nexora-spotlight.exe --quit

# Parent - exit when the specified process ends
.\target\release\nexora-spotlight.exe --parent <pid>
```

### Isolated Test Instance

Run nexora-spotlight with a temporary config directory for safe testing:

```powershell
$env:SPOTLIGHT_CONFIG_DIR = "$PWD\target\cfg-test"
.\target\release\nexora-spotlight.exe
```

This creates a temporary config in `target\cfg-test` instead of `%APPDATA%\nexora`.

## 5. Build Installer

To create the Windows installer and portable zip:

### Install Inno Setup

```powershell
winget install JRSoftware.InnoSetup
```

Or download from [Inno Setup website](https://jrsoftware.org/isinfo.php).

### Build Release

```powershell
# From the project root
powershell -File installer\build-installer.ps1 -Version 0.1.0
```

This script:

1. Builds nexora-spotlight in release mode
2. Strips local paths and user names from binaries
3. Verifies no sensitive data remains in the binaries
4. Creates the installer: `dist\nexora-spotlight-Setup-0.1.0.exe`
5. Creates the portable zip: `dist\nexora-spotlight-0.1.0-win-x64.zip`

### Build Without Rebuilding

If you already have the binaries built:

```powershell
powershell -File installer\build-installer.ps1 -Version 0.1.0 -NoBuild
```

## 6. Project Structure

```
nexora-spotlight/
├── crates/
│   ├── app/          # Main application (nexora-spotlight.exe)
│   ├── core/         # spotlight-core: modes, actions, ranking, categories, IPC format, settings (no OS code)
│   ├── platform/     # spotlight-platform: Win32 services (apps index, file search, icons, text, clipboard, launch)
│   └── ui/           # spotlight-ui: Windows.UI.Composition host, glass panel, drawing surface
├── assets/
│   ├── fonts/        # Bundled Inter font files
│   ├── icons/        # Icon pack (~35 MB of PNG, not built into exe)
│   └── screenshots/  # Documentation images
├── docs/
│   ├── architecture.md
│   ├── setup.md
│   ├── decisions/    # Architecture decision records
│   └── qa/           # Quality assurance documentation
├── installer/
│   ├── nexora-spotlight.iss  # Inno Setup installer script
│   └── build-installer.ps1  # Build script
├── Cargo.toml        # Workspace configuration
├── rust-toolchain.toml  # Pinned Rust version
└── README.md         # User documentation
```

## 7. Development Workflow

### Typical Development Cycle

```powershell
# 1. Pull latest changes
git pull

# 2. Build in debug mode (faster compilation)
cargo build

# 3. Run the application
.\target\debug\nexora-spotlight.exe

# 4. Make changes, rebuild
cargo build

# 5. Run tests
cargo test --workspace

# 6. Format code
cargo fmt

# 7. Check with Clippy
cargo clippy --all-targets

# 8. Build release version when ready
cargo build --release
```

### Fast Development Build

For faster iteration, use the `fast` profile (less optimization, faster compilation):

```powershell
cargo build --profile fast
```

This uses the configuration from `Cargo.toml`:

```toml
[profile.fast]
inherits = "release"
lto = false
codegen-units = 16
```

## 8. Troubleshooting

### "link.exe not found"

**Solution**: Install Visual Studio Build Tools with the C++ workload, or configure Cargo to use rust-lld:

Create `.cargo/config.toml`:

```toml
[target.x86_64-pc-windows-msvc]
linker = "rust-lld"
ar = "llvm-ar"
```

### Font Issues

If text appears garbled or fonts are missing:

1. Ensure `assets/fonts/` directory exists next to `nexora-spotlight.exe`
2. The installer and portable zip include the fonts folder automatically
3. When running from source, copy `assets/fonts` to the same directory as the executable

### Build Errors After Updates

```powershell
# Clean and rebuild
cargo clean
cargo build --release
```

### Rustup Update Issues

```powershell
# Update Rust toolchain
rustup update stable

# Update cargo
rustup self update
```

## 9. Additional Resources

- [Rust Book](https://doc.rust-lang.org/book/) - Learn Rust
- [windows-rs Documentation](https://microsoft.github.io/windows-docs-rs/) - Windows API bindings
- [Windows.UI.Composition](https://docs.microsoft.com/en-us/uwp/api/windows.ui.composition) - Visual layer API
- [Inno Setup Documentation](https://jrsoftware.org/ishelp/) - Installer configuration

## 10. Contributing

Before contributing:

1. Format code with `cargo fmt`
2. Run `cargo clippy --all-targets` and fix warnings
3. Run `cargo test --workspace` to ensure tests pass
4. Test with isolated config directory to avoid messing up your real settings:
   ```powershell
   $env:SPOTLIGHT_CONFIG_DIR = "$PWD\target\cfg-test"
   .\target\release\nexora-spotlight.exe
   ```

See `README.md` for more information about the project.
