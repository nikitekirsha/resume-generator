import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/language_names.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/fill_form/controller/fill_form_flows.dart';
import 'package:resume_generator/features/import/controller/import_controller.dart';
import 'package:resume_generator/features/inspector/controller/fit_to_job.dart';
import 'package:resume_generator/features/inspector/view/customize_panel.dart';
import 'package:resume_generator/features/inspector/view/parser_view_dialog.dart';
import 'package:resume_generator/features/languages/controller/language_flows.dart';
import 'package:resume_generator/features/library/controller/library_flows.dart';
import 'package:resume_generator/features/outline/view/section_icons.dart';
import 'package:resume_generator/features/page_controls/controller/page_controls_controller.dart';
import 'package:resume_generator/features/page_controls/model/page_blocks.dart';
import 'package:resume_generator/features/page_editing/controller/clipboard_access.dart';
import 'package:resume_generator/features/page_editing/controller/page_editing_controller.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/features/tour/controller/interface_tour_controller.dart';
import 'package:resume_generator/features/versions/controller/version_flows.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/shell/name_dialog.dart';
import 'package:resume_generator/src/bridge/api/library.dart';
import 'package:resume_generator/src/bridge/api/views.dart';
import 'package:rg_ui/rg_ui.dart';

import 'app_command.dart';
import 'export_pdf.dart';
import 'shortcut_catalog.dart';

/// The palette group of the commands of the window.
String get commandsGroup => tr('Commands');

/// The palette group of "Go to a section" and "Add to a section".
String get sectionsGroup => tr('Sections');

/// The palette group that opens a version.
String get versionsGroup => tr('Versions');

/// The palette group that switches the editing language.
String get languagesGroup => tr('Languages');

/// The title of "Add job to Experience" for a section of [kind] named [section]; `null` for
/// sections that hold a single text.
String? addEntryTitle(SectionKindView kind, String section) {
  final args = {'section': section};
  return switch (kind) {
    SectionKindView.experience => tr('Add job to {section}', args),
    SectionKindView.education => tr('Add school to {section}', args),
    SectionKindView.projects => tr('Add project to {section}', args),
    SectionKindView.skills => tr('Add skill group to {section}', args),
    SectionKindView.languages => tr('Add language to {section}', args),
    SectionKindView.certifications => tr(
      'Add certification to {section}',
      args,
    ),
    SectionKindView.publications => tr('Add publication to {section}', args),
    SectionKindView.volunteering => tr('Add role to {section}', args),
    SectionKindView.awards => tr('Add award to {section}', args),
    SectionKindView.itemList => tr('Add item to {section}', args),
    SectionKindView.summary || SectionKindView.textBlock => null,
  };
}

/// The palette group of "New resume", "Import..." and "Go to library".
String get libraryGroup => tr('Library');

/// The palette group that opens a resume by its name.
String get resumesGroup => tr('Resumes');

/// Every command of the window, in the order the palette lists them. The keyboard shortcuts of
/// [EditorShortcuts] are built from the same list.
///
/// In the editor these are the commands of the open resume (jump to a section, open a version,
/// write in a language, generated from what the controllers hold now, so call this again when
/// the window's state changes); in the library and the import only the palette. Every window
/// adds the library's commands: a new resume, an import and, for [resumes] (the library's
/// entries; the palette passes them), opening one by name. [openPalette] runs the palette.
List<AppCommand> appCommands(
  WidgetRef ref, {
  required VoidCallback openPalette,
  List<LibraryEntry> resumes = const [],
}) {
  final route = ref.read(appRouteProvider);
  final shortcuts = ref.read(shortcutMapProvider);
  return [
    if (route is EditorRoute)
      ..._editorCommands(ref, shortcuts, openPalette: openPalette)
    else
      AppCommand(
        id: 'search',
        title: tr('Search commands, resumes and sections'),
        group: commandsGroup,
        icon: RgIcons.search,
        shortcut: shortcuts.of('search'),
        inPalette: false,
        run: (_) => openPalette(),
      ),
    ..._libraryCommands(route, shortcuts, resumes),
  ];
}

List<AppCommand> _libraryCommands(
  AppRoute route,
  ShortcutMap shortcuts,
  List<LibraryEntry> resumes,
) {
  final openId = route is EditorRoute ? route.resumeId : null;
  return [
    AppCommand(
      id: 'settings',
      title: tr('Settings...'),
      group: commandsGroup,
      icon: RgIcons.gear,
      shortcut: shortcuts.of('settings'),
      run: (host) => host.ref.read(settingsPanelProvider.notifier).show(),
    ),
    AppCommand(
      id: 'new-resume',
      title: tr('New resume'),
      group: libraryGroup,
      icon: RgIcons.plus,
      run: (host) => LibraryFlows.newResume(host.context, host.ref),
    ),
    AppCommand(
      id: 'import',
      title: tr('Import...'),
      group: libraryGroup,
      icon: RgIcons.upload,
      run: (host) => host.ref.read(importFlowProvider.notifier).showDrop(),
    ),
    AppCommand(
      id: 'go-to-library',
      title: tr('Go to library'),
      group: libraryGroup,
      icon: RgIcons.folder,
      shortcut: route is EditorRoute ? shortcuts.of('go-to-library') : null,
      enabled: route is! LibraryRoute,
      run: (host) => host.ref.read(navigationProvider).showLibrary(),
    ),
    for (final entry in resumes)
      if (entry.id != null && entry.id != openId)
        AppCommand(
          id: 'open-resume-${entry.id}',
          title: tr('Open {name}', {'name': entry.name}),
          group: resumesGroup,
          icon: RgIcons.doc,
          run: (host) =>
              host.ref.read(navigationProvider).openResume(entry.id!),
        ),
  ];
}

List<AppCommand> _editorCommands(
  WidgetRef ref,
  ShortcutMap shortcuts, {
  required VoidCallback openPalette,
}) {
  final ui = ref.read(editorUiProvider);
  final uiController = ref.read(editorUiProvider.notifier);
  final editorState = ref.read(editorControllerProvider);
  final editor = ref.read(editorControllerProvider.notifier);
  final state = editorState.value;
  final controls = ref.read(pageControlsProvider.notifier);
  final hasJob = state != null && state.views.jobText.trim().isNotEmpty;

  AppCommand tab(InspectorTab tab, RgIcons icon) => AppCommand(
    id: 'open-${tab.name}-tab',
    title: tr('Open the {tab} tab', {'tab': tab.label}),
    group: commandsGroup,
    icon: icon,
    run: (_) => uiController.showTab(tab),
  );

  final commands = <AppCommand>[
    AppCommand(
      id: 'search',
      title: tr('Search commands, resumes and sections'),
      group: commandsGroup,
      icon: RgIcons.search,
      shortcut: shortcuts.of('search'),
      inPalette: false,
      run: (_) => openPalette(),
    ),
    AppCommand(
      id: 'interface-tour',
      title: tr('Take the interface tour'),
      group: commandsGroup,
      icon: RgIcons.help,
      enabled: state != null,
      run: (host) => host.ref.read(interfaceTourProvider.notifier).start(),
    ),
    AppCommand(
      id: 'export-pdf',
      title: tr('Export PDF'),
      group: commandsGroup,
      icon: RgIcons.download,
      shortcut: shortcuts.of('export-pdf'),
      enabled: state != null,
      run: (host) => exportPdfWithToast(host.ref, host.context),
    ),
    AppCommand(
      id: 'undo',
      title: tr('Undo'),
      group: commandsGroup,
      icon: RgIcons.undo,
      shortcut: shortcuts.of('undo'),
      enabled: state?.undoLabel != null,
      run: (_) => editor.undo(),
    ),
    AppCommand(
      id: 'redo',
      title: tr('Redo'),
      group: commandsGroup,
      icon: RgIcons.redo,
      shortcut: shortcuts.of('redo'),
      enabled: state?.redoLabel != null,
      run: (_) => editor.redo(),
    ),
    AppCommand(
      id: 'toggle-outline',
      title: ui.outlineOpen ? tr('Hide the outline') : tr('Show the outline'),
      group: commandsGroup,
      icon: RgIcons.panelLeft,
      shortcut: shortcuts.of('toggle-outline'),
      run: (_) => uiController.toggleOutline(),
    ),
    AppCommand(
      id: 'toggle-inspector',
      title: ui.inspectorOpen
          ? tr('Hide the inspector')
          : tr('Show the inspector'),
      group: commandsGroup,
      icon: RgIcons.panelRight,
      shortcut: shortcuts.of('toggle-inspector'),
      run: (_) => uiController.toggleInspector(),
    ),
    AppCommand(
      id: 'zoom-in',
      title: tr('Zoom in'),
      group: commandsGroup,
      icon: RgIcons.plus,
      shortcut: shortcuts.of('zoom-in'),
      run: (_) => uiController.zoomIn(),
    ),
    AppCommand(
      id: 'zoom-in-shifted',
      title: tr('Zoom in'),
      group: commandsGroup,
      icon: RgIcons.plus,
      shortcut: shortcuts.of('zoom-in-shifted'),
      inPalette: false,
      run: (_) => uiController.zoomIn(),
    ),
    AppCommand(
      id: 'zoom-out',
      title: tr('Zoom out'),
      group: commandsGroup,
      icon: RgIcons.minus,
      shortcut: shortcuts.of('zoom-out'),
      run: (_) => uiController.zoomOut(),
    ),
    AppCommand(
      id: 'zoom-actual',
      title: tr('Actual size'),
      group: commandsGroup,
      icon: RgIcons.fit,
      shortcut: shortcuts.of('zoom-actual'),
      run: (_) => uiController.actualSize(),
    ),
    AppCommand(
      id: 'zoom-fit',
      title: tr('Fit the page to the window'),
      group: commandsGroup,
      icon: RgIcons.fit,
      shortcut: shortcuts.of('zoom-fit'),
      run: (_) => uiController.fit(),
    ),
    AppCommand(
      id: 'fill-form',
      title: tr('Fill a form...'),
      group: commandsGroup,
      icon: RgIcons.clipboard,
      shortcut: shortcuts.of('fill-form'),
      enabled: state != null,
      run: (host) => FillFormFlows.open(host.context, host.ref),
    ),
    AppCommand(
      id: 'mark-state',
      title: tr('Keep this state in the history'),
      group: commandsGroup,
      icon: RgIcons.history,
      shortcut: shortcuts.of('mark-state'),
      enabled: state != null,
      run: (host) async {
        final toaster = RgToaster.maybeOf(host.context);
        await host.ref.read(pageEditingProvider.notifier).flush();
        await editor.markState();
        toaster?.show(RgToastData(message: tr('Saved to the version history')));
      },
    ),
    AppCommand(
      id: 'new-version',
      title: tr('New version...'),
      group: commandsGroup,
      icon: RgIcons.plusCircle,
      shortcut: shortcuts.of('new-version'),
      enabled: state != null,
      run: (host) => VersionFlows.create(host.context, host.ref),
    ),
    AppCommand(
      id: 'rename-resume',
      title: tr('Rename resume...'),
      group: commandsGroup,
      icon: RgIcons.type,
      enabled: state != null,
      run: (host) async {
        final current = state;
        if (current == null) return;
        final name = await showNameDialog(
          host.context,
          title: tr('Rename resume'),
          label: tr('Resume name'),
          name: current.resumeName,
        );
        if (name == null) return;
        await editor.edit((session) => session.renameResume(name));
      },
    ),
    AppCommand(
      id: 'previous-version',
      title: tr('Open the previous version'),
      group: commandsGroup,
      icon: RgIcons.back,
      shortcut: shortcuts.of('previous-version'),
      run: (host) => VersionFlows.openNeighbour(host.ref, -1),
    ),
    AppCommand(
      id: 'next-version',
      title: tr('Open the next version'),
      group: commandsGroup,
      icon: RgIcons.arrowRight,
      shortcut: shortcuts.of('next-version'),
      run: (host) => VersionFlows.openNeighbour(host.ref, 1),
    ),
    AppCommand(
      id: 'next-language',
      title: tr('Switch to the next language'),
      group: commandsGroup,
      icon: RgIcons.globe,
      shortcut: shortcuts.of('next-language'),
      run: (host) => LanguageFlows.openNeighbour(host.ref, 1),
    ),
    tab(InspectorTab.design, RgIcons.sliders),
    tab(InspectorTab.content, RgIcons.target),
    tab(InspectorTab.check, RgIcons.check),
    tab(InspectorTab.agent, RgIcons.plug),
    AppCommand(
      id: 'customize-theme',
      title: tr('Customize the theme...'),
      group: commandsGroup,
      icon: RgIcons.sliders,
      enabled: state != null,
      run: (_) => uiController.customizeTheme(),
    ),
    AppCommand(
      id: 'import-theme',
      title: tr('Import a theme...'),
      group: commandsGroup,
      icon: RgIcons.upload,
      enabled: state != null,
      run: (host) => importTheme(host.ref, host.context),
    ),
    AppCommand(
      id: 'match-keywords',
      title: tr('Match keywords of the job post'),
      group: commandsGroup,
      icon: RgIcons.target,
      enabled: hasJob,
      run: (host) => showKeywordMatch(host.ref),
    ),
    AppCommand(
      id: 'fit-to-job',
      title: tr('Fit to the job'),
      group: commandsGroup,
      icon: RgIcons.zap,
      enabled: hasJob,
      run: (host) => fitToTheJob(host.ref, host.context),
    ),
    AppCommand(
      id: 'parser-view',
      title: tr('View as a parser sees it'),
      group: commandsGroup,
      icon: RgIcons.doc,
      enabled: state != null,
      run: (host) async {
        final toaster = RgToaster.maybeOf(host.context);
        final text = await editor.plainText();
        if (!host.context.mounted) return;
        await showParserView(
          host.context,
          text: text,
          words: state?.status.words ?? 0,
          toaster: toaster,
        );
      },
    ),
    AppCommand(
      id: 'copy-plain-text',
      title: tr('Copy the resume as plain text'),
      group: commandsGroup,
      icon: RgIcons.clipboard,
      enabled: state != null,
      run: (host) async {
        final toaster = RgToaster.maybeOf(host.context);
        final text = await editor.plainText();
        await host.ref.read(clipboardProvider).writeText(text);
        toaster?.show(RgToastData(message: tr('Copied')));
      },
    ),
    // Shortcuts of the page: they act on the block under the pointer or being edited.
    AppCommand(
      id: 'duplicate-entry',
      title: tr('Duplicate this entry'),
      group: commandsGroup,
      icon: RgIcons.copy,
      shortcut: shortcuts.of('duplicate-entry'),
      inPalette: false,
      run: (_) {
        final block = controls.activeTarget;
        if (block != null && block.kind == PageBlockKind.entry) {
          controls.duplicate(block);
        }
      },
    ),
    AppCommand(
      id: 'delete-block',
      title: tr('Delete this entry'),
      group: commandsGroup,
      icon: RgIcons.trash,
      shortcut: shortcuts.of('delete-block'),
      inPalette: false,
      run: (host) {
        final block = controls.activeTarget;
        if (block != null) controls.confirmDelete(host.context, block);
      },
    ),
  ];

  if (state != null) {
    final sections = state.outline.sections;
    for (var i = 0; i < sections.length; i++) {
      final section = sections[i];
      commands.add(
        AppCommand(
          id: 'go-to-${section.id}',
          title: tr('Go to {section}', {'section': section.label}),
          group: sectionsGroup,
          icon: iconOfSection(section.kind),
          shortcut: i < 9 ? shortcuts.of(sectionShortcutId(i + 1)) : null,
          run: (_) => uiController.scrollTo(section.id),
        ),
      );
      final addTitle = addEntryTitle(section.kind, section.label);
      if (addTitle != null) {
        commands.add(
          AppCommand(
            id: 'add-to-${section.id}',
            title: addTitle,
            group: sectionsGroup,
            icon: RgIcons.plus,
            run: (_) =>
                editor.edit((session) => session.addToSection(section.id)),
          ),
        );
      }
    }
    for (final version in state.outline.versions) {
      if (version.open) continue;
      commands.add(
        AppCommand(
          id: 'open-version-${version.id}',
          title: tr('Open {name}', {'name': version.name}),
          group: versionsGroup,
          icon: RgIcons.doc,
          run: (_) => editor.selectVersion(version.id),
        ),
      );
    }
    final languages = state.views.languages;
    for (final tag in languages.all) {
      if (tag == languages.current) continue;
      commands.add(
        AppCommand(
          id: 'write-in-$tag',
          title: tr('Write in {language}', {'language': LanguageNames.of(tag)}),
          group: languagesGroup,
          icon: RgIcons.globe,
          run: (_) => editor.selectLanguage(tag),
        ),
      );
    }
  }
  return commands;
}
