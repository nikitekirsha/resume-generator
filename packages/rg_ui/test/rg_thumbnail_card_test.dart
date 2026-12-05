import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/pump_component.dart';

Widget _card({
  bool selected = false,
  VoidCallback? onPressed,
  VoidCallback? onActivate,
}) => RgThumbnailCard(
  thumbnail: const SizedBox(width: 220, height: 286),
  thumbnailWidth: 220,
  title: 'Data engineer',
  meta: const Text('3 versions · Edited today'),
  selected: selected,
  onPressed: onPressed,
  onActivate: onActivate,
);

void main() {
  testWidgets('a card is as wide as its picture plus padding and outline', (
    tester,
  ) async {
    await pumpComponent(tester, _card(onPressed: () {}));
    final size = tester.getSize(find.byType(RgThumbnailCard));
    expect(size.width, 220 + 12 + 3);
    expect(find.text('Data engineer'), findsOneWidget);
    expect(find.text('3 versions · Edited today'), findsOneWidget);
  });

  testWidgets('selecting a card does not change its size', (tester) async {
    await pumpComponent(tester, _card(onPressed: () {}));
    final plain = tester.getSize(find.byType(RgThumbnailCard));
    await pumpComponent(tester, _card(selected: true, onPressed: () {}));
    expect(tester.getSize(find.byType(RgThumbnailCard)), plain);
  });

  testWidgets('a click presses and a double click activates', (tester) async {
    var pressed = 0;
    var activated = 0;
    await pumpComponent(
      tester,
      _card(onPressed: () => pressed++, onActivate: () => activated++),
    );
    final center = tester.getCenter(find.byType(RgThumbnailCard));
    await tester.tapAt(center);
    await tester.pump(const Duration(milliseconds: 400));
    expect(pressed, 1);
    expect(activated, 0);
    await tester.tapAt(center);
    await tester.pump(const Duration(milliseconds: 50));
    await tester.tapAt(center);
    await tester.pump(const Duration(milliseconds: 400));
    expect(activated, 1);
  });
}
