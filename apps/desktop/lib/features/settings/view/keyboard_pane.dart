import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/features/settings/model/settings_edit.dart';
import 'package:resume_generator/shell/commands/app_command.dart';
import 'package:resume_generator/shell/commands/shortcut_catalog.dart';
import 'package:rg_ui/rg_ui.dart';

import 'settings_pane_scaffold.dart';

/// The Keyboard pane: every command that has a shortcut, searchable. "Change" waits for the new
/// keys; a shortcut another command already has is refused with "Also used by ..." until that
/// command is changed; "Reset all" goes back to the shipped shortcuts.
class KeyboardPane extends ConsumerStatefulWidget {
  /// Creates the pane.
  const KeyboardPane({super.key});

  @override
  ConsumerState<KeyboardPane> createState() => _KeyboardPaneState();
}

class _KeyboardPaneState extends ConsumerState<KeyboardPane> {
  final TextEditingController _search = TextEditingController();
  String? _recording;
  _Refused? _refused;

  @override
  void dispose() {
    _search.dispose();
    super.dispose();
  }

  void _start(String id) => setState(() {
    _recording = id;
    _refused = null;
  });

  void _cancel() => setState(() => _recording = null);

  void _captured(String id, CommandShortcut shortcut) {
    final map = ref.read(shortcutMapProvider);
    final takenBy = map.takenBy(id, shortcut);
    if (takenBy != null) {
      setState(() {
        _recording = null;
        _refused = _Refused(id, shortcut, takenBy);
      });
      return;
    }
    final entry = shortcutCatalog.firstWhere((entry) => entry.id == id);
    final stored = ShortcutCodec.same(entry.defaultShortcut, shortcut)
        ? null
        : ShortcutCodec.encode(shortcut);
    ref.read(settingsProvider.notifier).change((settings) {
      final overrides = {...settings.keyboardOverrides}..remove(id);
      if (stored != null) overrides[id] = stored;
      return settings.copyWith(keyboardOverrides: overrides);
    });
    setState(() => _recording = null);
  }

  void _resetAll() {
    ref
        .read(settingsProvider.notifier)
        .change((settings) => settings.copyWith(keyboardOverrides: const {}));
    setState(() {
      _recording = null;
      _refused = null;
    });
  }

  @override
  Widget build(BuildContext context) {
    final map = ref.watch(shortcutMapProvider);
    final query = _search.text.trim().toLowerCase();
    final entries = [
      for (final entry in map.entries)
        if (query.isEmpty || entry.title.toLowerCase().contains(query)) entry,
    ];
    return SettingsPaneScaffold(
      title: tr('Keyboard'),
      hint: tr(
        'Every command can be run from the palette; these are the shortcuts. '
        'Click Change, then press the new keys.',
      ),
      padding: SettingsPaneScaffold.hintedPadding,
      gap: 16,
      action: RgButton(label: tr('Reset all'), onPressed: _resetAll),
      children: [
        RgTextField(
          controller: _search,
          placeholder: tr('Search commands'),
          onChanged: (_) => setState(() {}),
        ),
        DecoratedBox(
          decoration: BoxDecoration(
            color: RgColors.bgSurface,
            border: Border.all(color: RgColors.borderSubtle),
            borderRadius: BorderRadius.circular(RgSettingsCard.radius),
          ),
          child: ClipRRect(
            borderRadius: BorderRadius.circular(RgSettingsCard.radius - 1),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (entries.isEmpty)
                  Padding(
                    padding: const EdgeInsets.all(RgSpacing.x4),
                    child: Text(
                      tr('No command matches "{query}".', {
                        'query': _search.text.trim(),
                      }),
                      style: RgTextStyles.body.copyWith(
                        color: RgColors.textSecondary,
                      ),
                    ),
                  ),
                for (var i = 0; i < entries.length; i++)
                  _ShortcutRow(
                    key: ValueKey(entries[i].id),
                    entry: entries[i],
                    shortcut: map.of(entries[i].id),
                    first: i == 0,
                    recording: _recording == entries[i].id,
                    refused: _refused?.id == entries[i].id ? _refused : null,
                    onChange: () => _start(entries[i].id),
                    onCancel: _cancel,
                    onCaptured: (shortcut) =>
                        _captured(entries[i].id, shortcut),
                  ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}

/// A shortcut that was refused because another command has it.
@immutable
class _Refused {
  const _Refused(this.id, this.shortcut, this.takenBy);

  final String id;
  final CommandShortcut shortcut;
  final String takenBy;
}

class _ShortcutRow extends StatelessWidget {
  const _ShortcutRow({
    required this.entry,
    required this.shortcut,
    required this.first,
    required this.recording,
    required this.refused,
    required this.onChange,
    required this.onCancel,
    required this.onCaptured,
    super.key,
  });

  final ShortcutEntry entry;
  final CommandShortcut? shortcut;
  final bool first;
  final bool recording;
  final _Refused? refused;
  final VoidCallback onChange;
  final VoidCallback onCancel;
  final ValueChanged<CommandShortcut> onCaptured;

  static const EdgeInsets _padding = EdgeInsets.symmetric(
    horizontal: RgSpacing.x4,
    vertical: RgSpacing.x2,
  );

  @override
  Widget build(BuildContext context) {
    final shown = refused?.shortcut ?? shortcut;
    final title = Expanded(
      child: Text(
        entry.title,
        style: RgTextStyles.body.copyWith(color: RgColors.textPrimary),
      ),
    );
    if (recording) {
      return _KeyCapture(
        onCaptured: onCaptured,
        onCancel: onCancel,
        child: DecoratedBox(
          decoration: const BoxDecoration(
            color: RgColors.bgSelected,
            border: Border.symmetric(
              horizontal: BorderSide(color: RgColors.borderFocus),
            ),
          ),
          child: Padding(
            padding: _padding,
            child: Row(
              spacing: RgSpacing.x2,
              children: [
                title,
                Text(
                  tr('Press the new shortcut...'),
                  style: RgTextStyles.hint.copyWith(color: RgColors.textAccent),
                ),
                RgButton(
                  label: tr('Cancel'),
                  kind: RgButtonKind.ghost,
                  onPressed: onCancel,
                ),
              ],
            ),
          ),
        ),
      );
    }
    return DecoratedBox(
      decoration: BoxDecoration(
        border: first
            ? null
            : const Border(top: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: Padding(
        padding: _padding,
        child: Row(
          spacing: RgSpacing.x2,
          children: [
            title,
            if (refused != null)
              RgBadge(
                label: tr('Also used by {name}', {'name': refused!.takenBy}),
                kind: RgBadgeKind.warning,
              ),
            if (shown != null) RgShortcut(shown.combo),
            Semantics(
              label: tr('Change the shortcut of {name}', {'name': entry.title}),
              child: RgButton(
                label: tr('Change'),
                kind: RgButtonKind.ghost,
                onPressed: entry.fixed ? null : onChange,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Takes the next key combination typed while it is shown. Escape cancels; modifier keys alone
/// and keys that cannot be a shortcut are ignored, and every key is kept from the rest of the
/// window meanwhile.
class _KeyCapture extends StatelessWidget {
  const _KeyCapture({
    required this.onCaptured,
    required this.onCancel,
    required this.child,
  });

  final ValueChanged<CommandShortcut> onCaptured;
  final VoidCallback onCancel;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return Focus(
      autofocus: true,
      onKeyEvent: (node, event) {
        if (event is! KeyDownEvent) return KeyEventResult.handled;
        if (event.logicalKey == LogicalKeyboardKey.escape) {
          onCancel();
          return KeyEventResult.handled;
        }
        final keyboard = HardwareKeyboard.instance;
        final shortcut = ShortcutCodec.fromKey(
          RgKeyActivator.keyOf(event),
          meta: keyboard.isMetaPressed,
          controlKey: keyboard.isControlPressed,
          alt: keyboard.isAltPressed,
          shift: keyboard.isShiftPressed,
          apple: usesCommandKey,
        );
        if (shortcut != null) onCaptured(shortcut);
        return KeyEventResult.handled;
      },
      child: child,
    );
  }
}
