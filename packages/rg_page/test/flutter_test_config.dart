import 'dart:async';

import '../../../tools/ci/golden_comparator.dart';

/// Makes the goldens of this package count on macOS only.
Future<void> testExecutable(FutureOr<void> Function() testMain) async {
  goldensCountOnMacosOnly();
  await testMain();
}
