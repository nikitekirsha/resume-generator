import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/overlay_app.dart';

void main() {
  late TextEditingController controller;

  setUp(() => controller = TextEditingController());
  tearDown(() => controller.dispose());

  Widget area({
    String? label = 'Job description',
    String? placeholder,
    String? hint,
    String? errorText,
    bool enabled = true,
    bool readOnly = false,
    double? height = 84,
    RgTextAreaKind kind = RgTextAreaKind.form,
    FocusNode? focusNode,
    ValueChanged<String>? onChanged,
  }) => Align(
    alignment: Alignment.topLeft,
    child: SizedBox(
      width: 255,
      child: RgTextArea(
        controller: controller,
        label: label,
        placeholder: placeholder,
        hint: hint,
        errorText: errorText,
        enabled: enabled,
        readOnly: readOnly,
        height: height,
        kind: kind,
        focusNode: focusNode,
        onChanged: onChanged,
      ),
    ),
  );

  Finder box() => find
      .descendant(of: find.byType(RgTextArea), matching: find.byType(Container))
      .first;

  testWidgets('typing several lines keeps the line breaks', (tester) async {
    final changes = <String>[];
    await tester.pumpWidget(overlayApp(area(onChanged: changes.add)));
    await tester.enterText(find.byType(EditableText), 'One\nTwo\nThree');
    expect(controller.text, 'One\nTwo\nThree');
    expect(changes, ['One\nTwo\nThree']);
  });

  testWidgets('Return starts a new line instead of submitting', (tester) async {
    await tester.pumpWidget(overlayApp(area()));
    final editable = tester.widget<EditableText>(find.byType(EditableText));
    expect(editable.maxLines, isNull);
    expect(editable.expands, isTrue);
    expect(editable.textInputAction, TextInputAction.newline);
  });

  testWidgets('the box is as high as the height parameter', (tester) async {
    await tester.pumpWidget(overlayApp(area(height: 72)));
    expect(tester.getSize(box()).height, 72);
  });

  testWidgets('a null height fills the available height', (tester) async {
    await tester.pumpWidget(
      overlayApp(
        Align(
          alignment: Alignment.topLeft,
          child: SizedBox(
            width: 255,
            height: 200,
            child: RgTextArea(controller: controller, height: null),
          ),
        ),
      ),
    );
    expect(tester.getSize(box()).height, 200);
  });

  testWidgets('the form kind pads 8 by 10 and uses a 6 px radius', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(area()));
    final container = tester.widget<Container>(box());
    expect(
      container.padding,
      const EdgeInsets.symmetric(vertical: 8, horizontal: 10),
    );
    expect(
      (container.decoration! as BoxDecoration).borderRadius,
      RgRadii.control,
    );
  });

  testWidgets('the document kind uses monospaced text and an 8 px radius', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(area(kind: RgTextAreaKind.document)));
    final editable = tester.widget<EditableText>(find.byType(EditableText));
    expect(editable.style.fontFamily, endsWith('JetBrains Mono'));
    final container = tester.widget<Container>(box());
    expect(container.padding, const EdgeInsets.all(14));
    expect(
      (container.decoration! as BoxDecoration).borderRadius,
      RgRadii.popover,
    );
  });

  testWidgets('the placeholder shows while empty and hides after typing', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(area(placeholder: 'Paste the post')));
    expect(find.text('Paste the post'), findsOneWidget);
    controller.text = 'Text';
    await tester.pump();
    expect(find.text('Paste the post'), findsNothing);
  });

  testWidgets('the border turns to border/focus, 1.5 px, while focused', (
    tester,
  ) async {
    final node = FocusNode();
    addTearDown(node.dispose);
    await tester.pumpWidget(overlayApp(area(focusNode: node)));
    var border =
        (tester.widget<Container>(box()).decoration! as BoxDecoration).border!
            as Border;
    expect(border.top.color, RgColors.borderDefault);
    node.requestFocus();
    await tester.pumpAndSettle();
    border =
        (tester.widget<Container>(box()).decoration! as BoxDecoration).border!
            as Border;
    expect(border.top.color, RgColors.borderFocus);
    expect(border.top.width, 1.5);
  });

  testWidgets('an error shows its message in danger red', (tester) async {
    await tester.pumpWidget(overlayApp(area(errorText: 'Too long')));
    final message = tester.widget<Text>(find.text('Too long'));
    expect(message.style!.color, RgColors.statusDanger);
  });

  testWidgets('a disabled area cannot be edited', (tester) async {
    await tester.pumpWidget(overlayApp(area(enabled: false)));
    expect(
      tester.widget<EditableText>(find.byType(EditableText)).readOnly,
      isTrue,
    );
  });

  testWidgets('long text scrolls inside the fixed box', (tester) async {
    await tester.pumpWidget(overlayApp(area(height: 72)));
    controller.text = List.generate(30, (i) => 'Line $i').join('\n');
    await tester.pump();
    expect(tester.getSize(box()).height, 72);
    expect(tester.takeException(), isNull);
  });

  testWidgets('a read-only area keeps its text and ignores typing', (
    tester,
  ) async {
    controller.text = 'Alex Morgan';
    await tester.pumpWidget(overlayApp(area(readOnly: true)));
    await tester.tap(find.byType(EditableText));
    await tester.pump();
    await tester.enterText(find.byType(EditableText), 'changed');
    expect(controller.text, 'Alex Morgan');
    expect(
      tester.widget<EditableText>(find.byType(EditableText)).readOnly,
      isTrue,
    );
  });
}
