import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/overlay_app.dart';

void main() {
  late TextEditingController controller;

  setUp(() => controller = TextEditingController());
  tearDown(() => controller.dispose());

  Widget field({
    String? label = 'Label',
    String? placeholder,
    String? hint,
    String? errorText,
    bool enabled = true,
    ValueChanged<String>? onChanged,
    ValueChanged<String>? onSubmitted,
    FocusNode? focusNode,
  }) {
    return Align(
      alignment: Alignment.topLeft,
      child: SizedBox(
        width: 240,
        child: RgTextField(
          controller: controller,
          label: label,
          placeholder: placeholder,
          hint: hint,
          errorText: errorText,
          enabled: enabled,
          onChanged: onChanged,
          onSubmitted: onSubmitted,
          focusNode: focusNode,
        ),
      ),
    );
  }

  BoxDecoration fieldDecoration(WidgetTester tester) {
    final container = tester.widget<Container>(
      find
          .descendant(
            of: find.byType(RgTextField),
            matching: find.byType(Container),
          )
          .first,
    );
    return container.decoration! as BoxDecoration;
  }

  testWidgets('typing updates the controller and calls onChanged', (
    tester,
  ) async {
    final changes = <String>[];
    await tester.pumpWidget(overlayApp(field(onChanged: changes.add)));
    await tester.tap(find.byType(EditableText));
    await tester.pump();
    await tester.enterText(find.byType(EditableText), 'Jane');
    expect(controller.text, 'Jane');
    expect(changes, ['Jane']);
  });

  testWidgets('Return calls onSubmitted with the text', (tester) async {
    final submitted = <String>[];
    await tester.pumpWidget(overlayApp(field(onSubmitted: submitted.add)));
    await tester.enterText(find.byType(EditableText), 'Jane');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    expect(submitted, ['Jane']);
  });

  testWidgets('a click anywhere in the field box focuses it', (tester) async {
    final node = FocusNode();
    addTearDown(node.dispose);
    await tester.pumpWidget(overlayApp(field(focusNode: node)));
    expect(node.hasFocus, isFalse);
    final box = find
        .descendant(
          of: find.byType(RgTextField),
          matching: find.byType(Container),
        )
        .first;
    await tester.tapAt(tester.getTopRight(box) + const Offset(-20, 14));
    await tester.pump();
    expect(node.hasFocus, isTrue);
  });

  testWidgets('the placeholder shows while empty and hides after typing', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(field(placeholder: 'Your name')));
    expect(find.text('Your name'), findsOneWidget);
    controller.text = 'Jane';
    await tester.pump();
    expect(find.text('Your name'), findsNothing);
  });

  testWidgets('the border turns to border/focus, 1.5 px, while focused', (
    tester,
  ) async {
    final node = FocusNode();
    addTearDown(node.dispose);
    await tester.pumpWidget(overlayApp(field(focusNode: node)));
    var border = fieldDecoration(tester).border! as Border;
    expect(border.top.color, RgColors.borderDefault);
    expect(border.top.width, 1);
    node.requestFocus();
    await tester.pumpAndSettle();
    border = fieldDecoration(tester).border! as Border;
    expect(border.top.color, RgColors.borderFocus);
    expect(border.top.width, 1.5);
  });

  testWidgets('an error shows the message in danger red and a red border', (
    tester,
  ) async {
    await tester.pumpWidget(
      overlayApp(field(hint: 'Hint', errorText: 'Required')),
    );
    expect(find.text('Hint'), findsNothing);
    final message = tester.widget<Text>(find.text('Required'));
    expect(message.style!.color, RgColors.statusDanger);
    final border = fieldDecoration(tester).border! as Border;
    expect(border.top.color, RgColors.statusDanger);
  });

  testWidgets('the hint shows below the field in tertiary text', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(field(hint: 'Shown on the resume')));
    final hint = tester.widget<Text>(find.text('Shown on the resume'));
    expect(hint.style!.color, RgColors.textTertiary);
  });

  testWidgets('a disabled field cannot be focused or edited', (tester) async {
    final node = FocusNode();
    addTearDown(node.dispose);
    await tester.pumpWidget(overlayApp(field(enabled: false, focusNode: node)));
    await tester.tap(find.byType(EditableText), warnIfMissed: false);
    await tester.pump();
    expect(node.hasFocus, isFalse);
    expect(
      tester.widget<EditableText>(find.byType(EditableText)).readOnly,
      isTrue,
    );
    final border = fieldDecoration(tester).border! as Border;
    expect(border.top.color, RgColors.borderSubtle);
  });

  testWidgets('the caret is the accent color', (tester) async {
    await tester.pumpWidget(overlayApp(field()));
    final editable = tester.widget<EditableText>(find.byType(EditableText));
    expect(editable.cursorColor, RgColors.accentDefault);
  });

  testWidgets('the selection is the accent color at reduced opacity', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(field()));
    final editable = tester.widget<EditableText>(find.byType(EditableText));
    expect(
      editable.selectionColor,
      RgColors.accentDefault.withValues(alpha: RgTextField.selectionOpacity),
    );
  });

  testWidgets('the field box is 28 px high', (tester) async {
    await tester.pumpWidget(overlayApp(field()));
    final box = find.descendant(
      of: find.byType(RgTextField),
      matching: find.byType(Container),
    );
    expect(tester.getSize(box.first).height, 28);
  });

  testWidgets('the label is exposed to assistive technology', (tester) async {
    final handle = tester.ensureSemantics();
    await tester.pumpWidget(overlayApp(field(hint: 'Hint')));
    expect(find.bySemanticsLabel(RegExp('Label')), findsWidgets);
    handle.dispose();
  });

  testWidgets('golden: default, placeholder, focus, error and disabled', (
    tester,
  ) async {
    final focusNode = FocusNode();
    addTearDown(focusNode.dispose);
    final values = [
      TextEditingController(text: 'Value'),
      TextEditingController(),
      TextEditingController(text: 'Value'),
      TextEditingController(text: 'Value'),
      TextEditingController(text: 'Value'),
    ];
    addTearDown(() {
      for (final c in values) {
        c.dispose();
      }
    });
    Widget cell(
      int i, {
      String? hint,
      String? error,
      bool enabled = true,
      String? placeholder,
      FocusNode? node,
    }) {
      return SizedBox(
        width: 240,
        child: RgTextField(
          controller: values[i],
          label: 'Label',
          placeholder: placeholder,
          hint: hint,
          errorText: error,
          enabled: enabled,
          focusNode: node,
        ),
      );
    }

    await expectOverlayGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(20),
        child: Align(
          alignment: Alignment.topLeft,
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 20,
            children: [
              cell(0),
              cell(1, placeholder: 'Value'),
              cell(2, node: focusNode),
              cell(3, error: 'Hint'),
              cell(4, enabled: false),
            ],
          ),
        ),
      ),
      size: const Size(1320, 106),
      name: 'text_field',
      prepare: () async => focusNode.requestFocus(),
    );
  });
}
