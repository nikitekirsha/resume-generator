import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/library/controller/library_controller.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/shell/app_shell.dart';

/// Pumps until [done] holds; fails after [timeout].
Future<void> pumpUntil(
  WidgetTester tester,
  bool Function() done, {
  Duration timeout = const Duration(seconds: 30),
  String reason = 'the condition',
}) async {
  final deadline = DateTime.now().add(timeout);
  while (!done()) {
    if (DateTime.now().isAfter(deadline)) {
      fail('Timed out waiting for $reason.');
    }
    await tester.pump(const Duration(milliseconds: 100));
  }
}

/// The application starts on the library: waits for it and opens its first resume in the editor.
Future<void> openFirstResume(WidgetTester tester) async {
  await pumpUntil(
    tester,
    () => find.byType(AppShell).evaluate().isNotEmpty,
    reason: 'the application window',
  );
  final container = ProviderScope.containerOf(
    tester.element(find.byType(AppShell)),
  );
  await pumpUntil(
    tester,
    () => container.read(libraryControllerProvider).value != null,
    reason: 'the library',
  );
  final id = container
      .read(libraryControllerProvider)
      .requireValue
      .entries
      .first
      .id!;
  await container.read(navigationProvider).openResume(id);
  await tester.pump();
}
