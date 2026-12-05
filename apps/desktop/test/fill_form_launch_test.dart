import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/app/launch_mode.dart';
import 'package:resume_generator/features/fill_form/controller/fill_form_instances.dart';
import 'package:resume_generator/features/fill_form/controller/fill_form_launcher.dart';
import 'package:resume_generator/features/fill_form/model/fill_form_launch.dart';

import 'support/fake_fill_form.dart';

const FillFormLaunch _launch = FillFormLaunch(
  resumeId: 'resume000001',
  folder: '/data folder',
  versionId: 'version00001',
  language: 'de',
  interfaceLanguage: 'fr',
);

void main() {
  group('the command line', () {
    test('no arguments start the main window', () {
      expect(LaunchMode.parse(const []), isA<MainWindowLaunch>());
    });

    test('arguments the system adds are skipped', () {
      expect(
        LaunchMode.parse(const ['-NSDocumentRevisionsDebugMode', 'YES']),
        isA<MainWindowLaunch>(),
      );
    });

    test('--fill-form with --folder starts the Fill a form window', () {
      final mode = LaunchMode.parse(const [
        '--fill-form',
        'resume000001',
        '--folder',
        '/data',
      ]);
      expect(mode, isA<FillFormMode>());
      expect(
        (mode as FillFormMode).launch,
        const FillFormLaunch(resumeId: 'resume000001', folder: '/data'),
      );
    });

    test('the version, the language and the interface language are read when given', () {
      final mode = LaunchMode.parse(_launch.arguments);
      expect((mode as FillFormMode).launch, _launch);
    });

    test('--fill-form without --folder is an error', () {
      expect(
        LaunchMode.parse(const ['--fill-form', 'resume000001']),
        isA<LaunchError>(),
      );
    });

    test('a flag without its value is an error', () {
      expect(
        LaunchMode.parse(const ['--folder', '/data', '--fill-form']),
        isA<LaunchError>(),
      );
    });
  });

  group('the arguments carry the data folder of each platform whole', () {
    for (final folder in [
      '/Users/ada/Library/Application Support/Resume Generator',
      r'C:\Users\ada\AppData\Roaming\Resume Generator',
      '/home/ada/.local/share/Resume Generator',
    ]) {
      test(folder, () {
        final launch = FillFormLaunch(resumeId: 'resume000001', folder: folder);

        final mode = LaunchMode.parse(launch.arguments);

        expect((mode as FillFormMode).launch.folder, folder);
        expect(launch.arguments, contains(folder));
      });
    }
  });

  group('the launcher', () {
    late FakeFillFormInstances instances;
    late List<(String, List<String>, ProcessStartMode?)> started;
    late FillFormLauncher launcher;

    setUp(() {
      instances = FakeFillFormInstances();
      started = [];
      launcher = FillFormLauncher(
        executable: '/app/resume-generator',
        instances: instances,
        start: (executable, arguments, {mode = ProcessStartMode.normal}) async {
          started.add((executable, arguments, mode));
          throw const ProcessException('x', [], 'unused', 0);
        },
      );
    });

    test(
      'starts this application with the window arguments, detached',
      () async {
        final opening = await launcher.open(_launch);

        expect(
          opening,
          FillFormOpening.failed,
          reason: 'the fake cannot start',
        );
        expect(started, hasLength(1));
        expect(started.single.$1, '/app/resume-generator');
        expect(started.single.$2, _launch.arguments);
        expect(started.single.$3, ProcessStartMode.detached);
      },
    );

    test('reports a started window', () async {
      launcher = FillFormLauncher(
        executable: '/app',
        instances: instances,
        start: (
          executable,
          arguments, {
          mode = ProcessStartMode.normal,
        }) async => _FakeProcess(),
      );
      expect(await launcher.open(_launch), FillFormOpening.started);
    });

    test(
      'a resume that has a window brings it to the front and starts nothing',
      () async {
        instances.open.add('resume000001');

        expect(await launcher.open(_launch), FillFormOpening.broughtToFront);
        expect(instances.asked, ['resume000001']);
        expect(started, isEmpty);
      },
    );

    test(
      'a window that does not answer is reported and nothing is started',
      () async {
        instances.open.add('resume000001');
        instances.answers = false;

        expect(await launcher.open(_launch), FillFormOpening.alreadyOpen);
        expect(started, isEmpty);
      },
    );

    test('another resume gets its own window', () async {
      instances.open.add('resume000002');

      await launcher.open(_launch);

      expect(started, hasLength(1));
      expect(instances.asked, isEmpty);
    });
  });

  group('the files that find windows', () {
    late Directory folder;
    late FileFillFormInstances instances;

    setUp(() {
      folder = Directory.systemTemp.createTempSync('fill-form-instances');
      addTearDown(() => folder.deleteSync(recursive: true));
      instances = FileFillFormInstances(
        folder: folder,
        timeout: const Duration(milliseconds: 300),
        interval: const Duration(milliseconds: 20),
      );
    });

    test('a window finds the request and forgets it', () async {
      expect(await instances.take('r1'), isFalse);

      final asking = instances.ask('r1');
      await Future<void>.delayed(const Duration(milliseconds: 60));
      expect(await instances.take('r1'), isTrue);

      expect(await asking, isTrue);
      expect(await instances.take('r1'), isFalse);
    });

    test('a request nobody answers is withdrawn', () async {
      expect(await instances.ask('r1'), isFalse);
      expect(await instances.take('r1'), isFalse);
    });

    test('a resume without a window is not open', () async {
      expect(await instances.isOpen('r1'), isFalse);
    });
  });
}

class _FakeProcess implements Process {
  @override
  dynamic noSuchMethod(Invocation invocation) => null;
}
