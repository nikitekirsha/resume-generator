import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/import/controller/import_controller.dart';
import 'package:resume_generator/features/library/controller/library_controller.dart';
import 'package:resume_generator/features/library/controller/library_flows.dart';
import 'package:resume_generator/features/library/model/library_item.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/src/bridge/api/library.dart';
import 'package:rg_ui/rg_ui.dart';

import 'resume_card.dart';
import 'resume_thumbnail.dart';

/// The right side of the library: the title of the list with "Import…" and "New resume", the
/// START FROM tiles and the grid of cards, or the notice that there is nothing to show.
class LibraryMain extends ConsumerWidget {
  /// The main area for [state]; the grid reports how many cards fit in a row to [columns], for
  /// the arrow keys.
  const LibraryMain({
    required this.state,
    required this.columns,
    required this.onClearSearch,
    super.key,
  });

  /// Padding from the design (`Main`).
  static const EdgeInsets padding = EdgeInsets.fromLTRB(36, 28, 36, 28);

  /// Space between the header, the start strip and the grid.
  static const double sectionGap = 24;

  /// What the library shows now.
  final LibraryState state;

  /// Receives the number of cards that fit in a row.
  final ValueNotifier<int> columns;

  /// Empties the search box ("Clear search").
  final VoidCallback onClearSearch;

  static String _title(LibraryFilterView filter) => switch (filter) {
    LibraryFilterView.all => 'All resumes',
    LibraryFilterView.recent => 'Recent',
    LibraryFilterView.archived => 'Archived',
  };

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return Container(
      color: RgColors.bgWindow,
      padding: padding,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: sectionGap,
        children: [
          _Header(title: _title(state.filter)),
          Expanded(
            child: SingleChildScrollView(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: sectionGap,
                children: [
                  const StartStrip(),
                  if (state.entries.isNotEmpty)
                    _Grid(state: state, columns: columns)
                  else if (state.searching)
                    _NoResults(query: state.query, onClear: onClearSearch)
                  else
                    _Empty(filter: state.filter),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _Header extends ConsumerWidget {
  const _Header({required this.title});

  final String title;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return Row(
      mainAxisAlignment: MainAxisAlignment.spaceBetween,
      children: [
        Semantics(
          header: true,
          child: Text(
            title,
            style: RgTextStyles.screenTitle.copyWith(
              color: RgColors.textPrimary,
            ),
          ),
        ),
        Row(
          spacing: RgSpacing.x2,
          children: [
            RgButton(
              label: 'Import…',
              icon: RgIcons.upload,
              onPressed: () => ref.read(importFlowProvider.notifier).showDrop(),
            ),
            RgButton(
              label: 'New resume',
              icon: RgIcons.plus,
              kind: RgButtonKind.primary,
              onPressed: () => LibraryFlows.newResume(context, ref),
            ),
          ],
        ),
      ],
    );
  }
}

/// The START FROM strip: Import a file, Paste text, LinkedIn data, Ask an agent and Blank
/// resume, with the keys 1 to 5. "Ask an agent" opens Settings → Agents.
class StartStrip extends ConsumerWidget {
  /// The strip.
  const StartStrip({super.key});

  static const double _gap = 12;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final flow = ref.read(importFlowProvider.notifier);
    Widget tile({
      required RgIcons icon,
      required String title,
      required String hint,
      required String tooltip,
      required String key,
      required VoidCallback onPressed,
    }) => Expanded(
      child: RgTooltip(
        message: tooltip,
        shortcut: RgKeyCombo(key),
        child: RgActionCard(
          icon: icon,
          title: title,
          hint: hint,
          onPressed: onPressed,
        ),
      ),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 10,
      children: [
        Text(
          'START FROM',
          style: RgTextStyles.groupLabel.copyWith(color: RgColors.textTertiary),
        ),
        Row(
          spacing: _gap,
          children: [
            tile(
              icon: RgIcons.upload,
              title: 'Import a file',
              hint: 'PDF, DOCX or plain text',
              tooltip: 'Import a file: or drop one anywhere in this window',
              key: '1',
              onPressed: flow.showDrop,
            ),
            tile(
              icon: RgIcons.clipboard,
              title: 'Paste text',
              hint: 'From a chat, a doc, anywhere',
              tooltip: 'Paste the text of a resume',
              key: '2',
              onPressed: flow.showPaste,
            ),
            tile(
              icon: RgIcons.folder,
              title: 'LinkedIn data',
              hint: 'Drop the ZIP LinkedIn gave you',
              tooltip: 'Import the copy of your data LinkedIn gives you',
              key: '3',
              onPressed: flow.showLinkedIn,
            ),
            tile(
              icon: RgIcons.terminal,
              title: 'Ask an agent',
              hint: 'Claude Code, Cursor and others',
              tooltip:
                  'Connect Claude Code, Cursor or another tool to draft one',
              key: '4',
              onPressed: () => ref
                  .read(settingsPanelProvider.notifier)
                  .show(SettingsPane.agents),
            ),
            tile(
              icon: RgIcons.plus,
              title: 'Blank resume',
              hint: 'Start from an empty page',
              tooltip: 'Start from an empty page',
              key: '5',
              onPressed: () => LibraryFlows.newResume(context, ref),
            ),
          ],
        ),
      ],
    );
  }
}

class _Grid extends ConsumerWidget {
  const _Grid({required this.state, required this.columns});

  final LibraryState state;
  final ValueNotifier<int> columns;

  static const double _gap = 24;
  static const double _cardWidth =
      ResumeThumbnail.width +
      2 * RgThumbnailCard.padding +
      2 * RgThumbnailCard.selectedBorderWidth;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: RgSpacing.x3,
      children: [
        Text(
          'YOUR RESUMES',
          style: RgTextStyles.groupLabel.copyWith(color: RgColors.textTertiary),
        ),
        LayoutBuilder(
          builder: (context, constraints) {
            final fit = ((constraints.maxWidth + _gap) / (_cardWidth + _gap))
                .floor();
            columns.value = fit < 1 ? 1 : fit;
            return Wrap(
              spacing: _gap,
              runSpacing: _gap,
              children: [
                for (final entry in state.entries)
                  ResumeCard(
                    key: ValueKey(keyOf(entry)),
                    entry: entry,
                    selected: keyOf(entry) == state.selected,
                  ),
              ],
            );
          },
        ),
      ],
    );
  }
}

class _Empty extends StatelessWidget {
  const _Empty({required this.filter});

  final LibraryFilterView filter;

  static const double _top = 60;

  @override
  Widget build(BuildContext context) {
    final (title, message) = switch (filter) {
      LibraryFilterView.all => (
        'No resumes yet',
        'Import the one you have, paste its text, or start from a blank page. '
            'You can drop a file on this window at any time.',
      ),
      LibraryFilterView.recent => (
        'Nothing opened lately',
        'Resumes you opened in the last 14 days are listed here.',
      ),
      LibraryFilterView.archived => (
        'Nothing archived',
        'Archive a resume from its menu to keep it out of the way. It stays '
            'here until you bring it back.',
      ),
    };
    return Padding(
      padding: const EdgeInsets.only(top: _top),
      child: RgEmptyState(icon: RgIcons.doc, title: title, message: message),
    );
  }
}

class _NoResults extends StatelessWidget {
  const _NoResults({required this.query, required this.onClear});

  final String query;
  final VoidCallback onClear;

  static const double _top = 120;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.only(top: _top),
      child: RgEmptyState(
        icon: RgIcons.search,
        title: 'Nothing matches “${query.trim()}”',
        message:
            'Search looks at resume names, version names, job titles and employers.',
        actions: [RgButton(label: 'Clear search', onPressed: onClear)],
      ),
    );
  }
}
