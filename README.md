# Resume Generator

**One resume, a version for every job.**

A desktop app for writing your resume once, keeping a tailored version for each application and
each language, and exporting a PDF that both recruiters and screening software read correctly.
Everything stays on your computer: no account, no cloud.

![The editor](docs/screenshots/editor.jpg)

## What it does

- **Edit on the page.** No forms. Click any text on the resume and type. Bullets behave like a
  list: Return adds one, Backspace on an empty one removes it, ⌥↑ and ⌥↓ move it.
- **Versions.** A version picks which sections and entries to show and has its own title, theme
  and accent. The text is shared, so fixing a typo fixes it everywhere. A version can still
  rewrite a line for itself.
- **Languages.** Keep the same resume in English, German, Spanish and more. Missing translations
  are listed, and dates and section titles follow the language.
- **Target a job.** Paste a job post to see which keywords your version covers. "Fit to the job"
  hides the bullets that don't help, in one undoable step.
- **Screening check.** A score with concrete hints: missing contacts, bullets without numbers,
  date problems, more than one page. "View as a parser sees it" shows the plain text a screening
  system gets.
- **PDFs that parse.** One column, real text, embedded fonts, working links, tagged PDF. The page
  on screen and the PDF come from the same layout, so they match exactly.
- **Import.** Bring a PDF, a DOCX, pasted text or your LinkedIn data export. The app reads it,
  asks about anything it is unsure of, and builds the resume.
- **AI agents, on your terms.** Claude Code, Cursor, Codex and other MCP clients can read your
  resumes and propose edits through a local connection. You review every change on the page
  before it is applied. Off by default.
- **Fill a form.** A small window with every field employer forms ask for. Click to copy.
- **13 themes**, a Customize panel, US Letter or A4, and "Fit to one page".
- **Autosave and history.** Every change is saved at once. Snapshots before exports and agent
  edits are kept for 90 days.

![Tailoring a version to a job post](docs/screenshots/job.jpg)

![The screening check](docs/screenshots/check.jpg)

![The library](docs/screenshots/library.jpg)

## Install

Download the package for your system from the
[latest release](https://github.com/nikitekirsha/resume-generator-desktop/releases/latest).

| System | File |
|---|---|
| macOS 12+ (Apple silicon and Intel) | `Resume-Generator-<version>-macos.dmg` |
| Windows 10+ | `Resume-Generator-<version>-windows-setup.exe`, or the portable `.zip` |
| Linux x86_64 | `Resume-Generator-<version>-linux-x86_64.AppImage` |

- **macOS:** open the disk image and drag the app to Applications. If macOS says it can't check
  the app for malicious software, right-click it, choose Open, and confirm once.
- **Windows:** the installer needs no administrator rights. If SmartScreen stops it, choose
  More info, then Run anyway.
- **Linux:** make the file executable (`chmod +x Resume-Generator-*.AppImage`) and run it.

The app checks for updates once a day. A new version is downloaded, verified and installed when
you choose Restart to update.

A new library starts with three example resumes, so you can look around before writing your own.

## Connect an AI agent

Turn on the agent server in Settings → Agents. The pane shows the exact command for your client,
for example for Claude Code on macOS:

```bash
claude mcp add resume-generator -- "/Applications/Resume Generator.app/Contents/MacOS/resume-generator" mcp
```

The server listens on `127.0.0.1` only and needs a token that only programs running as you can
read. Agents can list and read resumes, run the check, export PDFs and propose changes. In the
default mode every proposal waits for your review.

## Build from source

You need [Flutter](https://docs.flutter.dev/get-started/install) (stable) with desktop support
for your system and [Rust](https://rustup.rs). On macOS also Xcode, on Windows the Visual Studio
C++ tools, on Linux Flutter's Linux packages.

```bash
git clone https://github.com/nikitekirsha/resume-generator-desktop.git
```

```bash
cd resume-generator-desktop/apps/desktop && flutter run -d macos
```

Use `-d windows` or `-d linux` on those systems. The first build compiles the Rust core, which
takes a few minutes. Debug builds keep their data in `.devdata/` inside the checkout.

Packaging, signing and releases are described in [apps/desktop/README.md](apps/desktop/README.md).
How the code is organized: [architecture](docs/architecture.md), [product](docs/product.md),
[core model](docs/core-model.md), [testing](docs/testing.md), [contributing](AGENTS.md).

## License

[MIT](LICENSE).

Bundled fonts keep their own licenses, the SIL Open Font License 1.1: Inter, JetBrains Mono,
Arimo, Cousine, Gelasio, PT Sans and PT Serif. The license texts are next to the font files in
`core/crates/rg_fonts/fonts/` and `packages/rg_ui/fonts/`.
