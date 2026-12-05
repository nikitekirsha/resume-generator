import 'package:flutter/widgets.dart';

import '../i18n/rg_strings.dart';
import '../components/rg_button.dart';
import 'rg_dialog.dart';
import 'show_rg_dialog.dart';

/// The weight of the confirming action of an [RgConfirmDialog].
enum RgConfirmKind {
  /// A safe action such as "Restore".
  primary,

  /// A destructive action such as "Delete".
  danger,
}

/// A confirmation: a title, a message, "Cancel" and a confirming action.
///
/// Cancel pops false and the confirming action pops true. Use
/// [showRgConfirmDialog] to present it.
class RgConfirmDialog extends StatelessWidget {
  /// Creates a confirmation asking [title] with an explanation in [message].
  const RgConfirmDialog({
    required this.title,
    required this.message,
    required this.confirmLabel,
    this.cancelLabel,
    this.kind = RgConfirmKind.primary,
    this.width = defaultWidth,
    super.key,
  });

  /// Width of a confirmation, 400 to 420 px.
  static const double defaultWidth = 400;

  /// The question.
  final String title;

  /// What will happen.
  final String message;

  /// The label of the confirming button.
  final String confirmLabel;

  /// The label of the cancelling button.
  final String? cancelLabel;

  /// Whether the confirming action is primary or destructive.
  final RgConfirmKind kind;

  /// The outer width of the dialog.
  final double width;

  @override
  Widget build(BuildContext context) {
    return RgDialog(
      width: width,
      title: title,
      description: message,
      actions: [
        RgButton(
          label: cancelLabel ?? tr('Cancel'),
          kind: RgButtonKind.ghost,
          onPressed: () => Navigator.of(context).pop(false),
        ),
        RgButton(
          label: confirmLabel,
          kind: switch (kind) {
            RgConfirmKind.primary => RgButtonKind.primary,
            RgConfirmKind.danger => RgButtonKind.danger,
          },
          onPressed: () => Navigator.of(context).pop(true),
        ),
      ],
    );
  }
}

/// Shows an [RgConfirmDialog] and completes with true when the user
/// confirmed, false when they cancelled or dismissed it.
Future<bool> showRgConfirmDialog(
  BuildContext context, {
  required String title,
  required String message,
  required String confirmLabel,
  String? cancelLabel,
  RgConfirmKind kind = RgConfirmKind.primary,
  double width = RgConfirmDialog.defaultWidth,
}) async {
  final confirmed = await showRgDialog<bool>(
    context,
    (_) => RgConfirmDialog(
      title: title,
      message: message,
      confirmLabel: confirmLabel,
      cancelLabel: cancelLabel,
      kind: kind,
      width: width,
    ),
  );
  return confirmed ?? false;
}
