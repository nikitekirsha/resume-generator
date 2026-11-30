import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/import/controller/import_controller.dart';
import 'package:rg_ui/rg_ui.dart';

/// What a drop zone says: an icon, a title, a hint and what to do instead of dragging.
class DropZoneContent extends StatelessWidget {
  /// The content of a drop zone titled [title].
  const DropZoneContent({
    required this.title,
    required this.hint,
    required this.actions,
    this.hintStyle,
    this.iconSize = 28,
    this.titleStyle = RgTextStyles.emptyStateTitle,
    super.key,
  });

  /// The headline.
  final String title;

  /// The line under it.
  final String hint;

  /// The buttons.
  final List<Widget> actions;

  /// The hint's style; the body text when null.
  final TextStyle? hintStyle;

  /// The upload icon's size.
  final double iconSize;

  /// The headline's style.
  final TextStyle titleStyle;

  @override
  Widget build(BuildContext context) {
    return Column(
      mainAxisSize: MainAxisSize.min,
      spacing: 14,
      children: [
        RgIcon(RgIcons.upload, tone: RgIconTone.accent, size: iconSize),
        Text(
          title,
          textAlign: TextAlign.center,
          style: titleStyle.copyWith(color: RgColors.textPrimary),
        ),
        Text(
          hint,
          textAlign: TextAlign.center,
          style: (hintStyle ?? RgTextStyles.body).copyWith(
            color: RgColors.textSecondary,
          ),
        ),
        Row(
          mainAxisSize: MainAxisSize.min,
          spacing: RgSpacing.x2,
          children: actions,
        ),
      ],
    );
  }
}

/// The text of the two drop screens that names what can be dropped.
const String dropHint =
    'PDF, DOCX, plain text, or the ZIP from LinkedIn’s “Get a copy of your data”';

/// "Drop your resume here" with "Choose file…" and "Paste text".
class ImportDropScreen extends ConsumerWidget {
  /// The drop screen.
  const ImportDropScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final flow = ref.read(importFlowProvider.notifier);
    return RgDropZone(
      child: DropZoneContent(
        title: 'Drop your resume here',
        hint: dropHint,
        actions: [
          RgButton(
            label: 'Choose file…',
            icon: RgIcons.folder,
            kind: RgButtonKind.primary,
            onPressed: flow.chooseFile,
          ),
          RgButton(
            label: 'Paste text',
            icon: RgIcons.clipboard,
            onPressed: flow.showPaste,
          ),
        ],
      ),
    );
  }
}
