import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/versions/controller/version_flows.dart';
import 'package:resume_generator/src/bridge/api/views.dart';
import 'package:rg_ui/rg_ui.dart';

/// A version in the outline: the row with its screening score, a "…" button while the pointer is
/// over it and a context menu (right click or the button) with "Version settings…", "Fit to the
/// job…", "Duplicate version" and "Delete version…". ⌘D on the focused row duplicates it.
class VersionRow extends ConsumerStatefulWidget {
  /// Shows [version].
  const VersionRow({required this.version, super.key});

  /// The version's row of the outline.
  final VersionRowView version;

  @override
  ConsumerState<VersionRow> createState() => _VersionRowState();
}

class _VersionRowState extends ConsumerState<VersionRow> {
  final RgPopoverController _menu = RgPopoverController();
  bool _hovered = false;

  @override
  void initState() {
    super.initState();
    _menu.addListener(() => setState(() {}));
  }

  @override
  void dispose() {
    _menu.dispose();
    super.dispose();
  }

  VersionRowView get _version => widget.version;

  @override
  Widget build(BuildContext context) {
    final controller = ref.read(editorControllerProvider.notifier);
    final showMore = _hovered || _menu.isOpen;
    return CallbackShortcuts(
      bindings: {
        SingleActivator(
          LogicalKeyboardKey.keyD,
          meta: _isApple,
          control: !_isApple,
        ): () =>
            VersionFlows.duplicate(context, ref, versionId: _version.id),
      },
      child: MouseRegion(
        onEnter: (_) => setState(() => _hovered = true),
        onExit: (_) => setState(() => _hovered = false),
        child: GestureDetector(
          behavior: HitTestBehavior.translucent,
          onSecondaryTap: _menu.show,
          child: RgPopover(
            controller: _menu,
            framed: false,
            gap: RgSelect.menuGap,
            builder: _buildMenu,
            child: Stack(
              alignment: Alignment.centerRight,
              children: [
                RgOutlineRow(
                  icon: RgIcons.doc,
                  label: _version.name,
                  meta: showMore ? null : '${_version.score}',
                  selected: _version.open,
                  onPressed: () => controller.selectVersion(_version.id),
                  onToggleVisibility: null,
                ),
                if (showMore)
                  Padding(
                    padding: const EdgeInsets.only(right: RgSpacing.x1),
                    child: RgTooltip(
                      message: 'More actions',
                      child: RgIconButton(
                        icon: RgIcons.more,
                        label: 'More actions for ${_version.name}',
                        onPressed: _menu.toggle,
                      ),
                    ),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  static bool get _isApple =>
      defaultTargetPlatform == TargetPlatform.macOS ||
      defaultTargetPlatform == TargetPlatform.iOS;

  Widget _buildMenu(BuildContext context) {
    void run(VoidCallback action) {
      _menu.hide();
      action();
    }

    return RgMenu(
      onClose: _menu.hide,
      children: [
        RgMenuItem(
          label: 'Version settings…',
          icon: RgIcons.sliders,
          onPressed: () => run(
            () => VersionFlows.rename(
              this.context,
              ref,
              versionId: _version.id,
              name: _version.name,
            ),
          ),
        ),
        RgMenuItem(
          label: 'Fit to the job…',
          icon: RgIcons.target,
          onPressed: () =>
              run(() => VersionFlows.fitToJob(ref, versionId: _version.id)),
        ),
        RgMenuItem(
          label: 'Duplicate version',
          icon: RgIcons.copy,
          shortcut: const RgKeyCombo('D', command: true),
          onPressed: () => run(
            () => VersionFlows.duplicate(
              this.context,
              ref,
              versionId: _version.id,
            ),
          ),
        ),
        const RgMenuSeparator(),
        RgMenuItem(
          label: 'Delete version…',
          icon: RgIcons.trash,
          kind: RgMenuItemKind.danger,
          onPressed: () => run(
            () => VersionFlows.delete(
              this.context,
              ref,
              versionId: _version.id,
              name: _version.name,
            ),
          ),
        ),
      ],
    );
  }
}
