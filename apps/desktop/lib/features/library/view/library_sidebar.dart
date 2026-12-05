import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/agents/controller/agent_server_controller.dart';
import 'package:resume_generator/features/library/controller/library_controller.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/shell/commands/shortcut_catalog.dart';
import 'package:resume_generator/src/bridge/api/library.dart';
import 'package:rg_ui/rg_ui.dart';

/// The sidebar of the library: "All resumes" and "Archived" with their counts and "Recent".
/// At the bottom is the "Settings" row with its shortcut; while the agent server runs, its status
/// line sits above it.
class LibrarySidebar extends ConsumerWidget {
  /// The sidebar for [state]; [onFilter] opens another list.
  const LibrarySidebar({
    required this.state,
    required this.onFilter,
    super.key,
  });

  /// Width from the design (`Sidebar`).
  static const double width = 220;

  static const EdgeInsets _padding = EdgeInsets.fromLTRB(8, 14, 8, 12);

  /// What the library shows now.
  final LibraryState state;

  /// Called with the list the user picked.
  final ValueChanged<LibraryFilterView> onFilter;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return Container(
      width: width,
      padding: _padding,
      decoration: const BoxDecoration(
        color: RgColors.bgSidebar,
        border: Border(right: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 2,
        children: [
          const RgGroupHeader(label: 'LIBRARY'),
          _row(
            RgIcons.folder,
            'All resumes',
            '${state.listing.allCount}',
            LibraryFilterView.all,
          ),
          _row(RgIcons.history, 'Recent', null, LibraryFilterView.recent),
          _row(
            RgIcons.folder,
            'Archived',
            '${state.listing.archivedCount}',
            LibraryFilterView.archived,
          ),
          const Spacer(),
          if (ref.watch(agentServerProvider.select((s) => s.running)))
            const _AgentStatus(),
          RgOutlineRow(
            icon: RgIcons.gear,
            label: 'Settings',
            meta: ref
                .watch(shortcutMapProvider)
                .combo('settings')
                ?.text(defaultTargetPlatform),
            onPressed: () => ref.read(settingsPanelProvider.notifier).show(),
            onToggleVisibility: null,
          ),
        ],
      ),
    );
  }

  Widget _row(
    RgIcons icon,
    String label,
    String? count,
    LibraryFilterView filter,
  ) => RgOutlineRow(
    icon: icon,
    label: label,
    meta: count,
    selected: state.filter == filter,
    onPressed: () => onFilter(filter),
    onToggleVisibility: null,
  );
}

/// "Agent server on" with a green dot (design: `Agent status`).
class _AgentStatus extends StatelessWidget {
  const _AgentStatus();

  static const double _dot = 6;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.all(RgSpacing.x2),
      child: Row(
        spacing: RgSpacing.x2,
        children: [
          const DecoratedBox(
            decoration: BoxDecoration(
              color: RgColors.statusSuccess,
              shape: BoxShape.circle,
            ),
            child: SizedBox.square(dimension: _dot),
          ),
          Text(
            'Agent server on',
            style: RgTextStyles.small.copyWith(color: RgColors.textTertiary),
          ),
        ],
      ),
    );
  }
}
