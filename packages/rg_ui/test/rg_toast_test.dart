import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/golden.dart';

void main() {
  const windowSize = Size(800, 600);
  late RgToaster toaster;

  Future<void> pumpHost(WidgetTester tester, {double bottomInset = 0}) async {
    tester.view
      ..physicalSize = windowSize
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: MediaQuery(
          data: const MediaQueryData(size: windowSize),
          child: RgToasterHost(
            bottomInset: bottomInset,
            child: Builder(
              builder: (context) {
                toaster = RgToaster.of(context);
                return const SizedBox.expand();
              },
            ),
          ),
        ),
      ),
    );
  }

  const copied = RgToastData(message: 'Copied');

  testWidgets('appears at the bottom center of the window', (tester) async {
    await pumpHost(tester);
    toaster.show(copied);
    await tester.pump();
    final rect = tester.getRect(find.byType(RgToast));
    expect(rect.center.dx, windowSize.width / 2);
    expect(rect.bottom, windowSize.height - RgToasterHost.bottomMargin);
  });

  testWidgets('stays above a bar along the window bottom', (tester) async {
    await pumpHost(tester, bottomInset: 26);
    toaster.show(copied);
    await tester.pump();
    final rect = tester.getRect(find.byType(RgToast));
    expect(rect.bottom, windowSize.height - 26 - RgToasterHost.bottomMargin);
  });

  testWidgets('a toast without an action disappears after 4 seconds', (
    tester,
  ) async {
    await pumpHost(tester);
    toaster.show(copied);
    await tester.pump();
    await tester.pump(
      RgToaster.autoDismissAfter - const Duration(milliseconds: 1),
    );
    expect(find.text('Copied'), findsOneWidget);
    await tester.pump(const Duration(milliseconds: 1));
    expect(find.text('Copied'), findsNothing);
  });

  testWidgets('a toast with an action stays until the action is pressed', (
    tester,
  ) async {
    var undone = 0;
    await pumpHost(tester);
    toaster.show(
      RgToastData(
        message: 'Fitted to the job',
        kind: RgToastKind.info,
        actionLabel: 'Undo',
        onAction: () => undone++,
      ),
    );
    await tester.pump();
    await tester.pump(const Duration(seconds: 30));
    expect(find.text('Fitted to the job'), findsOneWidget);
    await tester.tap(find.text('Undo'));
    await tester.pump();
    expect(undone, 1);
    expect(find.text('Fitted to the job'), findsNothing);
  });

  testWidgets('a working toast stays until it is dismissed by its handle', (
    tester,
  ) async {
    await pumpHost(tester);
    final handle = toaster.show(
      const RgToastData(
        message: 'Preparing the PDF',
        kind: RgToastKind.working,
      ),
    );
    await tester.pump(const Duration(seconds: 30));
    expect(find.text('Preparing the PDF'), findsOneWidget);
    toaster.dismiss(handle);
    await tester.pump();
    expect(find.text('Preparing the PDF'), findsNothing);
  });

  testWidgets('toasts stack with the newest at the bottom', (tester) async {
    await pumpHost(tester);
    toaster.show(const RgToastData(message: 'First'));
    toaster.show(const RgToastData(message: 'Second'));
    await tester.pump();
    final first = tester.getRect(find.text('First'));
    final second = tester.getRect(find.text('Second'));
    expect(second.top, greaterThan(first.bottom));
  });

  testWidgets('each toast dismisses on its own clock', (tester) async {
    await pumpHost(tester);
    toaster.show(const RgToastData(message: 'First'));
    await tester.pump(const Duration(seconds: 2));
    toaster.show(const RgToastData(message: 'Second'));
    await tester.pump(const Duration(seconds: 2));
    expect(find.text('First'), findsNothing);
    expect(find.text('Second'), findsOneWidget);
    await tester.pump(const Duration(seconds: 2));
    expect(find.text('Second'), findsNothing);
  });

  testWidgets('an error toast has a danger border and an action', (
    tester,
  ) async {
    await pumpHost(tester);
    toaster.show(
      RgToastData(
        message: 'Could not build the PDF.',
        kind: RgToastKind.error,
        actionLabel: 'Try again',
        onAction: () {},
      ),
    );
    await tester.pump();
    final border =
        (tester
                    .widget<DecoratedBox>(
                      find
                          .descendant(
                            of: find.byType(RgToast),
                            matching: find.byType(DecoratedBox),
                          )
                          .first,
                    )
                    .decoration
                as BoxDecoration)
            .border!;
    expect(border.top.color, RgColors.statusDanger);
    expect(find.text('Try again'), findsOneWidget);
  });

  testWidgets('golden: every kind stacked', (tester) async {
    Widget toast(RgToastData data) => RgToast(data: data, onAction: () {});
    await expectGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(24),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 14,
          children: [
            toast(
              RgToastData(
                message: 'Downloaded: Alex Morgan – Senior.pdf',
                actionLabel: 'Show in Finder',
                onAction: () {},
              ),
            ),
            toast(
              const RgToastData(
                message: 'Preparing the PDF. This takes a few seconds.',
                kind: RgToastKind.working,
              ),
            ),
            toast(
              RgToastData(
                message: 'Fitted to the job: 6 points unticked.',
                kind: RgToastKind.info,
                actionLabel: 'Undo',
                onAction: () {},
              ),
            ),
            toast(copied),
            toast(
              RgToastData(
                message: 'Could not build the PDF. Your resume is unchanged.',
                kind: RgToastKind.error,
                actionLabel: 'Try again',
                onAction: () {},
              ),
            ),
          ],
        ),
      ),
      size: const Size(520, 340),
      name: 'toast',
    );
  });
}
