import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/page_controls/controller/page_controls_controller.dart';
import 'package:resume_generator/features/page_controls/model/page_picker.dart';
import 'package:resume_generator/features/page_controls/controller/phone_region.dart';
import 'package:resume_generator/features/page_controls/view/contact_popover.dart';
import 'package:resume_generator/features/page_editing/view/bullet_keyboard_hints.dart';
import 'package:resume_generator/features/page_editing/view/page_editing_surface.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/features/settings/model/settings_edit.dart';
import 'package:resume_generator/src/bridge/api/editing.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:rg_page/rg_page.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_document_session.dart';
import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';

typedef _Open = (FakeDocumentSession, FakeResumeCore, ProviderContainer);

/// The editor with [edit] applied to the editing settings.
Future<_Open> _open(
  WidgetTester tester, {
  EditingSettingsView Function(EditingSettingsView editing)? edit,
}) async {
  final session = FakeDocumentSession();
  final core = FakeResumeCore(session: session);
  if (edit != null) {
    final settings = core.settings;
    core.settings = settings.copyWith(editing: edit(settings.editing));
  }
  final container = await pumpApp(tester, core);
  return (session, core, container);
}

Future<void> _openPicker(
  WidgetTester tester,
  ProviderContainer container,
  PagePicker picker,
) async {
  container.read(pageControlsProvider.notifier).open(picker);
  await settle(tester);
}

Future<_Open> _openTags(
  WidgetTester tester, {
  EditingSettingsView Function(EditingSettingsView editing)? edit,
}) async {
  final open = await _open(tester, edit: edit);
  open.$1.tagLines['group01'] = const TagLineView(
    owner: 'group01',
    kind: TagKindView.skills,
    label: 'Data',
    tags: [TagView(id: 'tag1', text: 'Spark')],
  );
  await _openPicker(
    tester,
    open.$3,
    const TagsPicker(
      node: 'tag1',
      page: 0,
      anchor: Rect.fromLTWH(50, 300, 400, 12),
    ),
  );
  return open;
}

Future<_Open> _openNewContact(
  WidgetTester tester, {
  EditingSettingsView Function(EditingSettingsView editing)? edit,
}) async {
  final open = await _open(tester, edit: edit);
  await _openPicker(
    tester,
    open.$3,
    const ContactPicker(
      contact: null,
      page: 0,
      anchor: Rect.fromLTWH(200, 60, 80, 10),
    ),
  );
  return open;
}

Future<void> _clickInBullet(
  WidgetTester tester,
  FakeDocumentSession session,
) async {
  const field = 'bullet02.bullet';
  final caret = session.caretRect(
    const TextTargetView(reference: field),
    Utf8Offsets.fromUnit(session.texts[field]!, 4),
  )!;
  final origin = tester.getTopLeft(find.byType(PageEditingSurface));
  await tester.tapAt(
    origin +
        Offset(
          (caret.rect.x + 0.1) * RgPageView.pixelsPerPoint,
          (caret.rect.y + caret.rect.height / 2) * RgPageView.pixelsPerPoint,
        ),
  );
  await settle(tester);
}

void main() {
  group('Suggest values while typing', () {
    testWidgets('on: a tag input suggests terms of the vocabulary', (
      tester,
    ) async {
      await _openTags(tester);
      await tester.enterText(find.byType(EditableText), 'py');
      await settle(tester);
      expect(find.text('Python'), findsOneWidget);
      expect(find.text('Add "py" as new'), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets('off: a tag input stops suggesting but still adds what is '
        'typed', (tester) async {
      final (session, _, _) = await _openTags(
        tester,
        edit: (editing) => editing.copyWith(suggestValues: false),
      );
      await tester.enterText(find.byType(EditableText), 'py');
      await settle(tester);
      expect(find.text('Python'), findsNothing);
      expect(find.text('PyTorch'), findsNothing);
      expect(find.text('Add "py" as new'), findsOneWidget);
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await settle(tester);
      expect(session.calls, contains('addTag group01 py null'));
      await closeApp(tester);
    });

    testWidgets('turning it off in the settings takes effect at once', (
      tester,
    ) async {
      final (_, _, container) = await _openTags(tester);
      container
          .read(settingsProvider.notifier)
          .change(
            (settings) => settings.copyWith(
              editing: settings.editing.copyWith(suggestValues: false),
            ),
          );
      await tester.enterText(find.byType(EditableText), 'py');
      await settle(tester);
      expect(find.text('Python'), findsNothing);
      await closeApp(tester);
    });
  });

  group('Format phone numbers as I type', () {
    Finder field(String text) => find.byWidgetPredicate(
      (widget) => widget is EditableText && widget.controller.text == text,
    );

    testWidgets('on: the number is rewritten in international style', (
      tester,
    ) async {
      await _openNewContact(tester);
      await tester.enterText(find.byType(EditableText), '+4915123456789');
      await settle(tester);
      expect(field('+49 151 23456789'), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets('off: the field keeps what is typed', (tester) async {
      final (_, core, _) = await _openNewContact(
        tester,
        edit: (editing) => editing.copyWith(formatPhoneNumbers: false),
      );
      await tester.enterText(find.byType(EditableText), '+4915123456789');
      await settle(tester);
      expect(field('+4915123456789'), findsOneWidget);
      expect(field('+49 151 23456789'), findsNothing);
      // The number is still read, so it is stored as a valid number.
      expect(core.phoneReads.last.$1, '+4915123456789');
      await closeApp(tester);
    });
  });

  group('Phone region', () {
    testWidgets('numbers are read in the region of the system until one is '
        'chosen', (tester) async {
      final (_, core, container) = await _openNewContact(tester);
      expect(container.read(phoneRegionProvider), 'US');
      await tester.enterText(find.byType(EditableText), '0151 23456789');
      await settle(tester);
      expect(core.phoneReads.last, ('0151 23456789', 'US'));
      await closeApp(tester);
    });

    testWidgets('numbers are read in the chosen region', (tester) async {
      final session = FakeDocumentSession();
      final core = FakeResumeCore(session: session);
      core.settings = core.settings.copyWith(
        general: core.settings.general.copyWith(phoneRegion: 'DE'),
      );
      final container = await pumpApp(tester, core);
      await _openPicker(
        tester,
        container,
        const ContactPicker(
          contact: null,
          page: 0,
          anchor: Rect.fromLTWH(200, 60, 80, 10),
        ),
      );
      expect(find.byType(ContactPopover), findsOneWidget);
      await tester.enterText(find.byType(EditableText), '0151 23456789');
      await settle(tester);
      expect(container.read(phoneRegionProvider), 'DE');
      expect(core.phoneReads.last, ('0151 23456789', 'DE'));
      await closeApp(tester);
    });

    testWidgets('changing it in the settings changes how the next number is '
        'read', (tester) async {
      final (_, core, container) = await _open(tester);
      container
          .read(settingsProvider.notifier)
          .change(
            (settings) => settings.copyWith(
              general: settings.general.copyWith(phoneRegion: 'FR'),
            ),
          );
      await _openPicker(
        tester,
        container,
        const ContactPicker(
          contact: null,
          page: 0,
          anchor: Rect.fromLTWH(200, 60, 80, 10),
        ),
      );
      await tester.enterText(find.byType(EditableText), '06 12 34 56 78');
      await settle(tester);
      expect(core.phoneReads.last.$2, 'FR');
      await closeApp(tester);
    });
  });

  group('Show keyboard hints while editing a bullet', () {
    testWidgets('on: the hints sit under the bullet being edited', (
      tester,
    ) async {
      final (session, _, _) = await _open(tester);
      await _clickInBullet(tester, session);
      expect(find.byType(BulletKeyboardHints), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets('off: there are no hints', (tester) async {
      final (session, _, _) = await _open(
        tester,
        edit: (editing) => editing.copyWith(showBulletHints: false),
      );
      await _clickInBullet(tester, session);
      expect(find.byType(BulletKeyboardHints), findsNothing);
      expect(
        tester.testTextInput.hasAnyClients,
        isTrue,
        reason: 'still editing',
      );
      await closeApp(tester);
    });

    testWidgets('the switch in the settings turns them off while editing', (
      tester,
    ) async {
      final (session, _, container) = await _open(tester);
      await _clickInBullet(tester, session);
      expect(find.byType(BulletKeyboardHints), findsOneWidget);
      container.read(settingsPanelProvider.notifier).show(SettingsPane.general);
      await settle(tester);
      await tester.tap(find.byType(RgSwitch).at(2));
      await settle(tester);
      expect(find.byType(BulletKeyboardHints), findsNothing);
      await closeApp(tester);
    });
  });

  group('the settings reach the library', () {
    testWidgets('new resumes take the paper, theme and date style from the '
        'settings the library was given', (tester) async {
      final core = FakeResumeCore();
      final container = await pumpApp(tester, core);
      container
          .read(settingsProvider.notifier)
          .change(
            (settings) => settings.copyWith(
              general: settings.general.copyWith(themeId: 'classic'),
            ),
          );
      await settle(tester);
      expect(core.library.appliedSettings.first.general.themeId, 'standard');
      expect(core.library.appliedSettings.last.general.themeId, 'classic');
      await closeApp(tester);
    });
  });
}
