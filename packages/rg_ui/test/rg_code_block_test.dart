import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/pump_component.dart';

void main() {
  const command = 'claude mcp add resume-generator -- resume-generator mcp';

  Widget block(
    String text, {
    Duration copiedFor = const Duration(seconds: 1),
  }) => SizedBox(
    width: 692,
    child: RgCodeBlock(text: text, copiedFor: copiedFor),
  );

  late List<String> clipboard;

  setUp(() {
    clipboard = [];
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.platform, (call) async {
          if (call.method == 'Clipboard.setData') {
            clipboard.add((call.arguments as Map)['text'] as String);
          }
          return null;
        });
  });

  tearDown(() {
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.platform, null);
  });

  testWidgets('the text is shown in the code face', (tester) async {
    await pumpComponent(tester, block(command));
    final text = tester.widget<Text>(find.text(command));
    expect(text.style!.fontFamily, contains('JetBrains Mono'));
    expect(text.style!.color, RgColors.textPrimary);
  });

  testWidgets('a one-line block is 50 px high', (tester) async {
    await pumpComponent(tester, block(command));
    expect(tester.getSize(find.byType(RgCodeBlock)).height, 50);
  });

  testWidgets('Copy puts the whole text on the clipboard', (tester) async {
    const json = '{\n  "command": "resume-generator"\n}';
    await pumpComponent(tester, block(json));
    await tester.tap(find.text('Copy'));
    await tester.pump();
    expect(clipboard, [json]);
  });

  testWidgets('the button reads Copied for a moment after a copy', (
    tester,
  ) async {
    await pumpComponent(tester, block(command));
    await tester.tap(find.text('Copy'));
    await tester.pump();
    expect(find.text('Copied'), findsOneWidget);
    expect(find.text('Copy'), findsNothing);
    await tester.pump(const Duration(seconds: 2));
    expect(find.text('Copy'), findsOneWidget);
  });

  testWidgets('the block is reachable with the keyboard', (tester) async {
    await pumpComponent(tester, block(command));
    await focusPressableOf(tester, find.text('Copy'));
    await pressKey(tester, LogicalKeyboardKey.enter);
    await tester.pump();
    expect(clipboard, [command]);
  });
}
