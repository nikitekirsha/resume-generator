import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/app/fill_form_app.dart';
import 'package:resume_generator/features/fill_form/controller/fill_form_controller.dart';
import 'package:resume_generator/features/fill_form/controller/fill_form_window.dart';
import 'package:resume_generator/features/fill_form/model/fill_form_launch.dart';
import 'package:resume_generator/shell/window_chrome.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/fill_form.dart';

import 'support/clipboard_support.dart';
import 'support/fake_fill_form.dart';
import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';

const FillFormLaunch _launch = FillFormLaunch(
  resumeId: 'resume000001',
  folder: '/data',
  versionId: 'version00001',
);

class _Window {
  _Window(this.core, this.window, this.instances);

  final FakeResumeCore core;
  final FakeFillFormWindow window;
  final FakeFillFormInstances instances;

  FakeFillForm get form => core.library.fillForm;
}

Future<_Window> _pump(
  WidgetTester tester, {
  FakeFillForm? form,
  FillFormLaunch launch = _launch,
}) async {
  tester.view
    ..physicalSize = const Size(400, 760)
    ..devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final core = FakeResumeCore();
  if (form != null) core.library.fillForm = form;
  final shown = _Window(core, FakeFillFormWindow(), FakeFillFormInstances());
  await tester.pumpWidget(
    FillFormApp(
      launch: launch,
      core: core,
      instances: shown.instances,
      chrome: WindowChrome.macos,
      overrides: [fillFormWindowProvider.overrideWithValue(shown.window)],
    ),
  );
  await settle(tester);
  return shown;
}

FormFieldView _row(String label, String value) =>
    FormFieldView(label: label, display: value, value: value);

Finder _semantic(String label) => find.bySemanticsLabel(label);

Future<void> _checkOnce(WidgetTester tester) async {
  await tester.pump(fillFormCheckInterval);
  await settle(tester);
}

void main() {
  testWidgets(
    'the window lists the contact rows, the first job and the school',
    (tester) async {
      await _pump(tester);

      expect(find.text('Fill a form'), findsOneWidget);
      expect(find.text('CONTACT'), findsOneWidget);
      for (final text in [
        'First name',
        'Alex',
        'Last name',
        'Morgan',
        'Email',
        'alex.morgan@example.com',
        'Phone',
        '+49 1512 3456789',
        'Country code',
        '+49',
        'City',
        'Berlin',
      ]) {
        expect(find.text(text), findsOneWidget, reason: text);
      }
      expect(find.text('EXPERIENCE  ·  1 OF 3'), findsOneWidget);
      expect(find.text('Senior Data Engineer'), findsOneWidget);
      expect(find.text('Northwind Logistics'), findsOneWidget);
      expect(find.text('03 / 2021'), findsOneWidget);
      expect(find.text('3 bullets, as plain lines'), findsOneWidget);
      expect(
        find.text('Data Engineer'),
        findsNothing,
        reason: 'the second job',
      );
      expect(
        find.text('EDUCATION'),
        findsOneWidget,
        reason: 'one school: no pager',
      );
      expect(find.text('BSc Computer Science'), findsOneWidget);
      await closeApp(tester);
    },
  );

  testWidgets('the window starts on the version it was asked for', (
    tester,
  ) async {
    final shown = await _pump(tester);
    expect(shown.form.fieldReads.first, ('version00001', null));
    await closeApp(tester);
  });

  testWidgets(
    'the window starts on the first version when none was asked for',
    (tester) async {
      final shown = await _pump(
        tester,
        launch: const FillFormLaunch(resumeId: 'resume000001', folder: '/data'),
      );
      expect(shown.form.fieldReads.first, ('version00001', null));
      await closeApp(tester);
    },
  );

  testWidgets('the language the editor had open is the language listed', (
    tester,
  ) async {
    final shown = await _pump(
      tester,
      launch: const FillFormLaunch(
        resumeId: 'resume000001',
        folder: '/data',
        language: 'de',
      ),
    );
    expect(shown.form.fieldReads.first.$2, 'de');
    await closeApp(tester);
  });

  testWidgets('the library is read without an editing session', (tester) async {
    final shown = await _pump(tester);
    expect(shown.core.openedFolders, ['/data']);
    expect(shown.core.library.openedFillForms, ['resume000001']);
    expect(shown.core.library.openedSessions, isEmpty);
    expect(shown.core.library.calls, isEmpty);
    expect(shown.core.library.appliedSettings, isEmpty);
    await closeApp(tester);
  });

  testWidgets(
    'clicking a value copies it and the row says Copied for a moment',
    (tester) async {
      final copied = collectClipboard();
      await _pump(tester);

      await tester.tap(find.text('alex.morgan@example.com'));
      await settle(tester);
      expect(copied, ['alex.morgan@example.com']);
      expect(find.text('Copied'), findsOneWidget);

      await tester.pump(fillFormCopiedFor);
      await settle(tester);
      expect(find.text('Copied'), findsNothing);
      await closeApp(tester);
    },
  );

  testWidgets('the description copies the bullets one per line', (
    tester,
  ) async {
    final copied = collectClipboard();
    await _pump(tester);

    await tester.tap(find.text('3 bullets, as plain lines'));
    await settle(tester);

    expect(copied, [
      'Designed the shipment-tracking warehouse.\n'
          'Moved 40 nightly jobs to dbt.\n'
          'Led a team of four.',
    ]);
    await closeApp(tester);
  });

  testWidgets('copying another value moves Copied to its row', (tester) async {
    final copied = collectClipboard();
    await _pump(tester);

    await tester.tap(find.text('Alex'));
    await settle(tester);
    await tester.tap(find.text('Berlin'));
    await settle(tester);

    expect(copied, ['Alex', 'Berlin']);
    expect(find.text('Copied'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets(
    'the arrows of Experience page through the jobs and stop at the ends',
    (tester) async {
      final handle = tester.ensureSemantics();
      await _pump(tester);
      final previous = _semantic('Previous experience');
      final next = _semantic('Next experience');

      await tester.tap(previous, warnIfMissed: false);
      await settle(tester);
      expect(
        find.text('EXPERIENCE  ·  1 OF 3'),
        findsOneWidget,
        reason: 'first',
      );

      await tester.tap(next);
      await settle(tester);
      expect(find.text('EXPERIENCE  ·  2 OF 3'), findsOneWidget);
      expect(find.text('Data Engineer'), findsOneWidget);
      expect(find.text('Clinic Labs'), findsOneWidget);
      expect(find.text('06 / 2018'), findsOneWidget);
      expect(find.text('Senior Data Engineer'), findsNothing);

      await tester.tap(next);
      await settle(tester);
      expect(find.text('EXPERIENCE  ·  3 OF 3'), findsOneWidget);
      expect(find.text('Brightpath'), findsOneWidget);

      await tester.tap(next, warnIfMissed: false);
      await settle(tester);
      expect(
        find.text('EXPERIENCE  ·  3 OF 3'),
        findsOneWidget,
        reason: 'last',
      );

      await tester.tap(previous);
      await settle(tester);
      expect(find.text('EXPERIENCE  ·  2 OF 3'), findsOneWidget);
      handle.dispose();
      await closeApp(tester);
    },
  );

  testWidgets('the copied value is that of the job on the page', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    final copied = collectClipboard();
    await _pump(tester);

    await tester.tap(_semantic('Next experience'));
    await settle(tester);
    await tester.tap(find.text('Clinic Labs'));
    await settle(tester);

    expect(copied, ['Clinic Labs']);
    handle.dispose();
    await closeApp(tester);
  });

  testWidgets('Education pages through the schools like Experience', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    final form = FakeFillForm(
      fieldsOf: (_, _) {
        final base = designFields();
        return FormFieldsView(
          contact: base.contact,
          jobs: const [],
          schools: [
            ...base.schools,
            [_row('Degree', 'Abitur'), _row('School', 'Gymnasium Mitte')],
          ],
          text: '',
        );
      },
    );
    await _pump(tester, form: form);

    expect(find.text('EXPERIENCE'), findsNothing, reason: 'no jobs, no group');
    expect(find.text('EDUCATION  ·  1 OF 2'), findsOneWidget);
    await tester.tap(_semantic('Next education'));
    await settle(tester);
    expect(find.text('EDUCATION  ·  2 OF 2'), findsOneWidget);
    expect(find.text('Gymnasium Mitte'), findsOneWidget);
    expect(find.text('Technical University of Berlin'), findsNothing);
    handle.dispose();
    await closeApp(tester);
  });

  testWidgets('choosing a version lists its fields from the first job', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    final form = FakeFillForm(
      fieldsOf: (version, _) => version == 'version00002'
          ? FormFieldsView(
              contact: [_row('First name', 'Alexandra')],
              jobs: [
                [_row('Job title', 'Founding Engineer')],
              ],
              schools: const [],
              text: 'startup text',
            )
          : designFields(),
    );
    await _pump(tester, form: form);
    await tester.tap(_semantic('Next experience'));
    await settle(tester);

    await tester.tap(find.text('Senior'));
    await settle(tester);
    await tester.tap(find.text('Startup'));
    await settle(tester);

    expect(form.fieldReads.last.$1, 'version00002');
    expect(find.text('Alexandra'), findsOneWidget);
    expect(find.text('Founding Engineer'), findsOneWidget);
    expect(
      find.text('EXPERIENCE'),
      findsOneWidget,
      reason: 'one job: no pager',
    );
    expect(find.text('EDUCATION'), findsNothing);
    handle.dispose();
    await closeApp(tester);
  });

  testWidgets('Copy all as text copies the plain text of the version', (
    tester,
  ) async {
    final copied = collectClipboard();
    await _pump(tester);

    await tester.tap(find.text('Copy all as text'));
    await settle(tester);

    expect(copied, [designFields().text]);
    expect(find.text('Copied'), findsOneWidget);
    expect(find.text('Copy all as text'), findsNothing);

    await tester.pump(fillFormCopiedFor);
    await settle(tester);
    expect(find.text('Copy all as text'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets(
    'Keep on top starts on and tells the window when it is switched',
    (tester) async {
      final shown = await _pump(tester);
      expect(
        shown.window.alwaysOnTop,
        isEmpty,
        reason: 'the window starts on top',
      );

      await tester.tap(find.text('Keep on top'));
      await settle(tester);
      await tester.tap(find.text('Keep on top'));
      await settle(tester);

      expect(shown.window.alwaysOnTop, [false, true]);
      await closeApp(tester);
    },
  );

  testWidgets('the window reads the resume again when its file changed', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    var name = 'Alex';
    final form = FakeFillForm(
      fieldsOf: (version, _) {
        final base = designFields();
        return FormFieldsView(
          contact: [_row('First name', name), ...base.contact.skip(1)],
          jobs: base.jobs,
          schools: base.schools,
          text: base.text,
        );
      },
    );
    await _pump(tester, form: form);
    await tester.tap(_semantic('Next experience'));
    await settle(tester);
    await tester.tap(_semantic('Next experience'));
    await settle(tester);

    await _checkOnce(tester);
    expect(find.text('Alex'), findsOneWidget, reason: 'nothing changed');
    final reads = form.fieldReads.length;

    name = 'Alexandra';
    form.changed = true;
    await _checkOnce(tester);

    expect(find.text('Alexandra'), findsOneWidget);
    expect(form.fieldReads.length, reads + 1);
    expect(
      find.text('EXPERIENCE  ·  3 OF 3'),
      findsOneWidget,
      reason: 'the job on the page stays',
    );
    handle.dispose();
    await closeApp(tester);
  });

  testWidgets('a job the saved resume lost leaves the last one on the page', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    var jobs = 3;
    final form = FakeFillForm(
      fieldsOf: (_, _) {
        final base = designFields();
        return FormFieldsView(
          contact: base.contact,
          jobs: base.jobs.take(jobs).toList(),
          schools: base.schools,
          text: base.text,
        );
      },
    );
    await _pump(tester, form: form);
    await tester.tap(_semantic('Next experience'));
    await settle(tester);
    await tester.tap(_semantic('Next experience'));
    await settle(tester);

    jobs = 2;
    form.changed = true;
    await _checkOnce(tester);

    expect(find.text('EXPERIENCE  ·  2 OF 2'), findsOneWidget);
    handle.dispose();
    await closeApp(tester);
  });

  testWidgets(
    'the window does not read the fields again while the file is the same',
    (tester) async {
      final shown = await _pump(tester);
      final reads = shown.form.fieldReads.length;

      await _checkOnce(tester);
      await _checkOnce(tester);

      expect(shown.form.reloadChecks, 2);
      expect(shown.form.fieldReads.length, reads);
      await closeApp(tester);
    },
  );

  testWidgets('a request to come to the front brings the window forward', (
    tester,
  ) async {
    final shown = await _pump(tester);
    expect(shown.window.broughtToFront, 0);

    shown.instances.pending.add('resume000001');
    await _checkOnce(tester);

    expect(shown.window.broughtToFront, 1);
    await closeApp(tester);
  });

  testWidgets('a resume that cannot be read shows why', (tester) async {
    final form = FakeFillForm()
      ..failure = const BridgeError(
        kind: BridgeErrorKind.core,
        message: 'the file is damaged',
      );
    await _pump(tester, form: form);

    expect(find.textContaining('the file is damaged'), findsOneWidget);
    expect(find.text('Copy all as text'), findsNothing);
    await closeApp(tester);
  });

  testWidgets('a resume deleted while the window is open shows why', (
    tester,
  ) async {
    final shown = await _pump(tester);
    shown.form.failure = const BridgeError(
      kind: BridgeErrorKind.core,
      message: 'this resume is no longer where it was',
    );

    await _checkOnce(tester);

    expect(find.textContaining('no longer where it was'), findsOneWidget);
    await closeApp(tester);
  });
}
