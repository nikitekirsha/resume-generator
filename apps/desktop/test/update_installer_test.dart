import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:path/path.dart' as p;
import 'package:resume_generator/features/update/controller/update_installer.dart';

import 'support/fake_update.dart';

void main() {
  late Directory folder;
  late FakeUpdateProcesses processes;

  setUp(() {
    folder = Directory.systemTemp.createTempSync('rg_install');
    addTearDown(() => folder.deleteSync(recursive: true));
    processes = FakeUpdateProcesses();
  });

  String touch(String relative) {
    final file = File(p.join(folder.path, relative))
      ..createSync(recursive: true);
    return file.path;
  }

  PlatformUpdateInstaller installer(
    String system, {
    required String executable,
    Map<String, String> environment = const {},
  }) => PlatformUpdateInstaller(
    operatingSystem: system,
    executable: executable,
    processId: 4242,
    environment: environment,
    processes: processes,
  );

  group('on macOS', () {
    test(
      'a bundle in a writable folder is swapped after this process quits',
      () async {
        final image = touch('download/Resume-Generator-1.1.0-macos.dmg');
        final bundle = p.join(
          folder.path,
          'Applications',
          'Resume Generator.app',
        );
        final executable = touch(
          'Applications/Resume Generator.app/Contents/MacOS/resume_generator',
        );

        final outcome = await installer(
          'macos',
          executable: executable,
        ).install(image);

        expect(outcome, isA<InstallRestarts>());
        expect(processes.runs.map((run) => run.first), [
          'hdiutil',
          'ditto',
          'hdiutil',
        ]);
        expect(processes.runs.last.take(2), ['hdiutil', 'detach']);
        final helper = processes.started.single;
        expect(helper.executable, '/bin/sh');
        expect(helper.arguments.sublist(2), [
          'sh',
          '4242',
          bundle,
          p.join(folder.path, 'Applications', '.Resume Generator.app.update'),
        ]);
        expect(helper.arguments[1], contains('kill -0'));
        expect(helper.arguments[1], contains('open "\$2"'));
      },
    );

    test(
      'a bundle in a folder that cannot be written opens the image',
      () async {
        final image = touch('download/Resume-Generator-1.1.0-macos.dmg');
        final executable = touch(
          'Applications/Resume Generator.app/Contents/MacOS/resume_generator',
        );
        final applications = Directory(p.join(folder.path, 'Applications'));
        Process.runSync('chmod', ['555', applications.path]);
        addTearDown(() => Process.runSync('chmod', ['755', applications.path]));

        final outcome = await installer(
          'macos',
          executable: executable,
        ).install(image);

        expect(outcome, isA<InstallByHand>());
        expect(processes.runs, [
          ['open', image],
        ]);
        expect(processes.started, isEmpty);
      },
    );

    test('a failing mount opens the image and says what to do', () async {
      final image = touch('download/Resume-Generator-1.1.0-macos.dmg');
      final executable = touch(
        'Applications/Resume Generator.app/Contents/MacOS/resume_generator',
      );
      processes.failing.add('hdiutil');

      final outcome = await installer(
        'macos',
        executable: executable,
      ).install(image);

      expect(
        (outcome as InstallByHand).instructions,
        contains('Drag Resume Generator to Applications'),
      );
      expect(processes.runs.last, ['open', image]);
      expect(processes.started, isEmpty);
    });
  });

  group('on Windows', () {
    test(
      'an installed copy runs the installer silently for the user',
      () async {
        final package = touch('download/setup.exe');
        final executable = touch(
          'Programs/Resume Generator/resume_generator.exe',
        );
        touch('Programs/Resume Generator/unins000.exe');

        final outcome = await installer(
          'windows',
          executable: executable,
        ).install(package);

        expect(outcome, isA<InstallRestarts>());
        final started = processes.started.single;
        expect(started.executable, package);
        expect(
          started.arguments,
          containsAll(['/VERYSILENT', '/CLOSEAPPLICATIONS', '/RELAUNCH=1']),
        );
      },
    );

    test('a portable copy only opens the installer', () async {
      final package = touch('download/setup.exe');
      final executable = touch('Portable/resume_generator.exe');

      final outcome = await installer(
        'windows',
        executable: executable,
      ).install(package);

      expect((outcome as InstallByHand).instructions, contains('portable'));
      expect(processes.started.single.executable, 'cmd');
    });
  });

  group('on Linux', () {
    test('the running AppImage is replaced and started again', () async {
      final package = touch('download/new.AppImage');
      File(package).writeAsStringSync('new');
      final running = touch('apps/Resume-Generator.AppImage');
      File(running).writeAsStringSync('old');

      final outcome = await installer(
        'linux',
        executable: '/tmp/.mount_x/usr/bin/resume_generator',
        environment: {
          'APPIMAGE': running,
          'APPDIR': '/tmp/.mount_x',
          'HOME': '/home/ada',
        },
      ).install(package);

      expect(outcome, isA<InstallRestarts>());
      expect(File(running).readAsStringSync(), 'new');
      expect(File('$running.update').existsSync(), isFalse);
      final started = processes.started.single;
      expect(started.executable, running);
      expect(started.environment, {'HOME': '/home/ada'});
    });

    test('without an AppImage the new file is only made executable', () async {
      final package = touch('download/new.AppImage');

      final outcome = await installer(
        'linux',
        executable: '/opt/app/resume_generator',
      ).install(package);

      expect((outcome as InstallByHand).instructions, contains('Run it'));
      expect(processes.runs.first, ['chmod', '755', package]);
      expect(processes.runs.last, ['xdg-open', p.dirname(package)]);
      expect(processes.started, isEmpty);
    });
  });
}
