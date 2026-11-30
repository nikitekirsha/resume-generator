import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/overlay_app.dart';

void main() {
  const windowSize = Size(800, 600);

  Future<void> pumpApp(WidgetTester tester, WidgetBuilder home) async {
    tester.view
      ..physicalSize = windowSize
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: MediaQuery(
          data: const MediaQueryData(size: windowSize),
          child: Navigator(
            onGenerateRoute: (_) => PageRouteBuilder<void>(
              pageBuilder: (context, _, _) => Align(
                alignment: Alignment.topLeft,
                child: Builder(builder: home),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget openButton(VoidCallback onPressed) =>
      RgButton(label: 'Open', onPressed: onPressed);

  Widget saveDialog(BuildContext context) => RgDialog(
    width: 400,
    title: 'Rename',
    description: 'Pick a name.',
    actions: [
      RgButton(
        label: 'Cancel',
        kind: RgButtonKind.ghost,
        onPressed: () => Navigator.of(context).pop('cancelled'),
      ),
      RgButton(
        label: 'Save',
        kind: RgButtonKind.primary,
        onPressed: () => Navigator.of(context).pop('saved'),
      ),
    ],
  );

  testWidgets('completes with the value the dialog pops', (tester) async {
    String? result;
    await pumpApp(
      tester,
      (context) => openButton(() async {
        result = await showRgDialog<String>(context, saveDialog);
      }),
    );
    await tester.tap(find.text('Open'));
    await tester.pumpAndSettle();
    expect(find.text('Rename'), findsOneWidget);
    await tester.tap(find.text('Save'));
    await tester.pumpAndSettle();
    expect(result, 'saved');
    expect(find.text('Rename'), findsNothing);
  });

  testWidgets('is centered in the window', (tester) async {
    await pumpApp(
      tester,
      (context) => openButton(() => showRgDialog<void>(context, saveDialog)),
    );
    await tester.tap(find.text('Open'));
    await tester.pumpAndSettle();
    final panel = tester.getRect(find.byType(RgDialog));
    expect(panel.width, 400);
    expect(panel.center.dx, windowSize.width / 2);
    expect(panel.center.dy, windowSize.height / 2);
  });

  testWidgets('sits at the top of the window when aligned there', (
    tester,
  ) async {
    await pumpApp(
      tester,
      (context) => openButton(
        () => showRgDialog<void>(
          context,
          saveDialog,
          alignment: Alignment.topCenter,
        ),
      ),
    );
    await tester.tap(find.text('Open'));
    await tester.pumpAndSettle();
    final panel = tester.getRect(find.byType(RgDialog));
    expect(panel.center.dx, windowSize.width / 2);
    expect(panel.top, lessThan(windowSize.height / 4));
  });

  testWidgets('Escape closes it with no result', (tester) async {
    var completed = false;
    String? result = 'untouched';
    await pumpApp(
      tester,
      (context) => openButton(() async {
        result = await showRgDialog<String>(context, saveDialog);
        completed = true;
      }),
    );
    await tester.tap(find.text('Open'));
    await tester.pumpAndSettle();
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
    expect(completed, isTrue);
    expect(result, isNull);
    expect(find.byType(RgDialog), findsNothing);
  });

  testWidgets('a click on the scrim closes it', (tester) async {
    await pumpApp(
      tester,
      (context) => openButton(() => showRgDialog<void>(context, saveDialog)),
    );
    await tester.tap(find.text('Open'));
    await tester.pumpAndSettle();
    await tester.tapAt(const Offset(780, 580));
    await tester.pumpAndSettle();
    expect(find.byType(RgDialog), findsNothing);
  });

  testWidgets('a click on the scrim keeps it open when not dismissible', (
    tester,
  ) async {
    await pumpApp(
      tester,
      (context) => openButton(
        () =>
            showRgDialog<void>(context, saveDialog, barrierDismissible: false),
      ),
    );
    await tester.tap(find.text('Open'));
    await tester.pumpAndSettle();
    await tester.tapAt(const Offset(780, 580));
    await tester.pumpAndSettle();
    expect(find.byType(RgDialog), findsOneWidget);
  });

  testWidgets('focus stays inside the dialog while tabbing', (tester) async {
    await pumpApp(
      tester,
      (context) => Row(
        children: [
          openButton(() => showRgDialog<void>(context, saveDialog)),
          RgButton(label: 'Behind', onPressed: () {}),
        ],
      ),
    );
    await tester.tap(find.text('Open'));
    await tester.pumpAndSettle();
    for (var i = 0; i < 5; i++) {
      final focus = FocusManager.instance.primaryFocus;
      expect(focus, isNotNull);
      expect(
        focus!.context!.findAncestorWidgetOfExactType<RgDialog>(),
        isNotNull,
        reason: 'after $i Tab presses',
      );
      await tester.sendKeyEvent(LogicalKeyboardKey.tab);
      await tester.pump();
    }
  });

  testWidgets('focus returns to the opening control when it closes', (
    tester,
  ) async {
    final node = FocusNode();
    addTearDown(node.dispose);
    await pumpApp(
      tester,
      (context) => RgPressable(
        focusNode: node,
        onPressed: () => showRgDialog<void>(context, saveDialog),
        builder: (_, _) => const SizedBox(width: 60, height: 28),
      ),
    );
    node.requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pumpAndSettle();
    expect(node.hasFocus, isFalse);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
    expect(node.hasFocus, isTrue);
  });

  testWidgets('the primary action is the right-most button', (tester) async {
    await pumpApp(
      tester,
      (context) => openButton(() => showRgDialog<void>(context, saveDialog)),
    );
    await tester.tap(find.text('Open'));
    await tester.pumpAndSettle();
    final cancel = tester.getRect(find.text('Cancel'));
    final save = tester.getRect(find.text('Save'));
    final panel = tester.getRect(find.byType(RgDialog));
    expect(save.left, greaterThan(cancel.right));
    expect(panel.right - save.right, RgDialog.padding + 10 + 1);
  });

  testWidgets('a confirmation completes with true when confirmed', (
    tester,
  ) async {
    bool? result;
    await pumpApp(
      tester,
      (context) => openButton(() async {
        result = await showRgConfirmDialog(
          context,
          title: 'Restore?',
          message: 'The current state is kept.',
          confirmLabel: 'Restore',
        );
      }),
    );
    await tester.tap(find.text('Open'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Restore'));
    await tester.pumpAndSettle();
    expect(result, isTrue);
  });

  testWidgets('a confirmation completes with false on Cancel and Escape', (
    tester,
  ) async {
    final results = <bool>[];
    await pumpApp(
      tester,
      (context) => openButton(() async {
        results.add(
          await showRgConfirmDialog(
            context,
            title: 'Delete?',
            message: 'Gone for good.',
            confirmLabel: 'Delete',
            kind: RgConfirmKind.danger,
          ),
        );
      }),
    );
    await tester.tap(find.text('Open'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Open'));
    await tester.pumpAndSettle();
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
    expect(results, [false, false]);
  });

  testWidgets('a danger confirmation uses the danger button last', (
    tester,
  ) async {
    await tester.pumpWidget(
      overlayApp(
        const Align(
          alignment: Alignment.topLeft,
          child: RgConfirmDialog(
            title: 'Delete?',
            message: 'Gone for good.',
            confirmLabel: 'Delete',
            kind: RgConfirmKind.danger,
          ),
        ),
      ),
    );
    final buttons = tester.widgetList<RgButton>(find.byType(RgButton)).toList();
    expect(buttons.map((b) => b.label), ['Cancel', 'Delete']);
    expect(buttons.map((b) => b.kind), [
      RgButtonKind.ghost,
      RgButtonKind.danger,
    ]);
  });

  testWidgets('a primary confirmation uses the primary button', (tester) async {
    await tester.pumpWidget(
      overlayApp(
        const Align(
          alignment: Alignment.topLeft,
          child: RgConfirmDialog(
            title: 'Restore?',
            message: 'Kept in history.',
            confirmLabel: 'Restore',
          ),
        ),
      ),
    );
    expect(
      tester.widgetList<RgButton>(find.byType(RgButton)).last.kind,
      RgButtonKind.primary,
    );
  });

  testWidgets('golden: confirmation and form dialogs', (tester) async {
    final name = TextEditingController(text: 'Jane Doe');
    addTearDown(name.dispose);
    await expectOverlayGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(24),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 24,
          children: [
            const RgConfirmDialog(
              width: 420,
              title: 'Delete “Data engineer”?',
              message:
                  'The resume and its 3 versions are moved to the Trash and '
                  'can be put back from the Trash for 30 days.',
              confirmLabel: 'Move to Trash',
              kind: RgConfirmKind.danger,
            ),
            RgDialog(
              width: 440,
              title: 'New resume',
              actions: [
                RgButton(
                  label: 'Cancel',
                  kind: RgButtonKind.ghost,
                  onPressed: () {},
                ),
                RgButton(
                  label: 'Create',
                  kind: RgButtonKind.primary,
                  onPressed: () {},
                ),
              ],
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: RgDialog.gap,
                children: [
                  RgTextField(controller: name, label: 'Your name'),
                  RgSelect<String>(
                    label: 'Resume language',
                    options: const [
                      RgSelectOption(value: 'en', label: 'English'),
                    ],
                    value: 'en',
                    onChanged: (_) {},
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
      size: const Size(1000, 340),
      name: 'dialog',
    );
  });
}
