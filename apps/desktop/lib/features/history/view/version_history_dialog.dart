import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/features/history/model/history_text.dart';
import 'package:resume_generator/features/versions/controller/version_actions.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/versions.dart';
import 'package:rg_page/rg_page.dart';
import 'package:rg_ui/rg_ui.dart';

/// Opens the "Version history" dialog.
///
/// Toasts about a restore go to the toaster of [context]: a dialog sits above the window's
/// toast host, so it cannot find one of its own.
Future<void> showVersionHistoryDialog(BuildContext context, {DateTime? now}) {
  final toaster = RgToaster.maybeOf(context);
  return showRgDialog<void>(
    context,
    (_) => VersionHistoryDialog(now: now, toaster: toaster),
  );
}

/// "Version history": the saved states grouped by day, the first page of the selected one and
/// how it differs from the document now, and "Restore this state".
class VersionHistoryDialog extends ConsumerStatefulWidget {
  /// Creates the dialog; [now] is the time the days are counted from (the clock by default) and
  /// [toaster] shows what a restore did.
  const VersionHistoryDialog({this.now, this.toaster, super.key});

  /// Width of the dialog.
  static const double width = 780;

  /// Height of the dialog.
  static const double height = 440;

  /// Width of the list of states.
  static const double listWidth = 340;

  /// The time the days are counted from.
  final DateTime? now;

  /// Where the toast about a restore goes.
  final RgToaster? toaster;

  @override
  ConsumerState<VersionHistoryDialog> createState() =>
      _VersionHistoryDialogState();
}

typedef _Preview = ({SceneDocument scene, DiffSummaryView differs});

class _VersionHistoryDialogState extends ConsumerState<VersionHistoryDialog> {
  static const double _padding = 20;
  static const double _paperHeight = 356;
  static const double _thumbnailMargin = 16;

  late final DateTime _now = widget.now ?? DateTime.now();
  List<SnapshotView>? _states;
  String? _selected;
  final Map<String, Future<_Preview>> _previews = {};

  EditorState? get _editor => ref.read(editorControllerProvider).value;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    final states = await _editor?.session.history();
    if (!mounted || states == null) return;
    setState(() {
      _states = states;
      _selected = states.firstOrNull?.id;
    });
  }

  Future<_Preview> _preview(String id) => _previews.putIfAbsent(id, () async {
    final editor = _editor!;
    final preview = await editor.session.previewState(id);
    final scene = SceneDocument.parse(preview.sceneJson);
    await editor.outlines.prepare(scene);
    return (scene: scene, differs: preview.differs);
  });

  Future<void> _restore(SnapshotView state) async {
    final toaster = widget.toaster;
    final controller = ref.read(editorControllerProvider.notifier);
    final confirmed = await showRgConfirmDialog(
      context,
      title: tr('Go back to this state?'),
      message: tr(
        '{state}. The current state is kept in the history, so you can come back to it.',
        {'state': HistoryText.quoted(state, _now)},
      ),
      confirmLabel: tr('Restore'),
    );
    if (!confirmed || !mounted) return;
    Navigator.of(context).pop();
    try {
      await controller.restoreState(state.id);
      toaster?.show(
        RgToastData(
          message: tr('Restored {state}', {
            'state': HistoryText.quoted(state, _now),
          }),
          actionLabel: tr('Undo'),
          onAction: controller.undo,
        ),
      );
    } on BridgeError catch (error) {
      toaster?.show(
        RgToastData(message: error.message, kind: RgToastKind.error),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final states = _states;
    final selected = states
        ?.where((state) => state.id == _selected)
        .firstOrNull;
    return Semantics(
      container: true,
      scopesRoute: true,
      namesRoute: true,
      label: tr('Version history'),
      explicitChildNodes: true,
      child: RgDialogScope(
        child: SizedBox(
          width: VersionHistoryDialog.width,
          height: VersionHistoryDialog.height,
          child: DecoratedBox(
            decoration: BoxDecoration(
              color: RgColors.bgSurface,
              border: Border.all(color: RgColors.borderDefault),
              borderRadius: RgRadii.dialog,
              boxShadow: RgShadows.dialog,
            ),
            child: ClipRRect(
              borderRadius: RgRadii.dialog,
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  _list(states),
                  Expanded(child: _previewPane(selected)),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _list(List<SnapshotView>? states) {
    final name = _editor?.resumeName ?? '';
    return Container(
      width: VersionHistoryDialog.listWidth,
      padding: const EdgeInsets.fromLTRB(_padding, _padding, _padding, 0),
      decoration: const BoxDecoration(
        color: RgColors.bgSidebar,
        border: Border(right: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: RgSpacing.x1,
        children: [
          Text(
            tr('Version history'),
            style: RgTextStyles.dialogTitle.copyWith(
              color: RgColors.textPrimary,
            ),
          ),
          Text(
            tr('Earlier states of "{name}". Kept for 90 days.', {'name': name}),
            style: RgTextStyles.hint.copyWith(color: RgColors.textTertiary),
          ),
          const SizedBox(height: RgSpacing.x2),
          Expanded(
            child: states == null
                ? const SizedBox.shrink()
                : states.isEmpty
                ? Text(
                    tr(
                      'Nothing has been kept yet. Press ⌘S to keep the current state.',
                    ),
                    style: RgTextStyles.body.copyWith(
                      color: RgColors.textSecondary,
                    ),
                  )
                : ListView(
                    padding: const EdgeInsets.only(bottom: _padding),
                    children: [
                      for (final day in HistoryText.group(states, _now)) ...[
                        Padding(
                          padding: const EdgeInsets.only(
                            top: RgSpacing.x2,
                            bottom: RgSpacing.x1,
                          ),
                          child: Text(
                            day.label.toUpperCase(),
                            style: RgTextStyles.groupLabel.copyWith(
                              color: RgColors.textTertiary,
                            ),
                          ),
                        ),
                        for (final state in day.states)
                          _HistoryItem(
                            state: state,
                            selected: state.id == _selected,
                            onPressed: () =>
                                setState(() => _selected = state.id),
                          ),
                      ],
                    ],
                  ),
          ),
        ],
      ),
    );
  }

  Widget _previewPane(SnapshotView? selected) {
    return Padding(
      padding: const EdgeInsets.all(_padding),
      child: Column(
        spacing: 14,
        children: [
          Container(
            height: _paperHeight,
            alignment: Alignment.center,
            decoration: const BoxDecoration(
              color: RgColors.bgWindow,
              borderRadius: RgRadii.chip,
            ),
            child: selected == null
                ? null
                : FutureBuilder<_Preview>(
                    key: ValueKey(selected.id),
                    future: _preview(selected.id),
                    builder: (context, snapshot) {
                      final preview = snapshot.data;
                      final page = preview?.scene.pages.firstOrNull;
                      if (page == null) return const SizedBox.shrink();
                      return LayoutBuilder(
                        builder: (context, constraints) {
                          final width =
                              page.size.width * RgPageView.pixelsPerPoint;
                          final height =
                              page.size.height * RgPageView.pixelsPerPoint;
                          final zoom = [
                            (constraints.maxWidth - 2 * _thumbnailMargin) /
                                width,
                            (constraints.maxHeight - 2 * _thumbnailMargin) /
                                height,
                          ].reduce((a, b) => a < b ? a : b);
                          return RgPageView(
                            page: page,
                            outlines: _editor!.outlines,
                            zoom: zoom,
                            semanticLabel: tr('First page of {state}', {
                              'state': HistoryText.title(selected),
                            }),
                          );
                        },
                      );
                    },
                  ),
          ),
          if (selected != null)
            FutureBuilder<_Preview>(
              key: ValueKey('footer ${selected.id}'),
              future: _preview(selected.id),
              builder: (context, snapshot) => Row(
                spacing: RgSpacing.x2,
                children: [
                  Expanded(
                    child: Text(
                      snapshot.data == null
                          ? ''
                          : HistoryText.difference(snapshot.data!.differs),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: RgTextStyles.hint.copyWith(
                        color: RgColors.textSecondary,
                      ),
                    ),
                  ),
                  RgButton(
                    label: tr('Restore this state'),
                    kind: RgButtonKind.primary,
                    onPressed: () => _restore(selected),
                  ),
                ],
              ),
            ),
        ],
      ),
    );
  }
}

class _HistoryItem extends StatelessWidget {
  const _HistoryItem({
    required this.state,
    required this.selected,
    required this.onPressed,
  });

  final SnapshotView state;
  final bool selected;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.only(bottom: 2),
      child: RgPressable(
        onPressed: onPressed,
        selected: selected,
        semanticLabel: tr('{state}, {meta}', {
          'state': HistoryText.title(state),
          'meta': HistoryText.meta(state),
        }),
        builder: (context, interaction) => Container(
          padding: const EdgeInsets.symmetric(vertical: 8, horizontal: 10),
          decoration: BoxDecoration(
            color: selected
                ? RgColors.bgSelected
                : (interaction.hovered ? RgColors.bgHover : null),
            borderRadius: RgRadii.control,
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 1,
            children: [
              Text(
                HistoryText.title(state),
                style: RgTextStyles.bodyStrong.copyWith(
                  color: RgColors.textPrimary,
                ),
              ),
              Text(
                HistoryText.meta(state),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: RgTextStyles.small.copyWith(
                  color: RgColors.textSecondary,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
