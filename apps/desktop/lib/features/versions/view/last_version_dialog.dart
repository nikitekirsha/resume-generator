import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// Explains why the only version of a resume cannot be deleted.
Future<void> showLastVersionDialog(BuildContext context) =>
    showRgDialog<void>(context, (_) => const LastVersionDialog());

/// "This is the only version": a resume keeps at least one.
class LastVersionDialog extends StatelessWidget {
  /// Creates the dialog.
  const LastVersionDialog({super.key});

  @override
  Widget build(BuildContext context) {
    return RgDialog(
      width: RgConfirmDialog.defaultWidth,
      title: 'This is the only version',
      description:
          'A resume keeps at least one version. Create another one first, then delete this one.',
      actions: [
        RgButton(
          label: 'OK',
          kind: RgButtonKind.primary,
          onPressed: () => Navigator.of(context).pop(),
        ),
      ],
    );
  }
}
