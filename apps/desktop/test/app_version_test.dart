import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/app/app_version.dart';
import 'package:resume_generator/app/display_path.dart';

void main() {
  test('the version in the settings is the version of the package', () {
    final pubspec = File('pubspec.yaml').readAsStringSync();
    final version = RegExp(
      r'^version:\s*([^\s+]+)',
      multiLine: true,
    ).firstMatch(pubspec)!.group(1);
    expect(appVersion, version);
  });

  test('a path inside the home folder is written with a tilde', () {
    expect(
      displayPath('/Users/ada/Documents/Resumes', home: '/Users/ada'),
      '~/Documents/Resumes',
    );
    expect(displayPath('/Users/ada', home: '/Users/ada'), '~');
    expect(displayPath('/data/exports', home: '/Users/ada'), '/data/exports');
    expect(displayPath('/Users/adam/x', home: '/Users/ada'), '/Users/adam/x');
  });

  test('on Windows a path is shown whole', () {
    expect(
      displayPath(
        r'C:\Users\ada\Documents\Resumes',
        home: r'C:\Users\ada',
        windows: true,
      ),
      r'C:\Users\ada\Documents\Resumes',
    );
  });
}
