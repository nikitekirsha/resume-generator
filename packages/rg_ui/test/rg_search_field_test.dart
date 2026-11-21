import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/overlay_app.dart';
import 'support/pump_component.dart';

void main() {
  late TextEditingController controller;

  setUp(() => controller = TextEditingController());
  tearDown(() => controller.dispose());

  const shortcut = RgKeyCombo('K', command: true);

  Widget wide(Widget child, {double width = 320}) => Align(
    alignment: Alignment.topLeft,
    child: SizedBox(width: width, child: child),
  );

  Finder box() => find
      .descendant(
        of: find.byType(RgSearchField),
        matching: find.byType(Container),
      )
      .first;

  testWidgets('typing updates the controller and calls onChanged', (
    tester,
  ) async {
    final changes = <String>[];
    await tester.pumpWidget(
      overlayApp(
        wide(
          RgSearchField(
            controller: controller,
            placeholder: 'Search resumes',
            onChanged: changes.add,
          ),
        ),
      ),
    );
    await tester.enterText(find.byType(EditableText), 'data');
    expect(controller.text, 'data');
    expect(changes, ['data']);
  });

  testWidgets('Return submits the query', (tester) async {
    final submitted = <String>[];
    await tester.pumpWidget(
      overlayApp(
        wide(RgSearchField(controller: controller, onSubmitted: submitted.add)),
      ),
    );
    await tester.enterText(find.byType(EditableText), 'data');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    expect(submitted, ['data']);
  });

  testWidgets('the placeholder shows while empty and hides after typing', (
    tester,
  ) async {
    await tester.pumpWidget(
      overlayApp(
        wide(RgSearchField(controller: controller, placeholder: 'Search')),
      ),
    );
    expect(find.text('Search'), findsOneWidget);
    controller.text = 'a';
    await tester.pump();
    expect(find.text('Search'), findsNothing);
  });

  testWidgets('the box is 28 px high with a subtle border and 6 px radius', (
    tester,
  ) async {
    await tester.pumpWidget(
      overlayApp(wide(RgSearchField(controller: controller))),
    );
    expect(tester.getSize(box()).height, 28);
    final decoration =
        tester.widget<Container>(box()).decoration! as BoxDecoration;
    expect((decoration.border! as Border).top.color, RgColors.borderSubtle);
    expect(decoration.borderRadius, RgRadii.control);
  });

  testWidgets('the shortcut hint shows one chip per key', (tester) async {
    await tester.pumpWidget(
      overlayApp(
        wide(RgSearchField(controller: controller, shortcut: shortcut)),
      ),
    );
    expect(find.byType(RgShortcut), findsOneWidget);
    expect(find.byType(RgKbd), findsNWidgets(2));
  });

  testWidgets('the trigger calls onPressed on click', (tester) async {
    var pressed = 0;
    await pumpComponent(
      tester,
      SizedBox(
        width: 320,
        child: RgSearchField.trigger(
          placeholder: 'Search or run a command',
          shortcut: shortcut,
          onPressed: () => pressed++,
        ),
      ),
    );
    await tester.tap(find.byType(RgSearchField));
    expect(pressed, 1);
    expect(find.byType(EditableText), findsNothing);
  });

  testWidgets('Return and Space activate the focused trigger', (tester) async {
    var pressed = 0;
    await pumpComponent(
      tester,
      SizedBox(
        width: 320,
        child: RgSearchField.trigger(
          placeholder: 'Search',
          onPressed: () => pressed++,
        ),
      ),
    );
    await focusControl(tester, find.byType(RgSearchField));
    await pressKey(tester, LogicalKeyboardKey.enter);
    await pressKey(tester, LogicalKeyboardKey.space);
    expect(pressed, 2);
  });

  testWidgets('a disabled trigger ignores clicks', (tester) async {
    await pumpComponent(
      tester,
      const SizedBox(
        width: 320,
        child: RgSearchField.trigger(placeholder: 'Search', onPressed: null),
      ),
    );
    await tester.tap(find.byType(RgSearchField));
    expect(tester.takeException(), isNull);
  });

  testWidgets('the trigger is announced as a button named by its placeholder', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    await pumpComponent(
      tester,
      SizedBox(
        width: 320,
        child: RgSearchField.trigger(
          placeholder: 'Search or run a command',
          onPressed: () {},
        ),
      ),
    );
    expect(
      tester.getSemantics(find.byType(RgSearchField)),
      matchesSemantics(
        label: 'Search or run a command\nSearch or run a command',
        isButton: true,
        isEnabled: true,
        hasEnabledState: true,
        isFocusable: true,
        hasTapAction: true,
        hasFocusAction: true,
      ),
    );
    handle.dispose();
  });

  testWidgets('search field variants match the design', (tester) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.macOS;
    addTearDown(() => debugDefaultTargetPlatformOverride = null);
    final focused = FocusNode();
    addTearDown(focused.dispose);
    final filled = TextEditingController(text: 'data engineer');
    final empty = TextEditingController();
    addTearDown(filled.dispose);
    addTearDown(empty.dispose);
    await expectOverlayGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(20),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 16,
          children: [
            SizedBox(
              width: 320,
              child: RgSearchField.trigger(
                placeholder: 'Search or run a command',
                shortcut: shortcut,
                onPressed: () {},
              ),
            ),
            SizedBox(
              width: 220,
              child: RgSearchField(
                controller: empty,
                placeholder: 'Search resumes',
              ),
            ),
            SizedBox(
              width: 220,
              child: RgSearchField(
                controller: filled,
                placeholder: 'Search resumes',
                focusNode: focused,
              ),
            ),
            SizedBox(
              width: 220,
              child: RgSearchField(
                controller: empty,
                placeholder: 'Search resumes',
                enabled: false,
              ),
            ),
          ],
        ),
      ),
      size: const Size(360, 220),
      name: 'search_field',
      prepare: () async => focused.requestFocus(),
    );
  });
}
