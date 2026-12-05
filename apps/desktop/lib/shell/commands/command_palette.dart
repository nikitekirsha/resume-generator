import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/src/bridge/api/library.dart';
import 'package:rg_ui/rg_ui.dart';

import 'app_command.dart';
import 'command_registry.dart';
import 'fuzzy_match.dart';

/// Opens the command palette over the window and runs the command the user picks, after the
/// palette has closed so the command's toasts and dialogs belong to the window.
Future<void> showCommandPalette(BuildContext context, WidgetRef ref) async {
  var resumes = <LibraryEntry>[];
  try {
    final library = await ref.read(libraryProvider.future);
    resumes = [
      for (final entry in await library.list())
        if (!entry.damaged && !entry.pendingImport) entry,
    ];
  } on Object {
    // The palette still lists its commands without the resumes.
  }
  if (!context.mounted) return;
  final commands = appCommands(ref, openPalette: () {}, resumes: resumes);
  final host = CommandHost(ref, context);
  final picked = await showRgDialog<AppCommand>(
    context,
    (_) => CommandPalette(
      commands: commands,
      recent: ref.read(recentCommandsProvider),
    ),
    alignment: Alignment.topCenter,
    barrierLabel: tr('Close the command palette'),
  );
  if (picked == null || !context.mounted) return;
  ref.read(recentCommandsProvider.notifier).record(picked.id);
  picked.run(host);
}

/// One line of the palette: a command and where the query matched its title.
@immutable
final class PaletteRow {
  /// A row for [command] with [matched] characters of its title highlighted.
  const PaletteRow(this.command, this.matched);

  /// The command.
  final AppCommand command;

  /// Positions in the title of the characters the query matched.
  final List<int> matched;
}

/// A group of rows under one label.
@immutable
final class PaletteGroup {
  /// A group named [label] of [rows].
  const PaletteGroup(this.label, this.rows);

  /// The group's name.
  final String label;

  /// The rows.
  final List<PaletteRow> rows;
}

/// The groups the palette shows for [query].
///
/// With nothing typed, the commands run lately come first as "Recent", then the rest by group.
/// With a query, only commands whose title contains it as a subsequence are listed, the best
/// match first in each group and the group with the best match first; ties go to the command
/// used more recently. Commands that are disabled or not for the palette never appear.
List<PaletteGroup> paletteGroups(
  List<AppCommand> commands,
  String query, {
  List<String> recent = const [],
}) {
  final listed = [
    for (final command in commands)
      if (command.inPalette && command.enabled) command,
  ];
  int recency(AppCommand command) {
    final at = recent.indexOf(command.id);
    return at < 0 ? recent.length : at;
  }

  if (query.trim().isEmpty) {
    final recentRows = <PaletteRow>[
      for (final id in recent)
        for (final command in listed)
          if (command.id == id) PaletteRow(command, const []),
    ];
    final used = {for (final row in recentRows) row.command.id};
    final groups = <String, List<PaletteRow>>{};
    for (final command in listed) {
      if (used.contains(command.id)) continue;
      groups
          .putIfAbsent(command.group, () => [])
          .add(PaletteRow(command, const []));
    }
    return [
      if (recentRows.isNotEmpty) PaletteGroup(tr('Recent'), recentRows),
      for (final entry in groups.entries) PaletteGroup(entry.key, entry.value),
    ];
  }

  final scored = <({PaletteRow row, int score})>[];
  for (final command in listed) {
    final match = fuzzyMatch(query, command.title);
    if (match != null) {
      scored.add((row: PaletteRow(command, match.indices), score: match.score));
    }
  }
  scored.sort((a, b) {
    final byScore = b.score.compareTo(a.score);
    return byScore != 0
        ? byScore
        : recency(a.row.command).compareTo(recency(b.row.command));
  });
  final groups = <String, List<PaletteRow>>{};
  for (final item in scored) {
    groups.putIfAbsent(item.row.command.group, () => []).add(item.row);
  }
  return [
    for (final entry in groups.entries) PaletteGroup(entry.key, entry.value),
  ];
}

/// The command palette: a search field, results in groups, arrow keys and Return.
class CommandPalette extends StatefulWidget {
  /// Creates a palette over [commands]; [recent] are the ids of the commands run lately.
  const CommandPalette({
    required this.commands,
    this.recent = const [],
    super.key,
  });

  /// Width of the palette.
  static const double width = 560;

  /// Height of a result row.
  static const double rowHeight = 28;

  /// The most the results list shows before it scrolls.
  static const double maxResultsHeight = 340;

  /// Everything the palette can run.
  final List<AppCommand> commands;

  /// Ids of the commands run lately, newest first.
  final List<String> recent;

  @override
  State<CommandPalette> createState() => _CommandPaletteState();
}

class _CommandPaletteState extends State<CommandPalette> {
  final TextEditingController _query = TextEditingController();
  final FocusNode _field = FocusNode();
  final ScrollController _scroll = ScrollController();
  int _selected = 0;

  List<PaletteGroup> get _groups =>
      paletteGroups(widget.commands, _query.text, recent: widget.recent);

  List<PaletteRow> get _rows => [for (final group in _groups) ...group.rows];

  @override
  void dispose() {
    _query.dispose();
    _field.dispose();
    _scroll.dispose();
    super.dispose();
  }

  void _typed(String _) => setState(() => _selected = 0);

  void _move(int delta) {
    final count = _rows.length;
    if (count == 0) return;
    setState(() => _selected = (_selected + delta) % count);
    _scrollToSelected();
  }

  void _scrollToSelected() {
    // Rows are 28 high, 1 apart; group labels add a little. Keep the selection roughly in view.
    final target = _selected * (CommandPalette.rowHeight + 1);
    if (!_scroll.hasClients) return;
    final top = _scroll.offset;
    final bottom = top + CommandPalette.maxResultsHeight - 80;
    if (target < top) {
      _scroll.jumpTo(target);
    } else if (target > bottom) {
      _scroll.jumpTo(target - CommandPalette.maxResultsHeight + 120);
    }
  }

  bool _done = false;

  void _run(AppCommand command) {
    if (_done) return;
    _done = true;
    Navigator.of(context).pop(command);
  }

  void _runSelected() {
    final rows = _rows;
    if (rows.isNotEmpty) {
      _run(rows[_selected.clamp(0, rows.length - 1)].command);
    }
  }

  KeyEventResult _onKey(FocusNode node, KeyEvent event) {
    if (event is! KeyDownEvent && event is! KeyRepeatEvent) {
      return KeyEventResult.ignored;
    }
    if (event.logicalKey == LogicalKeyboardKey.arrowDown) {
      _move(1);
      return KeyEventResult.handled;
    }
    if (event.logicalKey == LogicalKeyboardKey.arrowUp) {
      _move(-1);
      return KeyEventResult.handled;
    }
    if (event is KeyDownEvent &&
        (event.logicalKey == LogicalKeyboardKey.enter ||
            event.logicalKey == LogicalKeyboardKey.numpadEnter)) {
      _runSelected();
      return KeyEventResult.handled;
    }
    return KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) {
    final groups = _groups;
    final rows = [for (final group in groups) ...group.rows];
    final selected = rows.isEmpty ? -1 : _selected.clamp(0, rows.length - 1);
    var index = 0;
    final results = <Widget>[];
    for (final group in groups) {
      results.add(
        Padding(
          padding: const EdgeInsets.fromLTRB(8, 6, 8, 4),
          child: Text(
            group.label.toUpperCase(),
            style: RgTextStyles.groupLabel.copyWith(
              color: RgColors.textTertiary,
            ),
          ),
        ),
      );
      for (final row in group.rows) {
        final at = index++;
        results.add(
          _ResultRow(
            row: row,
            selected: at == selected,
            onHover: () => setState(() => _selected = at),
            onPressed: () => _run(row.command),
          ),
        );
      }
    }
    return Semantics(
      container: true,
      scopesRoute: true,
      namesRoute: true,
      label: tr('Command palette'),
      explicitChildNodes: true,
      child: Padding(
        padding: const EdgeInsets.only(top: 60),
        child: SizedBox(
          width: CommandPalette.width,
          child: DecoratedBox(
            decoration: BoxDecoration(
              color: RgColors.bgRaised,
              border: Border.all(color: RgColors.borderDefault),
              borderRadius: RgRadii.dialog,
              boxShadow: RgShadows.dialog,
            ),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                _InputRow(
                  controller: _query,
                  focusNode: _field,
                  onKey: _onKey,
                  onChanged: _typed,
                  onSubmitted: _runSelected,
                ),
                ConstrainedBox(
                  constraints: const BoxConstraints(
                    maxHeight: CommandPalette.maxResultsHeight,
                  ),
                  child: results.isEmpty
                      ? Padding(
                          padding: const EdgeInsets.all(RgSpacing.x4),
                          child: Text(
                            tr('Nothing matches "{query}"', {
                              'query': _query.text.trim(),
                            }),
                            style: RgTextStyles.body.copyWith(
                              color: RgColors.textTertiary,
                            ),
                          ),
                        )
                      : SingleChildScrollView(
                          controller: _scroll,
                          padding: const EdgeInsets.all(6),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.stretch,
                            spacing: 1,
                            children: results,
                          ),
                        ),
                ),
                const _Footer(),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _InputRow extends StatelessWidget {
  const _InputRow({
    required this.controller,
    required this.focusNode,
    required this.onKey,
    required this.onChanged,
    required this.onSubmitted,
  });

  final TextEditingController controller;
  final FocusNode focusNode;
  final FocusOnKeyEventCallback onKey;
  final ValueChanged<String> onChanged;
  final VoidCallback onSubmitted;

  @override
  Widget build(BuildContext context) {
    return Container(
      height: 46,
      padding: const EdgeInsets.symmetric(horizontal: 14),
      decoration: const BoxDecoration(
        border: Border(bottom: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: Row(
        spacing: 10,
        children: [
          const RgIcon(RgIcons.search, tone: RgIconTone.secondary),
          Expanded(
            child: Focus(
              onKeyEvent: onKey,
              child: Semantics(
                textField: true,
                label: tr('Search commands, resumes and sections'),
                child: EditableText(
                  controller: controller,
                  focusNode: focusNode,
                  autofocus: true,
                  style: RgTextStyles.commandInput.copyWith(
                    color: RgColors.textPrimary,
                  ),
                  cursorColor: RgColors.accentDefault,
                  backgroundCursorColor: RgColors.bgRaised,
                  selectionColor: RgColors.accentDefault.withValues(
                    alpha: 0.35,
                  ),
                  textInputAction: TextInputAction.done,
                  onChanged: onChanged,
                  onSubmitted: (_) => onSubmitted(),
                ),
              ),
            ),
          ),
          const RgKbd.text('esc'),
        ],
      ),
    );
  }
}

class _ResultRow extends StatelessWidget {
  const _ResultRow({
    required this.row,
    required this.selected,
    required this.onHover,
    required this.onPressed,
  });

  final PaletteRow row;
  final bool selected;
  final VoidCallback onHover;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    final command = row.command;
    final shortcut = command.shortcut;
    return MouseRegion(
      onHover: (_) => selected ? null : onHover(),
      child: Semantics(
        button: true,
        selected: selected,
        label: command.title,
        excludeSemantics: true,
        onTap: onPressed,
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: onPressed,
          child: Container(
            height: CommandPalette.rowHeight,
            padding: const EdgeInsets.symmetric(horizontal: 8),
            decoration: BoxDecoration(
              color: selected ? RgColors.bgPressed : null,
              borderRadius: BorderRadius.circular(5),
            ),
            child: Row(
              spacing: 8,
              children: [
                RgIcon(command.icon, tone: RgIconTone.secondary),
                Expanded(
                  child: _Highlighted(
                    text: command.title,
                    matched: row.matched,
                  ),
                ),
                if (shortcut != null)
                  Text(
                    shortcut.combo.text(defaultTargetPlatform),
                    style: RgTextStyles.caption.copyWith(
                      color: RgColors.textTertiary,
                    ),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// A title with the characters the query matched drawn in the accent color and bold.
class _Highlighted extends StatelessWidget {
  const _Highlighted({required this.text, required this.matched});

  final String text;
  final List<int> matched;

  @override
  Widget build(BuildContext context) {
    final base = RgTextStyles.body.copyWith(color: RgColors.textPrimary);
    if (matched.isEmpty) {
      return Text(
        text,
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: base,
      );
    }
    final marked = matched.toSet();
    final highlight = base.copyWith(
      color: RgColors.textAccent,
      fontWeight: FontWeight.w600,
    );
    return Text.rich(
      TextSpan(
        children: [
          for (var i = 0; i < text.length; i++)
            TextSpan(
              text: text[i],
              style: marked.contains(i) ? highlight : base,
            ),
        ],
      ),
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
    );
  }
}

class _Footer extends StatelessWidget {
  const _Footer();

  @override
  Widget build(BuildContext context) {
    return Container(
      height: 32,
      padding: const EdgeInsets.symmetric(horizontal: 14),
      alignment: Alignment.centerLeft,
      decoration: const BoxDecoration(
        border: Border(top: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: Text(
        tr('↑↓ navigate    ↵ run    esc close'),
        style: RgTextStyles.caption.copyWith(color: RgColors.textTertiary),
      ),
    );
  }
}
