import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:path/path.dart' as p;
import 'package:resume_generator/app/data_folder.dart';

void main() {
  group('release builds use the application-support folder', () {
    test('on macOS it is under Library/Application Support', () {
      expect(
        DataFolder.applicationSupport('macos', {'HOME': '/Users/ada'}),
        '/Users/ada/Library/Application Support/Resume Generator',
      );
    });

    test('on Windows it is under APPDATA', () {
      expect(
        DataFolder.applicationSupport('windows', {
          'APPDATA': r'C:\Users\ada\AppData\Roaming',
        }),
        endsWith('Resume Generator'),
      );
    });

    test(
      'on Linux it follows XDG_DATA_HOME and falls back to ~/.local/share',
      () {
        expect(
          DataFolder.applicationSupport('linux', {'XDG_DATA_HOME': '/data'}),
          '/data/Resume Generator',
        );
        expect(
          DataFolder.applicationSupport('linux', {'HOME': '/home/ada'}),
          '/home/ada/.local/share/Resume Generator',
        );
      },
    );

    test('a missing home folder is an error, not a guess', () {
      expect(
        () => DataFolder.applicationSupport('macos', {}),
        throwsStateError,
      );
    });
  });

  group('debug builds use <repository>/.devdata', () {
    late Directory repository;

    setUp(() {
      repository = Directory.systemTemp.createTempSync('rg_repository');
      File(p.join(repository.path, 'core', 'Cargo.toml'))
        ..createSync(recursive: true)
        ..writeAsStringSync('');
      File(p.join(repository.path, 'apps', 'desktop', 'pubspec.yaml'))
        ..createSync(recursive: true)
        ..writeAsStringSync('');
    });

    tearDown(() => repository.deleteSync(recursive: true));

    test('found from the executable inside the build folder', () {
      final executable = p.join(
        repository.path,
        'apps',
        'desktop',
        'build',
        'macos',
        'Resume Generator.app',
      );
      expect(
        DataFolder.resolve(
          debug: true,
          executable: executable,
          workingDirectory: '/nowhere',
        ),
        p.join(repository.path, '.devdata'),
      );
    });

    test(
      'found from the working directory when the executable is elsewhere',
      () {
        expect(
          DataFolder.resolve(
            debug: true,
            executable: '/nowhere/app',
            workingDirectory: p.join(repository.path, 'apps', 'desktop'),
          ),
          p.join(repository.path, '.devdata'),
        );
      },
    );

    test(
      'outside a repository it is a temporary folder, never the real one',
      () {
        final folder = DataFolder.resolve(
          debug: true,
          executable: '/nowhere/app',
          workingDirectory: '/nowhere',
        );
        expect(folder, startsWith(Directory.systemTemp.path));
      },
    );
  });

  group('the settings file is hidden and stays in the application folder', () {
    test('in release builds it is .settings.json in the support folder', () {
      expect(
        DataFolder.settingsFile(
          debug: false,
          operatingSystem: 'macos',
          environment: {'HOME': '/Users/ada'},
        ),
        '/Users/ada/Library/Application Support/Resume Generator/.settings.json',
      );
    });

    test('in debug builds it is .settings.json in the development folder', () {
      final repository = Directory.systemTemp.createTempSync('rg-repo');
      addTearDown(() => repository.deleteSync(recursive: true));
      File(
        p.join(repository.path, 'core', 'Cargo.toml'),
      ).createSync(recursive: true);
      File(
        p.join(repository.path, 'apps', 'desktop', 'pubspec.yaml'),
      ).createSync(recursive: true);
      expect(
        DataFolder.settingsFile(
          debug: true,
          executable: '/nowhere/app',
          workingDirectory: p.join(repository.path, 'apps', 'desktop'),
        ),
        p.join(repository.path, '.devdata', '.settings.json'),
      );
    });

    test('backups never go inside the data folder', () {
      final backups = DataFolder.backupFolder(
        debug: false,
        operatingSystem: 'macos',
        environment: {'HOME': '/Users/ada'},
      );
      expect(
        backups,
        '/Users/ada/Library/Application Support/Resume Generator Backups',
      );
    });

    test(
      'on Windows and Linux the settings and the backups sit beside the data',
      () {
        final windows = {'APPDATA': r'C:\Users\ada\AppData\Roaming'};
        expect(
          DataFolder.settingsFile(
            debug: false,
            operatingSystem: 'windows',
            environment: windows,
          ),
          p.join(
            windows['APPDATA']!,
            'Resume Generator',
            DataFolder.settingsFileName,
          ),
        );
        expect(
          DataFolder.backupFolder(
            debug: false,
            operatingSystem: 'windows',
            environment: windows,
          ),
          p.join(windows['APPDATA']!, 'Resume Generator Backups'),
        );
        const linux = {'HOME': '/home/ada'};
        expect(
          DataFolder.settingsFile(
            debug: false,
            operatingSystem: 'linux',
            environment: linux,
          ),
          p.join(
            '/home/ada/.local/share',
            'Resume Generator',
            DataFolder.settingsFileName,
          ),
        );
        expect(
          DataFolder.backupFolder(
            debug: false,
            operatingSystem: 'linux',
            environment: linux,
          ),
          p.join('/home/ada/.local/share', 'Resume Generator Backups'),
        );
      },
    );
  });
}
