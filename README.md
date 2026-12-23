<p align="center">
  <img src="crates/rg_app/icons/linux/resume-generator-256.png" width="128" height="128" alt="Resume Generator icon">
</p>

<h1 align="center">Resume Generator</h1>

<p align="center">
  <b>A desktop resume builder you can hand to your AI agent.</b><br>
  Write your resume once and keep a version for every job.<br>
  Claude Code, Codex or Cursor does the tailoring, you approve each change on the page.
</p>

<p align="center">
  <a href="https://github.com/nikitekirsha/resume-generator/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/nikitekirsha/resume-generator?style=flat-square&label=release&color=6d5dfc"></a>
  <img alt="macOS, Windows, Linux" src="https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-desktop-3a3a3a?style=flat-square">
  <img alt="Written in Rust" src="https://img.shields.io/badge/Rust-native-b7410e?style=flat-square">
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-3a3a3a?style=flat-square"></a>
</p>

<p align="center">
  <a href="https://github.com/nikitekirsha/resume-generator/releases/latest"><b>Download</b></a>
  &nbsp;&nbsp;
  <a href="#ai-agents">AI agents</a>
  &nbsp;&nbsp;
  <a href="#features">Features</a>
  &nbsp;&nbsp;
  <a href="#install">Install</a>
  &nbsp;&nbsp;
  <a href="#build-from-source">Build from source</a>
</p>

<br>

<p align="center">
  <img src="docs/screenshots/editor.png" alt="The editor: the outline and the versions on the left, a product designer's resume in the Editorial theme in the middle, the Design tab with the theme, page size, density, font and accent on the right" width="100%">
</p>

<br>

<table>
  <tr>
    <td width="25%" valign="top">
      <h3>Agents do the work</h3>
      Any MCP client can read your resumes and propose edits. Nothing changes until you accept it.
    </td>
    <td width="25%" valign="top">
      <h3>A version per job</h3>
      Each version picks what to show and how it looks. The text is shared, so a typo is fixed everywhere at once.
    </td>
    <td width="25%" valign="top">
      <h3>PDFs that parse</h3>
      One column, real text, embedded fonts, working links. Screening software reads it in the right order.
    </td>
    <td width="25%" valign="top">
      <h3>A real desktop app</h3>
      One native binary for macOS, Windows and Linux. Works offline, no account, your resumes are plain JSON files.
    </td>
  </tr>
</table>

<br>

## AI agents

Turn on the agent server in Settings, Agents, and copy the command for your client. For Claude Code on macOS:

```bash
claude mcp add resume-generator -- "/Applications/Resume Generator.app/Contents/MacOS/resume-generator" mcp
```

Then ask for what you need: "tailor my resume to this job post", "translate it to German", "make it fit one page".

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshots/agent.png" alt="A strip saying Claude Code proposed 3 changes, with Reject all, Next change and Accept all; two rewritten bullets are marked on the page and a card under one of them shows the current and the proposed text with the agent's reason" width="100%">
      <h3>You review every change</h3>
      The agent proposes, you decide. Each change is marked on the page with a card that shows the old text, the new text and the reason. Accept or reject them one by one, and undo takes it all back.
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshots/design.png" alt="An agent's design change under review: the page is drawn in the proposed Classic theme with a teal accent, a card at the top lists Theme: Editorial to Classic and Accent: Blue to Teal with Current and Proposed buttons, and the Design tab marks the proposed values" width="100%">
      <h3>It can restyle the resume too</h3>
      Theme, accent, font, density, paper size and everything Customize theme has. The page is drawn in the proposed design while you review it, so you compare before and after and then decide.
    </td>
  </tr>
</table>

- Works with Claude Code, Claude Desktop, Codex, Cursor, OpenCode and any other MCP client.
- An agent can read and search your resumes, run the screening check, look at a rendered page, export a PDF, import text and propose changes: texts, versions, languages, what each version or language shows, and the design.
- The server is off until you turn it on, listens on `127.0.0.1` only and can run read-only.

## Features

The screenshots show the app with the example resumes it ships with. The people and companies in them are made up.

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshots/job.png" alt="The Content tab with a pasted job post for a senior product designer: 7 of 12 keywords are in this version, the five missing ones are listed as chips, and a Fit to the job button sits below" width="100%">
      <h3>Tailor it to the job</h3>
      Paste a job post and see which of its keywords your version covers. Fit to the job hides the bullets that do not help for this post, in one step you can undo.
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshots/check.png" alt="The Check tab: a score of 92, Ready to send, three passed checks and two hints, one about bullets without numbers and one about skills listed only in Skills" width="100%">
      <h3>Check it before you send it</h3>
      Every version gets a score from 0 to 100 and a list of concrete hints. Open on a hint takes you to the place on the page. Only real errors block the export.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshots/parser.png" alt="The What a parser receives dialog showing the resume as plain text in reading order, with a Copy the text button" width="100%">
      <h3>See what a parser sees</h3>
      Screening systems read your PDF as plain text. This dialog shows exactly that text, so you catch a jumbled line before a recruiter does.
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshots/import.png" alt="The import review of a pasted CV: on the left the name, headline, contacts, summary, two jobs, education and skills that were found; on the right a preview of the resume it will create" width="100%">
      <h3>Bring what you already have</h3>
      Import a PDF, a Word file or plain text. The app reads it on your computer, shows what it found and asks about anything it is unsure of.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshots/themes.png" alt="A Spanish data analyst's resume in the Timeline theme, with the Customize panel open: section headings, bullets, section gap and line height" width="100%">
      <h3>Thirteen themes</h3>
      All of them keep a single column so parsers read them in order. Customize changes the header and how the contacts are arranged, headings, entries, sizes and spacing, a kind of section can look its own way, and you can add a photo if your country expects one.
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshots/languages.png" alt="The interface in German, with a German backend engineer's resume open and the check tab showing a score of 92" width="100%">
      <h3>Twelve interface languages</h3>
      A resume can hold several languages too. Switch the language in the title bar and the app lists what is still untranslated. A language can leave out a contact or a section the others show.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshots/library.png" alt="The library with three example resumes and three ways to start: import a file, ask an agent, or a blank resume; the sidebar lists all, recent, archived and trashed resumes" width="100%">
      <h3>Everything in one library</h3>
      All your resumes in one place with search. Changes save as you type and the history keeps earlier states for 90 days.
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshots/outline.png" alt="The outline with Experience expanded: one of its three jobs is hidden in this version and greyed out, and a Talks and mentoring section shows as a bulleted list on the page" width="100%">
      <h3>Edit on the page</h3>
      There are no forms. Click any text on the resume and type. Hide a section or a single job in one version from the outline.
    </td>
  </tr>
</table>

Also there: a command palette (⌘K), undo for everything, automatic backups, a ZIP with every version in every language, and a Fill a form window that copies each field employer forms ask for.

## Install

Download the file for your system from the [latest release](https://github.com/nikitekirsha/resume-generator/releases/latest).

| System | File |
|---|---|
| macOS 12 or later, Apple silicon and Intel | `Resume-Generator-<version>-macos.dmg` |
| Windows 10 or later | `Resume-Generator-<version>-windows-setup.exe`, or the portable `.zip` |
| Linux x86_64 | `Resume-Generator-<version>-linux-x86_64.AppImage` |

- **macOS:** open the disk image and drag the app to Applications. If macOS says it can't check the app for malicious software, right-click the app, choose Open and confirm once.
- **Windows:** the installer doesn't need administrator rights. If SmartScreen stops it, choose More info, then Run anyway.
- **Linux:** make the file executable with `chmod +x Resume-Generator-*.AppImage` and run it.

The app checks for updates once a day. A new version is downloaded and verified in the background and installed when you choose Restart to update.

## Build from source

You need [Rust](https://rustup.rs). On macOS you also need the Xcode command line tools, on Windows the Visual Studio C++ tools, on Linux the libraries listed in `tools/package/linux.sh`.

```bash
git clone https://github.com/nikitekirsha/resume-generator.git
cd resume-generator
cargo run -p rg_app
```

The app is one Rust binary built on GPUI. Debug builds keep their data in `.devdata/` inside the checkout, away from your real library. How it is built: [architecture](docs/architecture.md), [product](docs/product.md), [core model](docs/core-model.md), [testing](docs/testing.md), [contributing](AGENTS.md).

## License

[MIT](LICENSE).

The bundled resume fonts keep their own license, the SIL Open Font License 1.1. They are Inter, Arimo, Cousine, Gelasio, PT Sans and PT Serif. The license texts sit next to the font files in `crates/rg_fonts/fonts/`.
