import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/page_editing/controller/page_text_geometry.dart';
import 'package:resume_generator/features/page_editing/view/bullet_keyboard_hints.dart';
import 'package:resume_generator/features/page_editing/view/page_editing_surface.dart';
import 'package:resume_generator/src/bridge/api/editing.dart';
import 'package:rg_page/rg_page.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_document_session.dart';
import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';

const _first = 'bullet01.bullet';
const _second = 'bullet02.bullet';
const _scale = RgPageView.pixelsPerPoint;

/// The screen position of [offset] characters into [field], just inside the character.
Offset _screen(
  WidgetTester tester,
  FakeDocumentSession session,
  String field,
  int offset,
) {
  final caret = session.caretRect(
    TextTargetView(reference: field),
    Utf8Offsets.fromUnit(session.texts[field]!, offset),
  )!;
  final origin = tester.getTopLeft(find.byType(PageEditingSurface));
  return origin +
      Offset(
        (caret.rect.x + 0.1) * _scale,
        (caret.rect.y + caret.rect.height / 2) * _scale,
      );
}

RenderObject _overlayPaint(WidgetTester tester) => tester.renderObject(
  find.descendant(
    of: find.byType(RgTextOverlay),
    matching: find.byType(CustomPaint),
  ),
);

Future<(FakeDocumentSession, WidgetTester)> _open(WidgetTester tester) async {
  final session = FakeDocumentSession();
  await pumpApp(tester, FakeResumeCore(session: session));
  return (session, tester);
}

void main() {
  testWidgets(
    'a click in a bullet draws the caret, the outline and the keyboard hints',
    (tester) async {
      final (session, _) = await _open(tester);

      await tester.tapAt(_screen(tester, session, _second, 4));
      await settle(tester);

      final caret = session.caretRect(
        const TextTargetView(reference: _second),
        4,
      )!;
      expect(
        _overlayPaint(tester),
        paints
          ..rrect(
            color: RgColors.borderFocus.withValues(
              alpha: RgTextOverlay.blockFillOpacity,
            ),
          )
          ..rrect(color: RgColors.borderFocus)
          ..rect(
            rect: Rect.fromLTWH(
              caret.rect.x * _scale - RgTextOverlay.caretWidth / 2,
              caret.rect.y * _scale,
              RgTextOverlay.caretWidth,
              caret.rect.height * _scale,
            ),
            color: RgColors.borderFocus,
          ),
      );
      expect(find.byType(BulletKeyboardHints), findsOneWidget);
      for (final label in [
        'new bullet',
        'delete empty',
        'move',
        'paste lines',
      ]) {
        expect(find.text(label), findsOneWidget);
      }
      expect(
        find.descendant(
          of: find.byType(BulletKeyboardHints),
          matching: find.byType(RgShortcut),
        ),
        findsNWidgets(5),
      );
      expect(tester.testTextInput.hasAnyClients, isTrue);

      await tester.pumpWidget(const SizedBox());
    },
  );

  testWidgets('the hints sit below the outline of the bullet', (tester) async {
    final (session, _) = await _open(tester);

    await tester.tapAt(_screen(tester, session, _second, 4));
    await settle(tester);

    final line = session
        .selectionRects(const TextTargetView(reference: _second), 0, 17)
        .single;
    final origin = tester.getTopLeft(find.byType(PageEditingSurface));
    final hints = tester.getTopLeft(find.byType(BulletKeyboardHints));
    final blockBottom =
        (line.rect.y + line.rect.height + PageTextGeometry.blockPadding) *
        _scale;
    expect(
      hints.dy - origin.dy,
      closeTo(blockBottom + PageEditingSurface.hintsGap, 0.01),
    );
    expect(
      tester.getSize(find.byType(BulletKeyboardHints)).height,
      BulletKeyboardHints.height,
    );

    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('the keyboard hints use the key names of the platform', (
    tester,
  ) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.windows;
    addTearDown(() => debugDefaultTargetPlatformOverride = null);
    await tester.pumpWidget(
      const Directionality(
        textDirection: TextDirection.ltr,
        child: Center(child: BulletKeyboardHints()),
      ),
    );

    for (final key in ['Enter', 'Backspace', 'Alt', 'Ctrl', 'V']) {
      expect(find.text(key), findsOneWidget, reason: key);
    }
  });

  testWidgets(
    'a double click draws the selected word and a triple click the field',
    (tester) async {
      final (session, _) = await _open(tester);
      final at = _screen(tester, session, _second, 6);

      await tester.tapAt(at);
      await tester.pump(const Duration(milliseconds: 50));
      await tester.tapAt(at);
      await settle(tester);

      final selected = session
          .selectionRects(const TextTargetView(reference: _second), 4, 9)
          .single;
      final color = RgColors.borderFocus.withValues(
        alpha: RgTextOverlay.selectionOpacity,
      );
      expect(
        _overlayPaint(tester),
        paints..rect(
          rect: Rect.fromLTWH(
            selected.rect.x * _scale,
            selected.rect.y * _scale,
            selected.rect.width * _scale,
            selected.rect.height * _scale,
          ),
          color: color,
        ),
      );

      await tester.tapAt(at);
      await settle(tester);
      final all = session
          .selectionRects(const TextTargetView(reference: _second), 0, 17)
          .single;
      expect(
        _overlayPaint(tester),
        paints..rect(
          rect: Rect.fromLTWH(
            all.rect.x * _scale,
            all.rect.y * _scale,
            all.rect.width * _scale,
            all.rect.height * _scale,
          ),
          color: color,
        ),
      );

      await tester.pumpWidget(const SizedBox());
    },
  );

  testWidgets('a drag across a wrapped bullet draws one rectangle per line', (
    tester,
  ) async {
    final (session, _) = await _open(tester);
    const field = 'bullet03.bullet';

    final gesture = await tester.startGesture(
      _screen(tester, session, field, 4),
    );
    await gesture.moveTo(_screen(tester, session, field, 25));
    await settle(tester);
    await gesture.up();
    await settle(tester);

    final color = RgColors.borderFocus.withValues(
      alpha: RgTextOverlay.selectionOpacity,
    );
    expect(
      _overlayPaint(tester),
      paints
        ..rect(color: color)
        ..rect(color: color),
    );

    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('the composing text of an input method is underlined', (
    tester,
  ) async {
    final (session, _) = await _open(tester);
    await tester.tapAt(_screen(tester, session, _first, 15));
    await settle(tester);

    tester.testTextInput.updateEditingValue(
      const TextEditingValue(
        text: 'Built the firstni',
        selection: TextSelection.collapsed(offset: 17),
        composing: TextRange(start: 15, end: 17),
      ),
    );
    await settle(tester);

    final composed = session
        .selectionRects(const TextTargetView(reference: _first), 15, 17)
        .single;
    expect(
      _overlayPaint(tester),
      paints..rect(
        rect: Rect.fromLTWH(
          composed.rect.x * _scale,
          (composed.rect.y + composed.rect.height) * _scale -
              RgTextOverlay.composingThickness,
          composed.rect.width * _scale,
          RgTextOverlay.composingThickness,
        ),
        color: RgColors.borderFocus,
      ),
    );
    expect(session.texts[_first], 'Built the firstni');

    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('typing moves the caret and the page shows the text', (
    tester,
  ) async {
    final (session, _) = await _open(tester);
    await tester.tapAt(_screen(tester, session, _first, 15));
    await settle(tester);
    final before = session.caretRect(
      const TextTargetView(reference: _first),
      15,
    )!;

    tester.testTextInput.updateEditingValue(
      const TextEditingValue(
        text: 'Built the first!',
        selection: TextSelection.collapsed(offset: 16),
      ),
    );
    await settle(tester);

    expect(session.texts[_first], 'Built the first!');
    final after = session.caretRect(
      const TextTargetView(reference: _first),
      16,
    )!;
    expect(
      _overlayPaint(tester),
      paints..rect(
        rect: Rect.fromLTWH(
          after.rect.x * _scale - RgTextOverlay.caretWidth / 2,
          after.rect.y * _scale,
          RgTextOverlay.caretWidth,
          after.rect.height * _scale,
        ),
        color: RgColors.borderFocus,
      ),
    );
    expect(after.rect.x, greaterThan(before.rect.x));

    await tester.pumpWidget(const SizedBox());
  });

  testWidgets(
    'Return, Backspace on an empty bullet and Esc work through the focus tree',
    (tester) async {
      final (session, _) = await _open(tester);
      await tester.tapAt(_screen(tester, session, _first, 15));
      await settle(tester);

      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await settle(tester);
      expect(session.bulletTexts, hasLength(4));

      await tester.sendKeyEvent(LogicalKeyboardKey.backspace);
      await settle(tester);
      expect(session.bulletTexts, hasLength(3));

      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await settle(tester);
      expect(find.byType(BulletKeyboardHints), findsNothing);
      expect(tester.testTextInput.hasAnyClients, isFalse);

      await tester.pumpWidget(const SizedBox());
    },
  );

  testWidgets('⌘Z while editing undoes the step on the core history', (
    tester,
  ) async {
    final (session, _) = await _open(tester);
    await tester.tapAt(_screen(tester, session, _first, 15));
    await settle(tester);
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await settle(tester);
    expect(session.bulletTexts, hasLength(4));

    await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyZ);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
    await settle(tester);

    expect(session.bulletTexts, hasLength(3));

    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('⌘Z with no field being edited undoes too', (tester) async {
    final (session, _) = await _open(tester);
    await session.insertBullet('bullet01', BulletPlacementView.after, 'extra');
    expect(session.bulletTexts, hasLength(4));

    await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyZ);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
    await settle(tester);

    expect(session.bulletTexts, hasLength(3));

    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('the pointer is a text cursor over a line of text only', (
    tester,
  ) async {
    final (session, _) = await _open(tester);
    final mouse = await tester.createGesture(kind: PointerDeviceKind.mouse);
    addTearDown(mouse.removePointer);

    final overText = _screen(tester, session, _first, 3);
    await mouse.addPointer(location: overText);
    await mouse.moveTo(overText + const Offset(1, 0));
    await tester.pump();
    expect(
      RendererBinding.instance.mouseTracker.debugDeviceActiveCursor(1),
      SystemMouseCursors.text,
    );

    await mouse.moveTo(
      tester.getTopLeft(find.byType(PageEditingSurface)) +
          const Offset(700, 1000),
    );
    await tester.pump();
    expect(
      RendererBinding.instance.mouseTracker.debugDeviceActiveCursor(1),
      isNot(SystemMouseCursors.text),
    );

    await tester.pumpWidget(const SizedBox());
  });

  testWidgets(
    'Space in a field on the page is left to the text, not taken for moving the canvas',
    (tester) async {
      final (session, _) = await _open(tester);
      await tester.tapAt(_screen(tester, session, _second, 4));
      await settle(tester);

      expect(await tester.sendKeyDownEvent(LogicalKeyboardKey.space), isFalse);
      expect(await tester.sendKeyUpEvent(LogicalKeyboardKey.space), isFalse);
      await closeApp(tester);
    },
  );
}
