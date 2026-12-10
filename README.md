<p align="center">
  <img src="crates/rg_app/icons/linux/resume-generator-256.png" width="128" height="128" alt="Resume Generator icon">
</p>

<h1 align="center">Resume Generator</h1>

<p align="center">
  <b>One resume, a version for every job.</b><br>
  Write your resume once, keep a tailored version for each application,<br>
  and export a PDF that recruiters and screening software both read correctly.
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
  <a href="#features">Features</a>
  &nbsp;&nbsp;
  <a href="#ai-agents">AI agents</a>
  &nbsp;&nbsp;
  <a href="#install">Install</a>
  &nbsp;&nbsp;
  <a href="#build-from-source">Build from source</a>
</p>

<br>

<p align="center">
  <img src="docs/screenshots/editor.png" alt="The editor: the outline and the versions on the left, a product designer's resume in the Editorial theme in the middle, the Design tab with the theme, page size, density, font and accent on the right" width="100%">
  <br>
  <sub>The editor. You type right on the page, with the outline, the versions and the design settings around it.</sub>
</p>

<br>

<table>
  <tr>
    <td width="25%" valign="top">
      <h3>Edit on the page</h3>
      There are no forms. Click any text on the resume and type. Return adds a bullet, Backspace on an empty one removes it.
    </td>
    <td width="25%" valign="top">
      <h3>A version per job</h3>
      Each version picks what to show and has its own title, theme and accent. The text is shared, so a typo is fixed everywhere at once.
    </td>
    <td width="25%" valign="top">
      <h3>PDFs that parse</h3>
      The PDF has one column, real text, embedded fonts, working links and tags. The page you see and the PDF come from the same layout.
    </td>
    <td width="25%" valign="top">
      <h3>Works offline</h3>
      Everything stays on your computer, and you don't need an account. Each resume is a plain JSON file in a folder you choose.
    </td>
  </tr>
</table>

<br>

## Features

The screenshots below are the app itself with the example resumes it ships with. The people and companies in them are made up.

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshots/job.png" alt="The Content tab with a pasted job post for a senior product designer: 7 of 12 keywords are in this version, the five missing ones are listed as chips, and a Fit to the job button sits below" width="100%">
      <br>
      <sub>A job post pasted into the Content tab, matched against the open version.</sub>
      <h3>Tailor it to the job</h3>
      Paste a job post or its link and see which of its keywords your version already covers, which ones you have in another version, and whether your title matches.
      <br><br>
      Fit to the job hides the bullets that don't help for this post, in one step you can undo. Add a missing word only if you really did the thing. If a word doesn't matter, click the cross next to it and the app stops counting it.
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshots/check.png" alt="The Check tab: a score of 92, Ready to send, three passed checks and two hints, one about bullets without numbers and one about skills listed only in Skills" width="100%">
      <br>
      <sub>The screening check of a version, with its score and the two things that could be better.</sub>
      <h3>Check it before you send it</h3>
      Every version gets a score from 0 to 100 and a list of concrete hints, like a missing contact, bullets without numbers, dates out of order or a second page. Open on a hint takes you to the place on the page.
      <br><br>
      Only real errors block the export, like a resume without a name or a broken link. The rest is advice.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshots/parser.png" alt="The What a parser receives dialog showing the resume as plain text in reading order, with a Copy the text button" width="100%">
      <br>
      <sub>What a parser receives, the PDF as plain text in reading order.</sub>
      <h3>See what a parser sees</h3>
      Screening systems read your PDF as plain text. This dialog shows you exactly that text, so you can catch a jumbled line or a date in the wrong place before anyone else does.
      <br><br>
      The same text is handy for application forms and chat assistants, and one click copies it.
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshots/agent.png" alt="A strip saying Claude Code proposed 3 changes, with Reject all, Next change and Accept all; two rewritten bullets are marked on the page and a card under one of them shows the current and the proposed text with the agent's reason" width="100%">
      <br>
      <sub>Claude Code proposed three changes. Each one is marked on the page, with a card that says what changes and why.</sub>
      <h3>AI agents that ask first</h3>
      Claude Code, Cursor, Codex and other MCP clients can read your resumes and suggest edits over a local connection. Suggestions show up where they happen, and you accept or reject each one.
      <br><br>
      The server is off until you turn it on, listens on your computer only, and can also run in read-only mode. <a href="#ai-agents">How to connect one</a>.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshots/design.png" alt="An agent's design change under review: the page is drawn in the proposed Classic theme with a teal accent, a card at the top lists Theme: Editorial to Classic and Accent: Blue to Teal with Current and Proposed buttons, and the Design tab marks the proposed values" width="100%">
      <br>
      <sub>An agent proposes a new look. The page shows it before you decide.</sub>
      <h3>Design changes you can see</h3>
      Agents can change the design of a version too: theme, accent, density, paper, font, fit to one page and the Customize settings. They read a short description of every theme, and can render a page to look at the result.
      <br><br>
      While you review such a change the page is drawn in the proposed design. Switch between Current and Proposed to compare, then accept or reject it.
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshots/import.png" alt="The import review of a pasted CV: on the left the name, headline, contacts, summary, two jobs, education and skills that were found; on the right a preview of the resume it will create" width="100%">
      <br>
      <sub>Importing a pasted CV: what was found, and the resume it becomes.</sub>
      <h3>Bring what you already have</h3>
      Import a PDF, a Word file or plain text, or drop it anywhere in the window. The app reads it on your computer, shows what it found and asks about anything it is unsure of before it creates the resume.
      <br><br>
      Scanned PDFs without a text layer can't be read. In that case the app tells you so and offers to paste the text instead.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshots/themes.png" alt="A Spanish data analyst's resume in the Timeline theme, with the Customize panel open: section headings, bullets, section gap and line height" width="100%">
      <br>
      <sub>The Timeline theme on a Spanish resume, with the Customize panel open.</sub>
      <h3>Thirteen themes</h3>
      Standard, Classic, Minimal, Compact, Graphite, Accent, Timeline, Mono, Editorial, Portfolio, Chips, Ruled and Cards. Every one keeps a single column of content so parsers read it in order.
      <br><br>
      Customize changes headings, bullets, spacing, fonts and colors with the page updating as you go. Save the result to a file to reuse it or share it. Fit to one page tightens the spacing within what the theme allows.
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshots/languages.png" alt="The interface in German, with a German backend engineer's resume open and the check tab showing a score of 92" width="100%">
      <br>
      <sub>The interface in German, on a resume written in German.</sub>
      <h3>Twelve interface languages</h3>
      The interface is available in English, Spanish, Brazilian Portuguese, French, German, Italian, Russian, Ukrainian, Polish, Turkish, Simplified Chinese and Japanese.
      <br><br>
      A resume itself can hold several languages too. Switch the language in the title bar to translate it, and the app lists what is still untranslated. Dates and section titles follow the language of the resume.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshots/library.png" alt="The library with three example resumes and three ways to start: import a file, ask an agent, or a blank resume; the sidebar lists all, recent, archived and trashed resumes" width="100%">
      <br>
      <sub>The library. A new one starts with three example resumes to look around in.</sub>
      <h3>Everything in one library</h3>
      All your resumes are in one place, with search, recent and archived ones. Start from a file, from an agent, or from a blank page.
      <br><br>
      Every change is saved as you type. The version history keeps a state every few minutes while you edit, before exports and before agent edits, for 90 days, so you can always go back.
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshots/outline.png" alt="The outline with Experience expanded: one of its three jobs is hidden in this version and greyed out, and a Talks and mentoring section shows as a bulleted list on the page" width="100%">
      <br>
      <sub>One job hidden in this version, and a section that is a bulleted list.</sub>
      <h3>Small things that add up</h3>
      Hide any section or single entry in one version from the outline and bring it back there. Turn a text section into a bulleted list. Phone numbers are read for the country you pick, which starts from the resume's language. The check counts any profile link, LinkedIn or hh.ru or XING, not one site.
    </td>
  </tr>
</table>

<br>

## Also in the box

<table>
  <tr>
    <td width="33%" valign="top">
      <h4>Editing</h4>
      Bullets behave like a list. Return adds one, Backspace removes an empty one, ⌥↑ and ⌥↓ move it. Pasting several lines makes several bullets. Skills, tools and places get suggestions as you type. Dates are picked from month and year lists, with Present for the current job. Phone numbers are formatted while you type them.
    </td>
    <td width="33%" valign="top">
      <h4>Exports</h4>
      A PDF of any version on A4 or US Letter. A ZIP with every version in every language. The plain text a parser receives. A JSON copy for backups or moving to another computer. File names follow a template you set.
    </td>
    <td width="33%" valign="top">
      <h4>Desktop details</h4>
      A command palette (⌘K), shortcuts shown right next to the commands, undo for everything, automatic backups to a folder of your choice, and a small Fill a form window that copies each field employer forms ask for with one click.
    </td>
  </tr>
</table>

## AI agents

Turn on the agent server in Settings, Agents. The pane shows the exact command for Claude Code, Claude Desktop, Codex, Cursor and OpenCode, plus a JSON snippet for any other MCP client. For Claude Code on macOS it looks like this:

```bash
claude mcp add resume-generator -- "/Applications/Resume Generator.app/Contents/MacOS/resume-generator" mcp
```

An agent can list and read your resumes, search your skills and wording, run the screening check, look at a rendered page, export a PDF, import text and propose changes to the content and the design. It never writes to a resume directly. By default every proposal waits for your review on the page, and accepting it is one undo step. The server listens on `127.0.0.1` only and needs a token that only programs running as you can read.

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

You need [Rust](https://rustup.rs); `rust-toolchain.toml` picks the version. On macOS you also need the Xcode command line tools, on Windows the Visual Studio C++ tools, on Linux the libraries GPUI builds against (listed in `tools/package/linux.sh`).

```bash
git clone https://github.com/nikitekirsha/resume-generator.git
cd resume-generator
cargo run -p rg_app
```

The first build takes a few minutes. Debug builds keep their data in `.devdata/` inside the checkout, away from your real library. Before a commit, run the check from [testing](docs/testing.md):

```bash
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

The app is one Rust binary, `resume-generator`, built on GPUI with GPUI Kit. `resume-generator mcp` is the same binary acting as the stdio bridge agents start. Everything about resumes (the model, layout, PDF, import, the check, the agent server) lives in the domain crates under `crates/`, the windows and screens in `crates/rg_app`. `tools/package/macos.sh` builds `target/package/Resume Generator.app` and a disk image; `linux.sh` and `windows.ps1` build the other packages. More on how it's built is in [architecture](docs/architecture.md), [product](docs/product.md), [core model](docs/core-model.md), [testing](docs/testing.md), [contributing](AGENTS.md).

## License

[MIT](LICENSE).

The bundled resume fonts keep their own license, the SIL Open Font License 1.1. They are Inter, Arimo, Cousine, Gelasio, PT Sans and PT Serif. The license texts sit next to the font files in `crates/rg_fonts/fonts/`.
