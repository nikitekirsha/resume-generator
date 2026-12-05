import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/features/import/controller/import_controller.dart';
import 'package:resume_generator/features/import/model/recognition_text.dart';
import 'package:rg_ui/rg_ui.dart';

/// The paste box: the text of a resume and a line saying what would be recognized in it.
class ImportPasteScreen extends ConsumerStatefulWidget {
  /// The paste screen.
  const ImportPasteScreen({super.key});

  @override
  ConsumerState<ImportPasteScreen> createState() => _ImportPasteScreenState();
}

class _ImportPasteScreenState extends ConsumerState<ImportPasteScreen> {
  final TextEditingController _text = TextEditingController();

  static const double _padding = 24;

  @override
  void dispose() {
    _text.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final flow = ref.read(importFlowProvider.notifier);
    final found = ref.read(resumeCoreProvider).recognizeImportText(_text.text);
    final empty = _text.text.trim().isEmpty;
    return Padding(
      padding: const EdgeInsets.all(_padding),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: RgSpacing.x3,
        children: [
          Text(
            tr('Paste the text of your resume'),
            style: RgTextStyles.dialogTitle.copyWith(
              color: RgColors.textPrimary,
            ),
          ),
          Text(
            tr(
              'From a chat, a document or a web form. Headings like Experience and '
              'Education help; dates and bullets are recognized as you paste.',
            ),
            style: RgTextStyles.body.copyWith(color: RgColors.textSecondary),
          ),
          Expanded(
            child: RgTextArea(
              controller: _text,
              kind: RgTextAreaKind.document,
              height: null,
              autofocus: true,
              placeholder: tr('Alex Morgan\nSenior Data Engineer\n...'),
              onChanged: (_) => setState(() {}),
            ),
          ),
          Row(
            spacing: RgSpacing.x2,
            children: [
              Expanded(
                child: Text(
                  recognitionText(found),
                  style: RgTextStyles.hint.copyWith(
                    color: RgColors.textTertiary,
                  ),
                ),
              ),
              RgButton(
                label: tr('Cancel'),
                kind: RgButtonKind.ghost,
                onPressed: flow.cancel,
              ),
              RgButton(
                label: tr('Review what we found'),
                icon: RgIcons.arrowRight,
                kind: RgButtonKind.primary,
                onPressed: empty ? null : () => flow.readText(_text.text),
              ),
            ],
          ),
        ],
      ),
    );
  }
}
