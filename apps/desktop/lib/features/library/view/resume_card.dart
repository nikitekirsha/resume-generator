import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/library/controller/library_controller.dart';
import 'package:resume_generator/features/library/controller/library_flows.dart';
import 'package:resume_generator/features/library/model/library_item.dart';
import 'package:resume_generator/features/library/model/resume_meta.dart';
import 'package:resume_generator/shell/file_revealer.dart';
import 'package:resume_generator/src/bridge/api/library.dart';
import 'package:rg_ui/rg_ui.dart';

import 'resume_thumbnail.dart';

/// The time the cards count "today" from; tests replace it.
final libraryClockProvider = Provider<DateTime Function()>(
  (ref) => DateTime.now,
);

/// A resume, a pending import or a damaged file in the grid: its first page, its title, a line
/// of meta text and the menu of a right click.
///
/// A click selects the card, a double click opens it. The menu offers what the keyboard does:
/// Open (↵), Duplicate (⌘D), Export PDF... (⌘E), Download JSON copy, Show in Finder, Archive and
/// Move to Trash (⌘⌫). A pending import offers Review and Discard; a damaged file Show in Finder
/// and, when its id is known, Move to Trash.
class ResumeCard extends ConsumerStatefulWidget {
  /// The card of [entry]; [selected] marks the selected one.
  const ResumeCard({required this.entry, required this.selected, super.key});

  /// What the card shows.
  final LibraryEntry entry;

  /// Whether this is the selected card.
  final bool selected;

  @override
  ConsumerState<ResumeCard> createState() => _ResumeCardState();
}

class _ResumeCardState extends ConsumerState<ResumeCard> {
  LibraryEntry get _entry => widget.entry;

  void _select() =>
      ref.read(libraryControllerProvider.notifier).select(keyOf(_entry));

  @override
  Widget build(BuildContext context) {
    final kind = kindOf(_entry);
    final now = ref.watch(libraryClockProvider)();
    final warning = kind == LibraryItemKind.pendingImport;
    final failed =
        kind == LibraryItemKind.damaged ||
        kind == LibraryItemKind.damagedImport;
    final metaColor = failed
        ? RgColors.statusDanger
        : warning
        ? RgColors.statusWarning
        : RgColors.textTertiary;
    Widget meta = Text(
      resumeMeta(_entry, now),
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
      style: RgTextStyles.small.copyWith(color: metaColor),
    );
    if (kind == LibraryItemKind.resume && _entry.versions.isNotEmpty) {
      meta = RgTooltip(message: versionNames(_entry), child: meta);
    }
    Widget picture = ResumeThumbnail(entry: _entry);
    final hint = switch (kind) {
      LibraryItemKind.resume => tr(
        'Open "{name}". Double-click or press Return',
        {'name': _entry.name},
      ),
      LibraryItemKind.pendingImport => tr(
        'Review "{name}". Double-click or press Return',
        {'name': _entry.name},
      ),
      _ => null,
    };
    if (hint != null) {
      picture = RgTooltip(
        message: hint,
        shortcut: const RgKeyCombo.special(RgSpecialKey.enter),
        child: picture,
      );
    }
    return RgContextMenuRegion(
      onOpen: _select,
      menuBuilder: _buildMenu,
      child: RgThumbnailCard(
        thumbnail: picture,
        thumbnailWidth: ResumeThumbnail.width,
        title: _entry.name,
        meta: meta,
        selected: widget.selected,
        semanticLabel: '${_entry.name}. ${resumeMeta(_entry, now)}',
        onPressed: _select,
        onActivate: () => LibraryFlows.open(context, ref, _entry),
      ),
    );
  }

  Widget _buildMenu(BuildContext context, VoidCallback close) {
    void run(VoidCallback action) {
      close();
      action();
    }

    final entry = _entry;
    final owner = this.context;
    final archived = entry.archived;
    final items = <Widget>[
      if (kindOf(entry) == LibraryItemKind.resume ||
          kindOf(entry) == LibraryItemKind.pendingImport)
        RgMenuItem(
          label: kindOf(entry) == LibraryItemKind.resume
              ? tr('Open')
              : tr('Review'),
          icon: RgIcons.pencil,
          shortcut: const RgKeyCombo.special(RgSpecialKey.enter),
          onPressed: () => run(() => LibraryFlows.open(owner, ref, entry)),
        ),
      if (kindOf(entry) == LibraryItemKind.resume) ...[
        RgMenuItem(
          label: tr('Rename...'),
          icon: RgIcons.type,
          onPressed: () => run(() => LibraryFlows.rename(owner, ref, entry)),
        ),
        RgMenuItem(
          label: tr('Duplicate'),
          icon: RgIcons.copy,
          shortcut: const RgKeyCombo('D', command: true),
          onPressed: () => run(() => LibraryFlows.duplicate(owner, ref, entry)),
        ),
        RgMenuItem(
          label: tr('Export PDF...'),
          icon: RgIcons.download,
          shortcut: const RgKeyCombo('E', command: true),
          onPressed: () => run(() => LibraryFlows.exportPdf(owner, ref, entry)),
        ),
        RgMenuItem(
          label: tr('Download JSON copy'),
          icon: RgIcons.external,
          onPressed: () =>
              run(() => LibraryFlows.exportJson(owner, ref, entry)),
        ),
      ],
      if (entry.file.isNotEmpty)
        RgMenuItem(
          label: revealLabel,
          icon: RgIcons.folder,
          onPressed: () => run(() => LibraryFlows.reveal(ref, entry)),
        ),
      if (kindOf(entry) == LibraryItemKind.resume ||
          (kindOf(entry) == LibraryItemKind.damaged && entry.id != null) ||
          kindOf(entry) == LibraryItemKind.pendingImport ||
          kindOf(entry) == LibraryItemKind.damagedImport)
        const RgMenuSeparator(),
      if (kindOf(entry) == LibraryItemKind.resume)
        RgMenuItem(
          label: archived ? tr('Unarchive') : tr('Archive'),
          icon: RgIcons.minusCircle,
          onPressed: () =>
              run(() => LibraryFlows.toggleArchived(owner, ref, entry)),
        ),
      if (entry.pendingImport)
        RgMenuItem(
          label: tr('Discard import...'),
          icon: RgIcons.trash,
          kind: RgMenuItemKind.danger,
          onPressed: () =>
              run(() => LibraryFlows.discardImport(owner, ref, entry)),
        )
      else if (entry.id != null)
        RgMenuItem(
          label: tr('Move to Trash'),
          icon: RgIcons.trash,
          kind: RgMenuItemKind.danger,
          shortcut: const RgKeyCombo.special(
            RgSpecialKey.backspace,
            command: true,
          ),
          onPressed: () =>
              run(() => LibraryFlows.moveToTrash(owner, ref, entry)),
        ),
    ];
    return RgMenu(onClose: close, children: items);
  }
}
