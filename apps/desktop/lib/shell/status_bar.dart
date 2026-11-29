import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/src/bridge/api/views.dart';
import 'package:rg_ui/rg_ui.dart';

/// The status bar under the editor: save status, pages and words, screening score.
class StatusBar extends ConsumerWidget {
  /// Creates the status bar.
  const StatusBar({super.key});

  /// Height from the design (`Status bar`).
  static const double height = 26;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final status = ref.watch(
      editorControllerProvider.select((editor) => editor.value?.status),
    );
    return Container(
      height: height,
      padding: const EdgeInsets.symmetric(horizontal: RgSpacing.x3),
      decoration: const BoxDecoration(
        color: RgColors.bgSidebar,
        border: Border(top: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: status == null
          ? null
          : Row(
              children: [
                _SaveStatus(status: status.save),
                const SizedBox(width: _gap),
                Text(
                  _pagesAndWords(status),
                  style: RgTextStyles.meta.copyWith(
                    color: RgColors.textTertiary,
                  ),
                ),
                const Spacer(),
                RgBadge(
                  label: 'Screening ${status.screeningScore}',
                  kind: _scoreKind(status.screeningScore),
                ),
              ],
            ),
    );
  }

  static const double _gap = 14;

  static String _pagesAndWords(StatusBarView status) {
    final pages = status.pages == 1 ? 'page' : 'pages';
    final words = status.words == 1 ? 'word' : 'words';
    return '${status.pages} $pages · ${status.words} $words';
  }

  /// Scores from this one up read as good, from [_fairScore] as fair, below as poor.
  static const int _goodScore = 80;
  static const int _fairScore = 60;

  static RgBadgeKind _scoreKind(int score) {
    if (score >= _goodScore) return RgBadgeKind.success;
    if (score >= _fairScore) return RgBadgeKind.warning;
    return RgBadgeKind.danger;
  }
}

class _SaveStatus extends StatelessWidget {
  const _SaveStatus({required this.status});

  final SaveStatusView status;

  static const double _dotSize = 6;
  static const double _dotGap = 6;

  @override
  Widget build(BuildContext context) {
    final (label, color) = switch (status.state) {
      SaveState.saved => ('Saved on this Mac', RgColors.statusSuccess),
      SaveState.saving => ('Saving…', RgColors.textTertiary),
      SaveState.unsaved => ('Unsaved changes', RgColors.statusWarning),
      SaveState.couldNotSave => ('Could not save', RgColors.statusDanger),
      SaveState.changedElsewhere => (
        'Changed in another window',
        RgColors.statusWarning,
      ),
    };
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        DecoratedBox(
          decoration: BoxDecoration(color: color, shape: BoxShape.circle),
          child: const SizedBox.square(dimension: _dotSize),
        ),
        const SizedBox(width: _dotGap),
        Text(
          label,
          style: RgTextStyles.meta.copyWith(color: RgColors.textTertiary),
        ),
      ],
    );
  }
}
