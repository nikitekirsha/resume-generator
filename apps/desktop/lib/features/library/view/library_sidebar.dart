import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/library/controller/library_controller.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/shell/commands/shortcut_catalog.dart';
import 'package:resume_generator/src/bridge/api/library.dart';
import 'package:rg_ui/rg_ui.dart';

/// The sidebar of the library: "All resumes" and "Archived" with their counts and "Recent".
/// The settings gear sits at the bottom right; the agent server's status joins it in stage 9.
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
          Align(
            alignment: Alignment.centerRight,
            child: RgTooltip(
              message: 'Settings',
              shortcut: ref.watch(shortcutMapProvider).combo('settings'),
              child: RgIconButton(
                icon: RgIcons.gear,
                label: 'Settings',
                onPressed: () =>
                    ref.read(settingsPanelProvider.notifier).show(),
              ),
            ),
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
