import 'dart:async';

import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/languages/controller/untranslated_review.dart';
import 'package:resume_generator/features/page_controls/controller/page_controls_controller.dart';
import 'package:resume_generator/features/page_editing/controller/page_editing_controller.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';

/// What the main window shows.
@immutable
sealed class AppRoute {
  const AppRoute();
}

/// The library of resumes.
final class LibraryRoute extends AppRoute {
  /// The library.
  const LibraryRoute();

  @override
  bool operator ==(Object other) => other is LibraryRoute;

  @override
  int get hashCode => (LibraryRoute).hashCode;
}

/// The editor with the resume [resumeId].
final class EditorRoute extends AppRoute {
  /// The editor for [resumeId].
  const EditorRoute(this.resumeId);

  /// The resume that is open.
  final String resumeId;

  @override
  bool operator ==(Object other) =>
      other is EditorRoute && other.resumeId == resumeId;

  @override
  int get hashCode => resumeId.hashCode;
}

/// The import screens (drop, paste, LinkedIn data, reading, review); the import flow's own
/// state says which one.
final class ImportRoute extends AppRoute {
  /// The import screens.
  const ImportRoute();

  @override
  bool operator ==(Object other) => other is ImportRoute;

  @override
  int get hashCode => (ImportRoute).hashCode;
}

/// The first-run welcome: two steps that end in the library, an import or a blank resume.
final class OnboardingRoute extends AppRoute {
  /// The onboarding.
  const OnboardingRoute();

  @override
  bool operator ==(Object other) => other is OnboardingRoute;

  @override
  int get hashCode => (OnboardingRoute).hashCode;
}

/// The field of the person's name: `<header id>.name`.
const String nameField = 'header.name';

/// The screen the window starts on.
///
/// This is the single place that decides it: the first-run onboarding while the settings say it
/// is not done, else the library. The shell builds the route only once the settings are loaded.
final startRouteProvider = Provider<AppRoute>((ref) {
  final done = ref.read(currentSettingsProvider).onboardingCompleted;
  return done ? const LibraryRoute() : const OnboardingRoute();
});

/// Which screen the main window shows.
final appRouteProvider = NotifierProvider<AppRouteController, AppRoute>(
  AppRouteController.new,
);

/// The resume the editor shows, or `null` while another screen is up.
final editorResumeIdProvider = Provider<String?>((ref) {
  final route = ref.watch(appRouteProvider);
  return route is EditorRoute ? route.resumeId : null;
});

/// Holds the route; [AppNavigation] moves it.
class AppRouteController extends Notifier<AppRoute> {
  @override
  AppRoute build() => ref.read(startRouteProvider);

  /// Shows [route].
  void show(AppRoute route) => state = route;
}

/// Moves between the library, the editor and the import screens.
///
/// The settings panel closes on the way, so the screen that was asked for is the one in front.
/// Leaving the editor first lets the page editor finish what was typed and saves the resume,
/// then forgets the state that belongs to it, so the next resume starts clean. It lives apart
/// from the route so that it can read the editor's providers, which depend on the route.
final navigationProvider = Provider<AppNavigation>(AppNavigation.new);

/// The steps between screens; see [navigationProvider].
class AppNavigation {
  /// Navigation for the container of [_ref].
  AppNavigation(this._ref);

  final Ref _ref;

  AppRoute get _route => _ref.read(appRouteProvider);

  /// Shows the library.
  Future<void> showLibrary() => _go(const LibraryRoute());

  /// Shows the editor with the resume [resumeId]; with [focusName] the caret starts in the name.
  Future<void> openResume(String resumeId, {bool focusName = false}) async {
    await _go(EditorRoute(resumeId));
    if (focusName) unawaited(_focusName());
  }

  /// Shows the onboarding.
  Future<void> showOnboarding() => _go(const OnboardingRoute());

  /// Shows the import screens.
  Future<void> showImport() => _go(const ImportRoute());

  /// Puts the caret in the name field once the page of the resume just opened is shown.
  Future<void> _focusName() async {
    await _ref.read(editorControllerProvider.future);
    await WidgetsBinding.instance.endOfFrame;
    if (!_ref.mounted || _route is! EditorRoute) return;
    await _ref.read(pageEditingProvider.notifier).startEditing(nameField);
  }

  Future<void> _go(AppRoute next) async {
    if (next == _route) return;
    await _leaveEditor();
    if (!_ref.mounted) return;
    _ref.read(settingsPanelProvider.notifier).close();
    _ref.read(appRouteProvider.notifier).show(next);
  }

  Future<void> _leaveEditor() async {
    if (_route is! EditorRoute) return;
    await _ref.read(pageEditingProvider.notifier).stopEditing();
    await _ref.read(editorControllerProvider.notifier).close();
    _ref
      ..invalidate(pageEditingProvider)
      ..invalidate(pageControlsProvider)
      ..invalidate(untranslatedReviewProvider)
      ..invalidate(editorControllerProvider);
    _ref.read(editorUiProvider.notifier).startResume();
  }
}
