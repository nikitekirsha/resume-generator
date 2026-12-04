import 'dart:async';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../../tools/ci/golden_comparator.dart';

const _families = {
  'packages/rg_ui/Inter': [
    'Inter-Regular.ttf',
    'Inter-Medium.ttf',
    'Inter-SemiBold.ttf',
    'Inter-Bold.ttf',
  ],
  'packages/rg_ui/JetBrains Mono': [
    'JetBrainsMono-Regular.ttf',
    'JetBrainsMono-Bold.ttf',
  ],
};

/// Loads the bundled fonts so goldens show real glyphs instead of boxes.
Future<void> testExecutable(FutureOr<void> Function() testMain) async {
  TestWidgetsFlutterBinding.ensureInitialized();
  goldensCountOnMacosOnly();
  for (final MapEntry(key: family, value: files) in _families.entries) {
    final loader = FontLoader(family);
    for (final file in files) {
      final bytes = await File('fonts/$file').readAsBytes();
      loader.addFont(Future.value(ByteData.view(bytes.buffer)));
    }
    await loader.load();
  }
  await testMain();
}
