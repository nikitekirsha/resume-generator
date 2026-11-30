import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/pump_component.dart';

void main() {
  testWidgets('an empty state shows its title, message and actions', (
    tester,
  ) async {
    await pumpComponent(
      tester,
      RgEmptyState(
        icon: RgIcons.doc,
        title: 'No resumes yet',
        message: 'Import the one you have.',
        actions: [RgButton(label: 'Clear search', onPressed: () {})],
      ),
    );
    expect(find.text('No resumes yet'), findsOneWidget);
    expect(find.text('Import the one you have.'), findsOneWidget);
    expect(find.text('Clear search'), findsOneWidget);
  });

  testWidgets('a drop zone centers its child in a dashed outline', (
    tester,
  ) async {
    await pumpComponent(
      tester,
      const SizedBox(
        width: 300,
        height: 200,
        child: RgDropZone(child: Text('Drop your resume here')),
      ),
    );
    expect(find.text('Drop your resume here'), findsOneWidget);
    expect(
      tester.getCenter(find.text('Drop your resume here')).dx,
      tester.getCenter(find.byType(RgDropZone)).dx,
    );
  });
}
