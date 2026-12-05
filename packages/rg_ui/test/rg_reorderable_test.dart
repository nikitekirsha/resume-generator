import 'package:flutter/gestures.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/overlay_app.dart';

void main() {
  const rowHeight = 28.0;
  const names = ['a', 'b', 'c'];
  late List<(String, String?)> moves;

  setUp(() => moves = []);

  Widget row(String name, {Object group = 'list', String? next}) {
    return RgReorderable<String>(
      group: group,
      value: name,
      next: next,
      onReorder: (dragged, before) => moves.add((dragged, before)),
      feedback: SizedBox(height: rowHeight, child: Text('copy $name')),
      child: SizedBox(
        key: ValueKey(name),
        height: rowHeight,
        child: Text('row $name'),
      ),
    );
  }

  Future<void> pumpList(WidgetTester tester, {List<Widget>? other}) async {
    tester.view
      ..physicalSize = const Size(400, 400)
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      overlayApp(
        Align(
          alignment: Alignment.topLeft,
          child: SizedBox(
            width: 200,
            child: Column(
              spacing: 2,
              children: [
                for (var i = 0; i < names.length; i++)
                  row(
                    names[i],
                    next: i + 1 < names.length ? names[i + 1] : null,
                  ),
                ...?other,
              ],
            ),
          ),
        ),
      ),
    );
  }

  Future<TestGesture> startDrag(WidgetTester tester, String name) async {
    final mouse = await tester.startGesture(
      tester.getCenter(find.byKey(ValueKey(name))),
      kind: PointerDeviceKind.mouse,
    );
    await mouse.moveBy(const Offset(0, 8));
    await tester.pump();
    return mouse;
  }

  Rect rectOf(WidgetTester tester, String name) =>
      tester.getRect(find.byKey(ValueKey(name)));

  Finder indicator() => find.byWidgetPredicate(
    (w) => w is ColoredBox && w.color == RgColors.accentDefault,
  );

  Future<void> dropAt(WidgetTester tester, TestGesture mouse, Offset at) async {
    await mouse.moveTo(at);
    await tester.pump();
    await mouse.up();
    await tester.pump();
  }

  testWidgets('Dropping on the upper half of a row moves the row in front of '
      'it', (tester) async {
    await pumpList(tester);
    final mouse = await startDrag(tester, 'a');
    await dropAt(
      tester,
      mouse,
      rectOf(tester, 'c').topCenter + const Offset(0, 4),
    );
    expect(moves, [('a', 'c')]);
  });

  testWidgets('Dropping on the lower half of a row moves the row in front of '
      'the next one', (tester) async {
    await pumpList(tester);
    final mouse = await startDrag(tester, 'c');
    await dropAt(
      tester,
      mouse,
      rectOf(tester, 'a').bottomCenter - const Offset(0, 4),
    );
    expect(moves, [('c', 'b')]);
  });

  testWidgets('Dropping on the lower half of the last row moves the row to '
      'the end', (tester) async {
    await pumpList(tester);
    final mouse = await startDrag(tester, 'a');
    await dropAt(
      tester,
      mouse,
      rectOf(tester, 'c').bottomCenter - const Offset(0, 4),
    );
    expect(moves, [('a', null)]);
  });

  testWidgets('A 2 px accent line marks the gap while dragging', (
    tester,
  ) async {
    await pumpList(tester);
    expect(indicator(), findsNothing);
    final mouse = await startDrag(tester, 'a');
    final b = rectOf(tester, 'b');
    await mouse.moveTo(b.topCenter + const Offset(0, 4));
    await tester.pump();
    expect(indicator(), findsOneWidget);
    final line = tester.getRect(indicator());
    expect(line.height, 2);
    expect(line.bottom, b.top);
    await mouse.up();
    await tester.pump();
    expect(indicator(), findsNothing);
  });

  testWidgets('A row dropped on itself reports nothing', (tester) async {
    await pumpList(tester);
    final mouse = await startDrag(tester, 'b');
    await dropAt(tester, mouse, rectOf(tester, 'b').center);
    expect(moves, isEmpty);
    expect(indicator(), findsNothing);
  });

  testWidgets('Rows of another group do not accept the drop', (tester) async {
    await pumpList(tester, other: [row('z', group: 'other')]);
    final mouse = await startDrag(tester, 'a');
    await mouse.moveTo(rectOf(tester, 'z').center);
    await tester.pump();
    expect(indicator(), findsNothing);
    await mouse.up();
    await tester.pump();
    expect(moves, isEmpty);
  });

  testWidgets('A plain click does not start a drag', (tester) async {
    await pumpList(tester);
    await tester.tap(find.byKey(const ValueKey('a')));
    await tester.pump();
    expect(find.text('copy a'), findsNothing);
    expect(moves, isEmpty);
  });
}
