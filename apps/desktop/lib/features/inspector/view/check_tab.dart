import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/page_editing/controller/clipboard_access.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:rg_ui/rg_ui.dart';

import 'parser_view_dialog.dart';
import 'screening_score.dart';

/// The screening check of the open version: the score, whether the PDF can be exported, what
/// blocks it, what could be better and what is fine.
class CheckTab extends ConsumerWidget {
  /// Creates the tab for [editor].
  const CheckTab({required this.editor, super.key});

  /// The open resume.
  final EditorState editor;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final check = editor.views.check;
    final ui = ref.read(editorUiProvider.notifier);
    final errors = check.errors.length;
    final hints = check.hints.length;
    final title = check.ready ? 'Ready to send' : 'Not ready to export';
    final detail = check.ready
        ? 'Hints, not rules.\n$hints ${hints == 1 ? 'thing' : 'things'} could be better.'
        : '$errors ${errors == 1 ? 'error blocks' : 'errors block'} the PDF, '
              '$hints ${hints == 1 ? 'hint' : 'hints'}';
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: RgSpacing.x4,
      children: [
        Row(
          spacing: RgSpacing.x3,
          children: [
            Text(
              '${check.score}',
              style: RgTextStyles.scoreValue.copyWith(
                color: ScreeningScore.color(check.score),
              ),
            ),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 3,
                children: [
                  Text(
                    title,
                    style: RgTextStyles.cardTitle.copyWith(
                      color: RgColors.textPrimary,
                    ),
                  ),
                  Text(
                    detail,
                    style: RgTextStyles.small.copyWith(
                      color: RgColors.textTertiary,
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 10,
          children: [
            for (final finding in check.errors)
              _Finding(
                finding: finding,
                kind: _FindingKind.error,
                onOpen: _opener(ui, finding),
              ),
            for (final finding in check.passes)
              Row(
                spacing: RgSpacing.x2,
                children: [
                  const RgIcon(RgIcons.check, tone: RgIconTone.success),
                  Expanded(
                    child: Text(
                      finding.title,
                      style: RgTextStyles.body.copyWith(
                        color: RgColors.textPrimary,
                      ),
                    ),
                  ),
                ],
              ),
            for (final finding in check.hints)
              _Finding(
                finding: finding,
                kind: _FindingKind.hint,
                onOpen: _opener(ui, finding),
              ),
          ],
        ),
        RgButton(
          label: 'View as a parser sees it',
          icon: RgIcons.doc,
          expand: true,
          onPressed: () => _viewAsParser(context, ref),
        ),
        RgButton(
          label: 'Copy fields for a form',
          icon: RgIcons.clipboard,
          expand: true,
          onPressed: () => _copyForForm(context, ref),
        ),
      ],
    );
  }

  Future<void> _viewAsParser(BuildContext context, WidgetRef ref) async {
    final toaster = RgToaster.maybeOf(context);
    final text = await ref.read(editorControllerProvider.notifier).plainText();
    if (!context.mounted) return;
    await showParserView(
      context,
      text: text,
      words: editor.views.status.words,
      toaster: toaster,
    );
  }

  /// The Fill a form window is a later stage; until then this copies the plain text, which is
  /// what its "Copy all as text" does.
  Future<void> _copyForForm(BuildContext context, WidgetRef ref) async {
    final toaster = RgToaster.maybeOf(context);
    final text = await ref.read(editorControllerProvider.notifier).plainText();
    await ref.read(clipboardProvider).writeText(text);
    toaster?.show(const RgToastData(message: 'Copied'));
  }

  VoidCallback? _opener(EditorUiController ui, FindingView finding) {
    final target = finding.target;
    return target == null ? null : () => ui.scrollTo(target);
  }
}

enum _FindingKind { error, hint }

class _Finding extends StatelessWidget {
  const _Finding({
    required this.finding,
    required this.kind,
    required this.onOpen,
  });

  final FindingView finding;
  final _FindingKind kind;
  final VoidCallback? onOpen;

  @override
  Widget build(BuildContext context) {
    final error = kind == _FindingKind.error;
    return Container(
      padding: error
          ? const EdgeInsets.fromLTRB(12, 10, 8, 10)
          : const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
      decoration: BoxDecoration(
        color: error ? RgColors.statusDangerBg : RgColors.statusWarningBg,
        border: error ? Border.all(color: RgColors.statusDanger) : null,
        borderRadius: error ? RgRadii.popover : RgRadii.control,
      ),
      child: Row(
        crossAxisAlignment: error
            ? CrossAxisAlignment.center
            : CrossAxisAlignment.start,
        spacing: error ? 10 : RgSpacing.x2,
        children: [
          RgIcon(
            error ? RgIcons.minusCircle : RgIcons.alert,
            tone: error ? RgIconTone.danger : RgIconTone.warning,
          ),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: error ? 1 : 2,
              children: [
                Text(
                  finding.title,
                  style: RgTextStyles.bodyStrong.copyWith(
                    color: error
                        ? RgColors.textPrimary
                        : RgColors.statusWarning,
                  ),
                ),
                if (finding.detail.isNotEmpty)
                  Text(
                    finding.detail,
                    style: RgTextStyles.small.copyWith(
                      color: RgColors.textSecondary,
                    ),
                  ),
              ],
            ),
          ),
          if (onOpen != null)
            RgTooltip(
              message: 'Go to the text and fix it',
              child: RgButton(
                label: 'Open',
                kind: RgButtonKind.ghost,
                onPressed: onOpen,
              ),
            ),
        ],
      ),
    );
  }
}
