import 'package:flutter/rendering.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/app/window_setup.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';
import 'support/settings_support.dart';

/// Every interface language, English included.
const List<String> _languages = [
  'en',
  'es',
  'pt-BR',
  'fr',
  'de',
  'it',
  'ru',
  'uk',
  'pl',
  'tr',
  'zh-Hans',
  'ja',
];

/// The settled settings with the interface in [language].
SettingsView _settingsIn(String language, {bool onboarded = true}) {
  final settled = onboarded ? settledSettings() : freshSettings();
  return SettingsView(
    general: settled.general,
    editing: settled.editing,
    export_: settled.export_,
    import_: settled.import_,
    storage: settled.storage,
    agents: settled.agents,
    keyboardOverrides: settled.keyboardOverrides,
    onboardingCompleted: settled.onboardingCompleted,
    interfaceTourShown: settled.interfaceTourShown,
    interfaceLanguage: language,
  );
}

/// Runs [body] and returns the layout overflows it reported and the texts it left cut short with
/// an ellipsis, each named by [where].
Future<List<String>> _overflows(
  String where,
  Future<void> Function() body,
) async {
  final found = <String>[];
  final previous = FlutterError.onError;
  FlutterError.onError = (details) {
    final text = details.exceptionAsString();
    if (text.contains('overflowed')) {
      final made = RegExp(r'(lib|packages)/[\w/]+\.dart:\d+')
          .firstMatch(details.toString());
      found.add('$where: ${text.split('\n').first} ${made?[0] ?? ''}');
    } else {
      previous?.call(details);
    }
  };
  try {
    await body();
  } finally {
    FlutterError.onError = previous;
  }
  return [
    ...found,
    for (final text in _cutShort()) '$where: "$text" is cut short',
  ];
}

/// The texts on screen that do not fit their lines and end in an ellipsis.
Set<String> _cutShort() {
  final texts = <String>{};
  void visit(RenderObject object) {
    if (object is RenderParagraph && object.didExceedMaxLines) {
      texts.add(object.text.toPlainText());
    }
    object.visitChildren(visit);
  }

  for (final view in WidgetsBinding.instance.renderViews) {
    visit(view);
  }
  return texts;
}

void main() {
  tearDown(RgStrings.useEnglish);

  for (final language in _languages) {
    testWidgets('every screen fits its texts in $language', (tester) async {
      final problems = <String>[];

      final container = await _pumpRecording(
        tester,
        FakeResumeCore()..settings = _settingsIn(language),
        problems,
        'editor',
        const EditorRoute('resume000001'),
      );
      for (final tab in InspectorTab.values) {
        problems.addAll(
          await _overflows('inspector ${tab.name}', () async {
            container.read(editorUiProvider.notifier).showTab(tab);
            await settle(tester);
          }),
        );
      }
      await closeApp(tester);

      final library = FakeResumeCore()..settings = _settingsIn(language);
      final libraryContainer = await _pumpRecording(
        tester,
        library,
        problems,
        'library',
        const LibraryRoute(),
      );
      for (final pane in SettingsPane.values) {
        problems.addAll(
          await _overflows('settings ${pane.name}', () async {
            await openSettingsPane(tester, libraryContainer, pane);
            await afterTransition(tester);
          }),
        );
      }
      await closeApp(tester);

      await _pumpRecording(
        tester,
        FakeResumeCore()..settings = _settingsIn(language),
        problems,
        'import',
        const ImportRoute(),
      );
      await closeApp(tester);

      await _pumpRecording(
        tester,
        FakeResumeCore()..settings = _settingsIn(language, onboarded: false),
        problems,
        'onboarding',
        null,
      );
      await closeApp(tester);

      expect(problems, isEmpty, reason: problems.join('\n'));
    });
  }
}

/// Pumps the app on [start], adding the overflows of its first frames to [problems].
Future<ProviderContainer> _pumpRecording(
  WidgetTester tester,
  FakeResumeCore core,
  List<String> problems,
  String where,
  AppRoute? start,
) async {
  late ProviderContainer container;
  problems.addAll(
    await _overflows(where, () async {
      container = await pumpApp(
        tester,
        core,
        start: start,
        size: WindowSetup.minimumSize,
      );
      await afterTransition(tester);
    }),
  );
  return container;
}
