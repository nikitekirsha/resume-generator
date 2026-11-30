import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/golden.dart';
import 'support/pump_component.dart';

void main() {
  testWidgets('clicking the close button calls onRemove', (tester) async {
    var removed = 0;
    await pumpComponent(
      tester,
      RgTag(label: 'Dart', onRemove: () => removed++),
    );
    await tester.tap(find.byType(RgPressable));
    expect(removed, 1);
  });

  testWidgets('clicking the label of a default tag does not remove it', (
    tester,
  ) async {
    var removed = 0;
    await pumpComponent(
      tester,
      RgTag(label: 'Dart', onRemove: () => removed++),
    );
    await tester.tap(find.text('Dart'));
    expect(removed, 0);
  });

  testWidgets('Return and Space remove the tag from the focused close button', (
    tester,
  ) async {
    var removed = 0;
    await pumpComponent(
      tester,
      RgTag(label: 'Dart', onRemove: () => removed++),
    );
    await focusControl(tester, find.byType(RgTag));
    await pressKey(tester, LogicalKeyboardKey.enter);
    await pressKey(tester, LogicalKeyboardKey.space);
    expect(removed, 2);
  });

  testWidgets('the close button is named after the tag', (tester) async {
    final handle = tester.ensureSemantics();
    await pumpComponent(tester, RgTag(label: 'Dart', onRemove: () {}));
    expect(find.bySemanticsLabel('Remove Dart'), findsOneWidget);
    handle.dispose();
  });

  testWidgets('the cross of a suggestion calls onDismiss and not onPressed', (
    tester,
  ) async {
    var pressed = 0;
    var dismissed = 0;
    await pumpComponent(
      tester,
      RgTag.suggestion(
        label: 'Terraform',
        onPressed: () => pressed++,
        onDismiss: () => dismissed++,
        dismissLabel: 'Do not count this word',
      ),
    );
    await tester.tap(find.bySemanticsLabel('Do not count this word'));
    expect(dismissed, 1);
    expect(pressed, 0);
  });

  testWidgets('a suggestion with only a cross is not dimmed', (tester) async {
    await pumpComponent(
      tester,
      RgTag.suggestion(label: 'Terraform', onPressed: null, onDismiss: () {}),
    );
    final text = tester.widget<Text>(find.text('Terraform'));
    expect(text.style?.color, RgColors.textSecondary);
  });

  testWidgets('a click on a suggestion calls onPressed', (tester) async {
    var count = 0;
    await pumpComponent(
      tester,
      RgTag.suggestion(label: 'Rust', onPressed: () => count++),
    );
    await tester.tap(find.byType(RgTag));
    expect(count, 1);
  });

  testWidgets('Return and Space activate a focused suggestion', (tester) async {
    var count = 0;
    await pumpComponent(
      tester,
      RgTag.suggestion(label: 'Rust', onPressed: () => count++),
    );
    await focusControl(tester, find.byType(RgTag));
    await pressKey(tester, LogicalKeyboardKey.enter);
    await pressKey(tester, LogicalKeyboardKey.space);
    expect(count, 2);
  });

  testWidgets('a disabled suggestion ignores clicks', (tester) async {
    await pumpComponent(
      tester,
      const RgTag.suggestion(label: 'Rust', onPressed: null),
    );
    await tester.tap(find.byType(RgTag));
    expect(tester.takeException(), isNull);
  });

  testWidgets('tags are 22 high', (tester) async {
    await pumpComponent(tester, RgTag(label: 'Dart', onRemove: () {}));
    expect(tester.getSize(find.byType(RgTag)).height, 22);
    await pumpComponent(
      tester,
      RgTag.suggestion(label: 'Dart', onPressed: () {}),
    );
    expect(tester.getSize(find.byType(RgTag)).height, 22);
  });

  testWidgets('tag variants match the design set', (tester) async {
    await expectGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(20),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 35,
          children: [
            RgTag(label: 'Tag', onRemove: () {}),
            RgTag.suggestion(label: 'Tag', onPressed: () {}),
            const RgTag.suggestion(label: 'Tag', onPressed: null),
          ],
        ),
      ),
      size: const Size(300, 62),
      name: 'tag',
    );
  });
}
