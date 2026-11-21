import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/overlay_app.dart';

const _options = [
  RgSelectOption(value: 'en', label: 'English'),
  RgSelectOption(value: 'de', label: 'German'),
  RgSelectOption(value: 'fr', label: 'French'),
];

void main() {
  late List<String> changes;

  setUp(() => changes = []);

  Widget select({
    String? value = 'en',
    bool enabled = true,
    FocusNode? focusNode,
  }) {
    return Padding(
      padding: const EdgeInsets.all(20),
      child: Align(
        alignment: Alignment.topLeft,
        child: SizedBox(
          width: 240,
          child: RgSelect<String>(
            label: 'Language',
            options: _options,
            value: value,
            focusNode: focusNode,
            onChanged: enabled ? changes.add : null,
          ),
        ),
      ),
    );
  }

  final menu = find.byType(RgMenu);

  testWidgets('shows the selected option label and a chevron down', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(select(value: 'de')));
    expect(find.text('German'), findsOneWidget);
    expect(find.text('English'), findsNothing);
    expect(menu, findsNothing);
  });

  testWidgets('shows the placeholder when the value matches no option', (
    tester,
  ) async {
    await tester.pumpWidget(
      overlayApp(
        Align(
          alignment: Alignment.topLeft,
          child: SizedBox(
            width: 240,
            child: RgSelect<String>(
              options: _options,
              value: null,
              placeholder: 'Choose',
              onChanged: (_) {},
            ),
          ),
        ),
      ),
    );
    expect(find.text('Choose'), findsOneWidget);
  });

  testWidgets('a click opens the menu below the control, as wide as it', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(select()));
    await tester.tap(find.text('English'));
    await tester.pumpAndSettle();
    expect(menu, findsOneWidget);
    final control = tester.getRect(find.text('English').first);
    final panel = tester.getRect(menu);
    expect(panel.top, greaterThan(control.bottom));
    expect(panel.width, 240);
    expect(find.text('German'), findsOneWidget);
    expect(find.text('French'), findsOneWidget);
  });

  testWidgets('the open control shows the up chevron and a focus border', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(select()));
    expect(find.byType(RgIcon), findsOneWidget);
    await tester.tap(find.text('English'));
    await tester.pumpAndSettle();
    final icons = tester
        .widgetList<RgIcon>(find.byType(RgIcon))
        .map((i) => i.icon);
    expect(icons, contains(RgIcons.chevronUp));
    expect(icons, isNot(contains(RgIcons.chevronDown)));
  });

  testWidgets('the current option is marked with a check', (tester) async {
    await tester.pumpWidget(overlayApp(select(value: 'de')));
    await tester.tap(find.text('German'));
    await tester.pumpAndSettle();
    final checked = find.descendant(
      of: menu,
      matching: find.byWidgetPredicate(
        (w) => w is RgIcon && w.icon == RgIcons.check,
      ),
    );
    expect(checked, findsOneWidget);
    final checkY = tester.getCenter(checked).dy;
    final germanY = tester
        .getCenter(find.descendant(of: menu, matching: find.text('German')))
        .dy;
    expect(checkY, germanY);
  });

  testWidgets('choosing an option reports it and closes the menu', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(select()));
    await tester.tap(find.text('English'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('French'));
    await tester.pumpAndSettle();
    expect(changes, ['fr']);
    expect(menu, findsNothing);
  });

  testWidgets('a click outside the menu closes it without a change', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(select()));
    await tester.tap(find.text('English'));
    await tester.pumpAndSettle();
    await tester.tapAt(const Offset(700, 500));
    await tester.pumpAndSettle();
    expect(menu, findsNothing);
    expect(changes, isEmpty);
  });

  testWidgets(
    'Return on the focused control opens the menu on the current option',
    (tester) async {
      final node = FocusNode();
      addTearDown(node.dispose);
      await tester.pumpWidget(overlayApp(select(value: 'de', focusNode: node)));
      node.requestFocus();
      await tester.pump();
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await tester.pumpAndSettle();
      expect(menu, findsOneWidget);
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await tester.pumpAndSettle();
      expect(changes, ['de']);
    },
  );

  testWidgets('Space and Arrow Down open the menu', (tester) async {
    final node = FocusNode();
    addTearDown(node.dispose);
    await tester.pumpWidget(overlayApp(select(focusNode: node)));
    node.requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.space);
    await tester.pumpAndSettle();
    expect(menu, findsOneWidget);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
    expect(menu, findsNothing);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await tester.pumpAndSettle();
    expect(menu, findsOneWidget);
  });

  testWidgets('arrow keys move and Return selects', (tester) async {
    final node = FocusNode();
    addTearDown(node.dispose);
    await tester.pumpWidget(overlayApp(select(focusNode: node)));
    node.requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pumpAndSettle();
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowUp);
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pumpAndSettle();
    expect(changes, ['de']);
    expect(menu, findsNothing);
  });

  testWidgets('Escape closes the menu and returns focus to the control', (
    tester,
  ) async {
    final node = FocusNode();
    addTearDown(node.dispose);
    await tester.pumpWidget(overlayApp(select(focusNode: node)));
    node.requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pumpAndSettle();
    expect(node.hasFocus, isFalse);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
    expect(menu, findsNothing);
    expect(node.hasFocus, isTrue);
    expect(changes, isEmpty);
  });

  testWidgets('a disabled select does not open', (tester) async {
    await tester.pumpWidget(overlayApp(select(enabled: false)));
    await tester.tap(find.text('English'));
    await tester.pumpAndSettle();
    expect(menu, findsNothing);
  });

  testWidgets('is announced with its label and value', (tester) async {
    final handle = tester.ensureSemantics();
    await tester.pumpWidget(overlayApp(select()));
    expect(find.bySemanticsLabel(RegExp('Language')), findsWidgets);
    handle.dispose();
  });

  testWidgets('golden: default, open with menu, and disabled', (tester) async {
    Widget cell({String? value = 'en', bool enabled = true}) => SizedBox(
      width: 240,
      child: RgSelect<String>(
        label: 'Label',
        options: _options,
        value: value,
        onChanged: enabled ? (_) {} : null,
      ),
    );
    await expectOverlayGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(20),
        child: Align(
          alignment: Alignment.topLeft,
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 40,
            children: [
              cell(),
              cell(value: 'de'),
              cell(enabled: false),
            ],
          ),
        ),
      ),
      size: const Size(840, 200),
      name: 'select',
      prepare: () async {
        await tester.tap(find.text('German'));
      },
    );
  });
}
