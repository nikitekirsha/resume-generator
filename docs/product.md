# Product

Resume Generator is a desktop application for writing a resume once, keeping a version of it for
every job and language, and exporting a PDF that people and screening software both read correctly.
All data stays on the user's computer.

Platforms: macOS, Windows, Linux. Interface: dark theme only. Shortcuts are written as on macOS;
elsewhere ⌘ is Ctrl.

## Product model

- **Resume**: one person's facts. Header (name, headline, an optional photo), contacts, sections (summary,
  experience, education, skills, languages, projects and others). Sections hold entries with
  dates, place, description, bullets and keywords. Any text can exist in several languages.
- **Version**: a view of the resume for one job. It selects which sections and entries are
  included and has its own title, theme and accent. Text is shared between versions; a version can
  override a text for itself ("own text"). Hiding something in a version never deletes it.
  Content added while a version is open is included in that version only; other versions stay as
  they were.
- **Language**: a translation of the same resume. The title bar chip switches the editing
  language. Untranslated texts are listed in a banner and in the check. A language can leave a
  contact, a section, an entry, a bullet or a skill group out, whatever the version: a phone
  number for one country, a profile nobody reads in another. Two contacts of a kind, each
  shown in its own language, give each language its own.
- **History**: states kept on their own while a resume is edited (after every 10 minutes of
  editing and when the editor closes it, only when it changed since the state kept last), before
  exports from the editor and the library, agent edits and restores, and on request (⌘S, also
  with the history open). Retention 90 days.
- **Storage**: each resume is one JSON file with localized text; versions are stored as filters and
  overrides over shared content.

## Exports

- PDF of a version (A4 or US Letter), single column, selectable text, working links, tagged.
- Text in a script the bundled fonts lack (Japanese, Chinese, Korean, Arabic, Hindi and others)
  is set in a font installed on the computer that has it, on the page and in the PDF alike, and
  that font is embedded too. Emoji, and characters no installed font has, cannot go into the PDF:
  the page shows them as boxes and the check lists them as an error.
- A resume in a language written right to left (Arabic, Hebrew, Persian, Urdu and others) is laid
  out from the right: paragraphs start at the right margin, bullets hang at the right, the dates
  of an entry stand at the left of its title, and section headings, their rules, bars and chips
  are mirrored. Contacts and the items of a row keep their order from left to right, each in its
  own direction, so phone numbers and addresses read as written. Not mirrored: the timeline and
  the cards. Editing on the page places the caret as in left-to-right text. Text extractors that
  go by the position of words (`pdftotext -raw`) read right-to-left words in the order they stand
  on the page; tagged-PDF readers and `pdftotext -layout` read them in order.
- ZIP with every version in every language of the resume (File menu, command palette).
- Plain text in reading order ("What a parser receives").
- JSON copy for moving or backup. It is complete on its own: the photo travels inside it.

## Features

### Photo
- A resume can have a portrait. It is set in the Photo group at the end of the Design tab ("Add
  photo" opens the system's file dialog; with a photo there the group shows it with "Replace
  photo", "Remove photo" and the switch "Show in this version"), with the commands "Choose a
  photo" and "Remove photo" of the palette, or by dropping a picture on the page. A click on
  the photo on the page opens a popover under it, like the pickers of the page, with "Show in
  this version", "Replace photo" and "Remove photo"; the screening hint about the photo opens
  the Photo group.
- A JPEG, PNG or WebP picture is turned upright by its camera orientation, cropped to its
  centered square, scaled down to at most 600 pixels, laid on white where it is transparent and
  stored as a JPEG without metadata. HEIC pictures, files over 40 MB and pictures of more than 80
  megapixels are refused with a message that says what to do.
- Each version shows or hides the photo on its own; choosing a photo shows it in the open
  version. Adding, replacing, removing, showing and hiding are one undo step each.
- The header keeps a square for it: at the end of a left-aligned header (its start in a language
  written right to left), above the name of a centered one, inside the tinted block of a block
  header. Size and corner radius come from the theme; the header is never shorter than the photo.
  The PDF tags it as a figure named after the person; text extractors read the same text as
  without it. The check counts a shown photo as a hint, since many screening systems ignore it.
- A photo whose file is gone or damaged is left out everywhere, as if the resume had none; the
  Photo group says so and offers to choose the picture again.
- The page in the editor and the preview of a saved state in the version history show the photo
  each of them has.

### Editing on the page
- Content is edited in place on the sheet; there are no content forms. The outline on the left
  jumps to, reorders (by dragging) and hides sections; a section of entries opens to list its
  entries, each with its own eye, and its count says how many the version hides.
- A resume has one section of each kind, except the free text block and list, which may repeat.
  A new section comes with an empty entry, group, language or item and the caret in it. A text
  block or list can be shown as a text, a bulleted list or a list in a row; lines become items
  and back.
- An entry or section under the pointer gets a dashed outline, a handle in the margin (click
  adds below, drag moves) and a toolbar: move up and down, hide in this version, section
  settings, duplicate, delete, and add an entry, group, item or language.
- The outline lists the contacts under their row, each with an eye, as it lists the entries of
  a section. A contact's popover and the settings of a section hide it in the open version,
  or in the open language in every version when the resume has more than one language. What
  the page does not show is dimmed in the outline, and its eye brings it back: shown in the
  open version and in the open language.
- The handle of the contact block opens how the contacts show: in a row, one on each line or
  in two columns, what stands between them in a row, and links in full or without
  `https://`. The settings of a section hold how sections of its kind look in the open
  version (the style of their entries, the space above them, and the color and the space
  above of a part of their entries: the title, the place, the description, the bullets or
  the keywords line, of the parts some entry of the section has) and the way back to the
  theme. Both change the version's theme, as the Customize panel does.
- Bullets are blocks: a bullet grows with its text; Return creates the next one; Backspace on an
  empty one removes it; ⌥↑/⌥↓ moves it; pasting several lines creates several bullets.
- Words selected in a summary, a text block, a description, a bullet or a list item get a toolbar:
  bold (⌘B) and a link, whose address opens in a popover that sets, changes or removes it. ⌘B
  with nothing selected makes what is typed next bold. The names, titles, dates and skills look
  as the theme has them. Links in a text are underlined on the page and in the PDF; the plain
  text, the screening check and the job keywords read the words alone. Text copied on the page
  keeps its bold and links when pasted into another such text.
- The link of an entry opens in a popover from the link on the page or from the entry's toolbar.
  Every language shows it; a resume in several languages can give one of them its own link, and
  a switch there takes the language back to the shared one.
- Small values use pickers: a skill group (its name and skills), tools and items in a row are
  tag inputs with suggestions; a language and its level have their own popover; dates are a year
  and a month to pick, with "now" for the end; phone numbers are formatted while typing, read in
  the country chosen beside them (the number's own, else the resume language's country, else the
  region in Settings; typing + and a calling code chooses it). Every list of countries and
  languages narrows to what is typed in it, by name or calling code, the best match first.

### Starting a resume
- The library offers three ways to start: ask an agent, a blank resume, open a JSON copy.
- The app does not read resumes written elsewhere (PDF, Word, plain text): turning such a file
  into a resume is an agent's work, which creates the resume and proposes its content.
- Opening a JSON copy creates the resume at once, with the design, the versions, the languages
  and the photo it was saved with. A file that is not a resume of this app, one written by a newer
  version, or a resume that is already in the library is refused with a message that says so.

### Versions and screening
- A new version starts from everything, from another version or from a blank page, with an
  optional job post. "What's included" is a tree of sections and entries. "Fit to the job" unticks
  bullets without the job's keywords.
- The screening check scores a version 0–100 from content, keyword, date and structure rules,
  lists hints, and blocks export only for real errors (no name, no sections, invalid links,
  characters that can't be printed).
- A pasted job post shows which of its keywords the version lacks, which exist in other versions,
  and whether the title matches.

### Fill a form
A small window lists every field (name, contacts, each job, each school) in the order
employer forms ask for them. Clicking a value copies it; "Copy all as text" copies the plain text.

### Agents (MCP)
- A local MCP server lets tools on the same computer read and edit resumes. Off by default,
  listens on 127.0.0.1 only. Modes: ask first (default), apply automatically, read-only.
- Tools: `list_resumes`, `get_resume` (compact: each text is its field and text, its node the
  object that holds it; one section with `section_id`; the plain text only on request; each
  version with its design and the number of pages it prints on), `search_vocabulary`,
  `list_designs` (every built-in theme with a description of how it looks and what it suits, its
  fonts and styles, and the values of every other design setting), `render_page` (a page of a
  version as a PNG image, also as a waiting proposal would leave it), `create_resume` (a blank
  resume with the person's name and a language, refused in read-only mode), `propose_changes`
  (typed changes: `set_field`, `set_dates`, `add_entry`, `add_bullet`, `add_item`, `add_section`,
  `set_section_display`, `add_contact`, `set_contact`, `remove`, `move`, `hide_in_version`,
  `show_in_version`, `hide_in_language`, `show_in_language`, `create_version`,
  `rename_version`, `move_version`, `remove_version`, `set_job_post`, `set_design`,
  `use_shared_text`, `add_language`, `remove_language`, `set_primary_language`,
  `rename_resume`; each with a title and a reason, and optionally its own language), `get_proposal` (waiting, decided, replaced or
  withdrawn, with each change's status: pending, accepted, rejected or stale),
  `withdraw_proposal`, `check_screening` (the pages and the score; each finding names the nodes it
  is about; for a version with a job post, which of the post's keywords the version shows,
  which only hidden content has and which the resume lacks; with `proposal_id` it checks the
  resume as a waiting proposal would leave it),
  `export_pdf` (writes into the PDF folder, else the data folder's `exports`, under a new name
  when the name is taken, and returns the path; it keeps no history state and works in read-only
  mode, since it changes nothing).
- `set_design` does for a version what the Design tab does: theme, accent, paper (`a4`,
  `letter`), density (`regular`, `compact`), font, fit to one page and whether the photo shows,
  and the adjustments of "Customize theme" (the header's place, the arrangement of the
  contacts, their separator and their links, the heading style and size, the entry style and
  gap, the bullet, the color and gap of a part of an entry, the text and name sizes, the line
  height, the section gap and the margins), which make the same customized theme the panel
  makes. With `section` it sets what only sections of that kind do. A value it cannot read is refused with the
  values allowed. The review lists each setting it changes, before and after.
- Agents read and write bold words and links of a text as `**bold**` and `[words](address)`, in
  the fields that take them; the review shows the change with the same marks.
- A `link` of an entry written in the main language is the one every language shares; written in
  another language it is that language's own, and an empty one goes back to the shared.
- Contacts are changed as the contact popover changes them: `add_contact` and `set_contact` take
  an email, a phone, a link or a text (the city, "open to relocation") in the change's language,
  `set_contact` can turn a contact into another type at its place, and `remove` deletes one.
  `set_section_display` shows the items of a skills or list section in a row or as bullets, as
  "Show the items" does, and a text block or a list also as a text. `use_shared_text` gives a
  version's own texts back to the text every version shares: one field, a node with what is
  inside it, or the whole version, and with `only_identical` just the own texts that repeat
  the shared text (`get_resume` marks those `same_as_shared`). Agents cannot choose the
  photo's picture; the person does that in the app.
- A change that creates a node can name it with `ref`, and later changes of the same proposal
  address it as `ref:<name>`; the answer lists the ids of the nodes the proposal creates. Those
  ids exist once the person accepts; until then a tool given one says which proposal holds it.
  `set_field` can write the own text of another version than the proposal's, so one proposal can
  tailor several versions. `dry_run` checks a proposal without keeping it, in read-only mode too.
  A change that cannot be read refuses the proposal, naming its index and field. One proposal waits
  per resume: an agent's newer one replaces its own, and the answer names the replaced one;
  `append` adds to the waiting one instead. While another agent's proposal waits, a proposal is
  refused with that agent's name and a request to ask the person to review it.
- The app names agents by their client: Claude Code, Codex, Cursor and other known clients by
  their product names, others by the name they gave, and "An agent" when they gave none.
- Agents never write to the document directly. A proposal is marked on the page of the open
  version (a bar and a tint on each changed block) and listed in the Agent tab, whose rows go to
  their changes; each change is accepted or rejected, or all at once. Every change has a card
  that names its kind, says in words what it changes ("Density: Regular → Compact"), gives the
  agent's title and reason and has labeled Accept and Reject: beside its block, or at the top of
  the page for a change without one (a design, a new version, a language, the resume's name). A
  change for another version is reviewed in that version: the strip names the version the changes
  are in as a link, and which version is open when that is another, and "Next change" opens
  the version of the next one. While a design change is looked at, the page is drawn with
  the proposed design (Current / Proposed compares it with the look now) and the Design tab lists
  the proposed values, marking the ones that change. Accepting is one undo step and one history
  snapshot. Proposals are validated against the same schema as the editor and rejected with a
  readable reason.
- Rejecting a change rejects the changes that build on it (the bullets of an entry it adds, the
  design of a version it creates), accepted or not, since they cannot apply without it; such a
  change cannot be accepted alone, and its card says which rejected change it needs. Accepting
  the rejected change again gives them back the decisions they had, unless the person rejected
  one of them in the meantime. A change the
  resume moved away from after it was proposed shows why and can only be rejected. If the resume
  changes after a change was accepted so that it no longer applies, nothing is applied: that
  change waits for a decision again and every other decision stays.

### Themes
- 13 built-in themes: Standard, Classic, Minimal, Compact, Graphite, Accent, Timeline, Mono,
  Editorial, Portfolio, Chips, Ruled, Cards. Each theme file carries an English description of
  how it looks and what it suits, which agents read in `list_designs`.
- A theme is a set of tokens (fonts, sizes, colors, spacing) and layout switches (heading style:
  rule, plain, bar, chip or centered, with the title's letter case; header left, centered or on
  a tinted block; contacts in a row, one on each line or in two columns; entries plain, on a
  timeline or on cards). Every theme has one column of content, the
  dates on the entry title's line at the right, and letter spacing of at most 0.08 em, so that text
  extractors read the resume in the order it is written.
- The Customize panel edits the version's theme with a live page, in groups: the header (its
  place, the contacts' arrangement and separator, links in full or short, the name's size),
  section headings (style and size), entries (style, gap, bullet, and for each part of an
  entry, its title, place, description, bullets or keywords line, a color of the theme (the
  text's, the secondary one or the accent) and the space above it), the text (size, line
  height) and the page (section gap, margins). A header on a tinted block keeps its place.
- Design belongs to the version; a language has none of its own. Within a version the theme
  gives every section its look, and a kind of section can do a few things its own way (entry
  style, bullet, the space above it, the gap between its entries, the color and gap of the
  parts of its entries), set from the section's settings on the page; "Follow the theme
  again" drops them. A single entry or bullet has no look of its own: every entry of a
  section looks the same.
  Choosing another theme drops the customization and what kinds of sections did differently.
- The keywords line of an entry (its tools) stands apart from the bullets above it and is set
  in the secondary text color unless its part is given another color or gap.
- The line of a timeline runs from the middle of the first entry's dot through the gaps
  between entries to the end of the last one, and the dots start at the column's edge.
- A customized theme can be saved to a file and imported again. A free-form template designer
  is out of scope.
- Font sizes come from the theme. "Fit to one page" searches spacing and size within bounds set
  by the theme.
- Text breaks between words; a word wider than its column breaks at the column's edge. Contacts
  and the items of a list in a row never break inside: one too long for a line runs past the
  margin, and the check names it ("1 text is wider than the page").

### Interface languages
English, Español, Português (Brasil), Français, Deutsch, Italiano, Русский, Українська, Polski,
Türkçe, 中文（简体） and 日本語. The first start uses the system's language when it is one of
these and English otherwise; Settings → General → Language changes it at once. Resumes keep
their own languages.

### Desktop conventions
Command palette, own title bar, status bar, shortcuts shown inline, no Save button (everything is
saved continuously and has history). Every command's shortcut can be changed in Settings →
Keyboard. Export PDF saves at once with the export settings and a toast offers to show the file.
Toasts hide on their own, those with a button later than the others, and wait while the pointer is
on them; a toast about the same thing as the one shown takes its place. Holding Space over the
page turns the pointer into a hand that drags the page. On macOS the Window menu has the system's
own Fill, Center and Move & Resize items with their keys, in every interface language.
The editor's ⋯ menu holds the resume's own actions: version history, Fill a form, new resume,
rename, duplicate and move to Trash. A quick preview (⇧⌘\ or the eye in the status bar) shows the
page alone, centered and fitted to the window when the zoom fits, until Esc or ⇧⌘\ again.

### Library
- The sidebar lists All resumes, Recent, Archived and Trash, with counts.
- A click on a card opens the resume. The arrow keys move a selection over the cards, and Return
  opens the selected one; the card's menu (right click) lists what can be done with it.
- "Select" in a card's menu ticks the card. While a card is ticked, several are chosen at once:
  every card shows a checkbox, a click ticks or unticks it, and it has no menu and does not open.
  In place of "New resume" one button selects all, and deselects all once every card is ticked,
  and another moves the ticked resumes to the Trash together (asked once, one toast with an Undo
  for all of them). Unticking the last card, or Esc, ends it.
- Move to Trash asks first; a toast after it has Undo. The Trash lists each deleted resume with
  when it was deleted and when it goes, and offers Put back and Delete now (which asks first).
  A resume stays in the Trash 30 days and is then removed with its history when the app starts.
- A resume with an agent's proposal waiting has a "Proposal" tag on its card, and the sidebar's
  Agents row counts the proposals waiting. Proposals live while the app runs: quitting with some
  waiting asks first (Quit anyway / Cancel). Moving a resume to the Trash ends its proposal
  unapplied; the agent reads that every change was rejected because the resume went to the Trash.
- A settings file that cannot be read is put aside beside it, and the app starts with the default
  settings. A notice says so, where the damaged file went, and that a data folder chosen before
  has to be chosen again in Settings → Storage.
- A resume whose file is damaged keeps its card. Opening it says why it can't, and its menu offers
  "Restore a saved state": a list of its saved states, one of which takes the file's place
  (the damaged file is kept beside the history).

### Storage

- Settings → Storage backs up by hand or on a schedule, restores a backup and moves the data
  folder. Each runs in the background with its button showing the work; the window stays usable.
- Restoring a backup or moving the folder closes the open resume first, in the main window,
  which comes to the front when the resume asks something (which copy stays when its file
  changed elsewhere, or whether to close it when it could not be saved); Cancel there drops the
  restore or move, and Settings says so. The resume opens again after, also when the work
  failed.
- While a restore or a move runs the library takes no change: New resume, Open a JSON copy, the card
  actions other than Show file, Put back and Delete now are unavailable, a resume does not open,
  and an agent's change is refused with the reason. Quitting meanwhile asks first (Quit when done
  / Cancel).
- A move keeps the proposals waiting for review. When the chosen folder already holds a library,
  nothing is copied and the app asks whether to open that library instead; opening it drops the
  proposals for the library left, and a notice says how many.
- Closing a resume that could not be saved asks first ("Close anyway" / Cancel), giving the
  reason; Cancel keeps it open.
- A downloaded update is removed once it is installed, and at the start when none is waiting.

### Saving in two places
A resume edited in two windows of the app (or changed on disk by something else) is not
overwritten: saving stops and the status bar reads "Changed in another window". Its button asks
which copy stays, saying when the other copy was saved and how much each one changed: "Keep this
one" or "Take the other copy". The copy not kept stays in the version history, and saving goes
on. Closing the resume, opening another one or quitting asks the same question first.

### Example resumes
A new library starts with three filled-in resumes named "Example: ...": an English one with two
versions for different jobs, a German one translated to English, and a Spanish one. They are added
once, when the onboarding ends with an empty library; they can be edited, renamed or deleted like
any resume and do not come back.

### Interface tour
Six steps in the editor (outline, page, language, inspector, search, Export PDF), each a
popover beside its target, which gets a focus ring. It starts the first time the editor opens after the onboarding (the
settings remember that it was shown), after an agent's proposal on that page is reviewed, and on
demand from the palette command "Take the interface
tour". Esc skips, → and Return go on, ← goes back.

## Out of scope
OCR, a free-form template designer, job search, cloud sync or accounts, a light theme, mobile and
tablet layouts, a browser autofill extension.
