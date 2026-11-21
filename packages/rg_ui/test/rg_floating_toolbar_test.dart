import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/golden.dart';

void main() {
  Widget sectionToolbar() => RgFloatingToolbar(
    children: [
      RgIconButton(icon: RgIcons.chevronUp, label: 'Move up', onPressed: () {}),
      RgIconButton(
        icon: RgIcons.chevronDown,
        label: 'Move down',
        onPressed: () {},
      ),
      RgIconButton(icon: RgIcons.eyeOff, label: 'Hide', onPressed: () {}),
      RgIconButton(icon: RgIcons.copy, label: 'Duplicate', onPressed: () {}),
      RgIconButton(icon: RgIcons.trash, label: 'Delete', onPressed: () {}),
      const RgToolbarDivider(),
      RgButton(
        label: 'Add an entry',
        icon: RgIcons.plus,
        kind: RgButtonKind.ghost,
        onPressed: () {},
      ),
    ],
  );

  Widget chipToolbar() => RgFloatingToolbar.chip(
    children: [
      const RgBadge(label: 'Own text', kind: RgBadgeKind.accent),
      Text(
        'Rewritten for “Senior” only',
        style: RgTextStyles.small.copyWith(color: RgColors.textSecondary),
      ),
      RgButton(
        label: 'Back to shared',
        kind: RgButtonKind.ghost,
        onPressed: () {},
      ),
    ],
  );

  Future<void> pump(WidgetTester tester, Widget child) => tester.pumpWidget(
    Directionality(
      textDirection: TextDirection.ltr,
      child: Align(alignment: Alignment.topLeft, child: child),
    ),
  );

  testWidgets('the section toolbar is 36 px high and wraps its content', (
    tester,
  ) async {
    await pump(tester, sectionToolbar());
    expect(tester.getSize(find.byType(RgFloatingToolbar)).height, 36);
  });

  testWidgets('the own text chip is 38 px high', (tester) async {
    await pump(tester, chipToolbar());
    expect(tester.getSize(find.byType(RgFloatingToolbar)).height, 38);
  });

  testWidgets('a divider is a 1 by 16 px hairline', (tester) async {
    await pump(tester, sectionToolbar());
    expect(tester.getSize(find.byType(RgToolbarDivider)), const Size(1, 16));
  });

  testWidgets('buttons in the toolbar stay operable', (tester) async {
    var deleted = 0;
    await pump(
      tester,
      RgFloatingToolbar(
        children: [
          RgIconButton(
            icon: RgIcons.trash,
            label: 'Delete',
            onPressed: () => deleted++,
          ),
        ],
      ),
    );
    await tester.tap(find.byType(RgIconButton));
    expect(deleted, 1);
  });

  testWidgets('golden: section toolbar and own text chip', (tester) async {
    await expectGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(24),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 24,
          children: [sectionToolbar(), chipToolbar()],
        ),
      ),
      size: const Size(420, 160),
      name: 'floating_toolbar',
    );
  });
}
