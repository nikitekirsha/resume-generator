import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/features/settings/controller/settings_pickers.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/shell/file_revealer.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';
import 'support/settings_support.dart';

Future<ProviderContainer> _pump(
  WidgetTester tester,
  FakeResumeCore core,
  FakeSettingsPicker picker, {
  List<String>? revealed,
}) async {
  final container = await pumpApp(
    tester,
    core,
    start: const LibraryRoute(),
    revealed: revealed,
    overrides: [settingsPickerProvider.overrideWithValue(picker)],
  );
  await openSettingsPane(tester, container, SettingsPane.importExport);
  return container;
}

void main() {
  testWidgets('the pane shows the design texts', (tester) async {
    await _pump(tester, FakeResumeCore(), FakeSettingsPicker());
    for (final text in [
      'How resumes come in and how PDFs go out.',
      'Export defaults',
      'File name',
      '{name}, {version}, {language} and {date} are filled in.',
      'Embed structured data',
      'Adds machine-readable contacts and dates for screening tools.',
      'Make links clickable',
      'The address is always printed as text too.',
      'Save PDFs to',
      '/data/exports',
      'Change…',
      'Import',
      'Keep the original file',
      'Stores a copy of the imported PDF or ZIP with the resume.',
      'Supported files',
      'PDF with a text layer, DOCX, plain text, LinkedIn data ZIP, JSON backups.',
      'No scans (OCR) yet',
    ]) {
      expect(find.text(text), findsOneWidget, reason: text);
    }
    // The pane's title and its entry in the sidebar.
    expect(find.text('Import & export'), findsNWidgets(2));
    await closeApp(tester);
  });

  testWidgets('the file name template is a setting as it is typed and reaches '
      'the library', (tester) async {
    final core = FakeResumeCore();
    final container = await _pump(tester, core, FakeSettingsPicker());
    final field = find.descendant(
      of: find.byType(RgTextField),
      matching: find.byType(EditableText),
    );
    expect(
      tester.widget<EditableText>(field).controller.text,
      '{name} – {version}.pdf',
    );
    await tester.enterText(field, '{name} {language}.pdf');
    await settle(tester);
    expect(
      settingsOf(container).export_.fileNameTemplate,
      '{name} {language}.pdf',
    );
    expect(
      core.library.appliedSettings.last.export_.fileNameTemplate,
      '{name} {language}.pdf',
    );
    await closeApp(tester);
  });

  testWidgets('structured data, links and keeping the original reach the '
      'library', (tester) async {
    final core = FakeResumeCore();
    await _pump(tester, core, FakeSettingsPicker());
    final switches = find.byType(RgSwitch);
    expect(switches, findsNWidgets(3));
    await tester.tap(switches.at(0));
    await tester.tap(switches.at(1));
    await tester.tap(switches.at(2));
    await settle(tester);
    final applied = core.library.appliedSettings.last;
    expect(
      (
        applied.export_.embedStructuredData,
        applied.export_.clickableLinks,
        applied.import_.keepOriginal,
      ),
      (false, false, true),
    );
    await closeApp(tester);
  });

  testWidgets('Save PDFs to chooses a folder, shows it and can go back to '
      'the default', (tester) async {
    final picker = FakeSettingsPicker()..folder = '/Users/ada/Resumes';
    final container = await _pump(tester, FakeResumeCore(), picker);
    await tester.tap(find.text('Change…'));
    await settle(tester);
    expect(picker.openedAt, ['/data/exports']);
    expect(settingsOf(container).export_.pdfFolder, '/Users/ada/Resumes');
    expect(find.text('/Users/ada/Resumes'), findsOneWidget);

    await tester.tap(find.text('Use default'));
    await settle(tester);
    expect(settingsOf(container).export_.pdfFolder, isNull);
    expect(find.text('/data/exports'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('Export PDF in the editor writes into the chosen folder', (
    tester,
  ) async {
    final core = FakeResumeCore();
    core.settings = core.settings.copyWithPdfFolder('/pdfs');
    await pumpApp(tester, core);
    await tester.tap(find.text('Export PDF'));
    await settle(tester);
    expect(core.session.calls, contains('exportPdf /pdfs'));
    await closeApp(tester);
  });

  testWidgets('exporting from the library writes into the chosen folder', (
    tester,
  ) async {
    final core = FakeResumeCore();
    core.settings = core.settings.copyWithPdfFolder('/pdfs');
    final revealed = <String>[];
    await pumpApp(
      tester,
      core,
      start: const LibraryRoute(),
      revealed: revealed,
    );
    await pressCommand(tester, LogicalKeyboardKey.keyE);
    await settle(tester);
    await tester.tap(find.text(revealLabel));
    await settle(tester);
    expect(revealed, ['/pdfs/Alex Morgan.pdf']);
    await closeApp(tester);
  });
}
