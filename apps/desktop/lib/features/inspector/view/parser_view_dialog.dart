import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/page_editing/controller/clipboard_access.dart';
import 'package:rg_ui/rg_ui.dart';

/// Shows "What a parser receives": the open version as plain text in reading order, selectable
/// and copyable. [words] is the word count of the page; [toaster] shows "Copied" over the window
/// (the dialog itself sits above the toaster).
Future<void> showParserView(
  BuildContext context, {
  required String text,
  required int words,
  RgToaster? toaster,
}) => showRgDialog<void>(
  context,
  (_) => ParserViewDialog(text: text, words: words, toaster: toaster),
);

/// The dialog "What a parser receives".
class ParserViewDialog extends ConsumerStatefulWidget {
  /// Creates the dialog for [text], a version of [words] words.
  const ParserViewDialog({
    required this.text,
    required this.words,
    this.toaster,
    super.key,
  });

  /// Width of the dialog.
  static const double width = 640;

  /// Height of the text view.
  static const double textHeight = 280;

  /// The plain text.
  final String text;

  /// The page's word count.
  final int words;

  /// Where "Copied" is shown.
  final RgToaster? toaster;

  @override
  ConsumerState<ParserViewDialog> createState() => _ParserViewDialogState();
}

class _ParserViewDialogState extends ConsumerState<ParserViewDialog> {
  late final TextEditingController _text = TextEditingController(
    text: widget.text,
  );

  @override
  void dispose() {
    _text.dispose();
    super.dispose();
  }

  Future<void> _copy() async {
    await ref.read(clipboardProvider).writeText(widget.text);
    widget.toaster?.show(RgToastData(message: tr('Copied')));
    if (mounted) Navigator.of(context).pop();
  }

  @override
  Widget build(BuildContext context) {
    return RgDialog(
      width: ParserViewDialog.width,
      title: tr('What a parser receives'),
      description: tr(
        'The PDF as plain text in reading order. You can paste it into an '
        'application form or an AI assistant.',
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: RgDialog.gap,
        children: [
          RgTextArea(
            controller: _text,
            readOnly: true,
            kind: RgTextAreaKind.document,
            height: ParserViewDialog.textHeight,
          ),
          Row(
            spacing: RgSpacing.x2,
            children: [
              const RgIcon(RgIcons.command),
              Expanded(
                child: Text(
                  trn(
                    widget.words,
                    'Single column, selectable text, {count} word',
                    'Single column, selectable text, {count} words',
                  ),
                  style: RgTextStyles.hint.copyWith(
                    color: RgColors.textTertiary,
                  ),
                ),
              ),
              RgButton(
                label: tr('Close'),
                onPressed: () => Navigator.of(context).pop(),
              ),
              RgButton(
                label: tr('Copy the text'),
                icon: RgIcons.clipboard,
                kind: RgButtonKind.primary,
                onPressed: _copy,
              ),
            ],
          ),
        ],
      ),
    );
  }
}
