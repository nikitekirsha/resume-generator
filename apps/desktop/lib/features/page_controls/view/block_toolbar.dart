import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:rg_ui/rg_ui.dart';

import '../model/page_blocks.dart';

/// The toolbar above the entry or section under the pointer: move up and down, hide in this
/// version, section settings, duplicate (entries only; dimmed on a section), delete, and the
/// ghost button that adds the next entry.
class BlockToolbar extends StatelessWidget {
  /// A toolbar for [block].
  const BlockToolbar({
    required this.block,
    required this.versionName,
    required this.onMoveUp,
    required this.onMoveDown,
    required this.onHide,
    required this.onDuplicate,
    required this.onSettings,
    required this.onDelete,
    required this.onAdd,
    super.key,
  });

  /// The entry or the section.
  final PageBlock block;

  /// The open version, for "Hide in "Senior" only".
  final String versionName;

  /// Moves the block up.
  final VoidCallback onMoveUp;

  /// Moves the block down.
  final VoidCallback onMoveDown;

  /// Hides the block in the open version.
  final VoidCallback onHide;

  /// Copies the entry.
  final VoidCallback onDuplicate;

  /// Opens the settings of the section (of the entry's section for an entry).
  final VoidCallback onSettings;

  /// Asks to delete the block.
  final VoidCallback onDelete;

  /// Adds the next entry, group or item.
  final VoidCallback onAdd;

  /// The tooltip of the settings button.
  static String get settingsTooltip =>
      tr('Section settings: how the items show, the label before keywords');

  /// The label of the ghost button for what a section holds.
  static String addLabel(BodyKindView? body) => switch (body) {
    BodyKindView.skillGroups => tr('Add a group'),
    BodyKindView.languages => tr('Add a language'),
    BodyKindView.items => tr('Add an item'),
    _ => tr('Add an entry'),
  };

  @override
  Widget build(BuildContext context) {
    final entry = block.kind == PageBlockKind.entry;
    Widget button(
      RgIcons icon,
      String label,
      VoidCallback? onPressed, {
      String? tooltip,
      RgKeyCombo? shortcut,
    }) => RgTooltip(
      message: tooltip ?? label,
      shortcut: shortcut,
      child: RgIconButton(icon: icon, label: label, onPressed: onPressed),
    );
    return RgFloatingToolbar(
      children: [
        button(
          RgIcons.chevronUp,
          tr('Move up'),
          onMoveUp,
          shortcut: const RgKeyCombo.special(
            RgSpecialKey.arrowUp,
            option: true,
          ),
        ),
        button(
          RgIcons.chevronDown,
          tr('Move down'),
          onMoveDown,
          shortcut: const RgKeyCombo.special(
            RgSpecialKey.arrowDown,
            option: true,
          ),
        ),
        button(
          RgIcons.eyeOff,
          tr('Hide in "{version}" only', {'version': versionName}),
          onHide,
        ),
        button(
          RgIcons.sliders,
          tr('Section settings'),
          onSettings,
          tooltip: settingsTooltip,
        ),
        button(
          RgIcons.copy,
          entry ? tr('Duplicate this entry') : tr('Duplicate this section'),
          entry ? onDuplicate : null,
          shortcut: const RgKeyCombo('D', command: true),
        ),
        button(
          RgIcons.trash,
          entry ? tr('Delete this entry') : tr('Delete this section'),
          onDelete,
          shortcut: const RgKeyCombo.special(
            RgSpecialKey.backspace,
            command: true,
          ),
        ),
        if (block.body != BodyKindView.prose &&
            (entry || block.kind == PageBlockKind.section)) ...[
          const RgToolbarDivider(),
          RgButton(
            label: addLabel(block.body),
            icon: RgIcons.plus,
            kind: RgButtonKind.ghost,
            onPressed: onAdd,
          ),
        ],
      ],
    );
  }

  /// Height of the toolbar.
  static const double height = 36;

  /// How far the toolbar sits above the block's top edge.
  static const double overlap = 8;

  /// Whether the platform names its keys with symbols.
  static bool get apple =>
      defaultTargetPlatform == TargetPlatform.macOS ||
      defaultTargetPlatform == TargetPlatform.iOS;
}
