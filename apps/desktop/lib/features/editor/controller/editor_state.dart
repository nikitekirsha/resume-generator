import 'package:rg_ui/rg_ui.dart';
import 'package:flutter/foundation.dart';
import 'package:resume_generator/core/glyph_outline_cache.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:resume_generator/src/bridge/api/inspector_actions.dart';
import 'package:resume_generator/src/bridge/api/views.dart';
import 'package:rg_page/rg_page.dart';

/// The views of the open resume that change with every edit, read from the core together.
@immutable
final class EditorViews {
  /// Bundles the views.
  const EditorViews({
    required this.status,
    required this.outline,
    required this.design,
    required this.languages,
    required this.untranslated,
    required this.included,
    required this.check,
    required this.jobText,
    required this.keywords,
    required this.customization,
  });

  /// Save status, pages, words and screening score.
  final StatusBarView status;

  /// The sections and versions.
  final OutlineView outline;

  /// The design of the open version.
  final DesignView design;

  /// The languages and the open one.
  final LanguagesView languages;

  /// The texts the open language lacks, if any.
  final UntranslatedView? untranslated;

  /// The "Included in" tree.
  final IncludedTreeView included;

  /// The screening check.
  final CheckReportView check;

  /// The job post of the open version.
  final String jobText;

  /// The keyword match of the job post, if there is one.
  final KeywordMatchView? keywords;

  /// The values of the Customize panel for the open version's theme.
  final CustomizationView customization;

  /// These views with the status replaced.
  EditorViews withStatus(StatusBarView status) => EditorViews(
    status: status,
    outline: outline,
    design: design,
    languages: languages,
    untranslated: untranslated,
    included: included,
    check: check,
    jobText: jobText,
    keywords: keywords,
    customization: customization,
  );

  /// Reads every view from [session].
  static Future<EditorViews> read(CoreSession session) async => EditorViews(
    status: await session.statusBar(),
    outline: await session.outline(),
    design: await session.design(),
    languages: await session.languages(),
    untranslated: await session.untranslated(),
    included: await session.includedTree(),
    check: await session.checkReport(),
    jobText: await session.jobText(),
    keywords: await session.keywordMatch(),
    customization: await session.customization(),
  );
}

/// What the editor shows of the open resume.
@immutable
final class EditorState {
  /// A state of the open [session].
  const EditorState({
    required this.session,
    required this.scene,
    required this.outlines,
    required this.revision,
    required this.views,
    required this.themes,
    required this.fonts,
    this.undoLabel,
    this.redoLabel,
  });

  /// The open resume in the core.
  final CoreSession session;

  /// The name of the resume, as the library and the title bar show it.
  String get resumeName => views.outline.resumeName;

  /// The laid-out pages of the open version.
  final SceneDocument scene;

  /// The glyph outlines of [scene]; the same object for the life of the session.
  final GlyphOutlineCache outlines;

  /// The document revision [scene] was laid out for.
  final int revision;

  /// The views derived from the document.
  final EditorViews views;

  /// The built-in themes.
  final List<ThemeOption> themes;

  /// The bundled font families.
  final List<String> fonts;

  /// Label of the step undo would revert, if any.
  final String? undoLabel;

  /// Label of the step redo would reapply, if any.
  final String? redoLabel;

  /// Save status, pages, words and screening score.
  StatusBarView get status => views.status;

  /// The sections and versions.
  OutlineView get outline => views.outline;

  /// The open version's row, if the outline has one.
  VersionRowView? get openVersion =>
      outline.versions.where((version) => version.open).firstOrNull;

  /// This state with the page, views and theme names replaced.
  EditorState copyWith({
    SceneDocument? scene,
    int? revision,
    EditorViews? views,
    List<ThemeOption>? themes,
  }) => EditorState(
    session: session,
    scene: scene ?? this.scene,
    outlines: outlines,
    revision: revision ?? this.revision,
    views: views ?? this.views,
    themes: themes ?? this.themes,
    fonts: fonts,
    undoLabel: undoLabel,
    redoLabel: redoLabel,
  );

  /// This state with the labels of the undo and redo steps replaced; `null` means none.
  EditorState withHistory({String? undoLabel, String? redoLabel}) =>
      EditorState(
        session: session,
        scene: scene,
        outlines: outlines,
        revision: revision,
        views: views,
        themes: themes,
        fonts: fonts,
        undoLabel: undoLabel,
        redoLabel: redoLabel,
      );
}

/// The library has nothing to open.
final class NoResumeToOpen implements Exception {
  /// Creates the exception.
  const NoResumeToOpen();

  @override
  String toString() => tr('There is no resume in the library yet.');
}
