import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/shadows.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';
import 'rg_dialog_scope.dart';

/// The panel of a dialog: a title, an optional description, a body and a
/// footer of actions.
///
/// The panel is [width] wide (380 to 780 px in the design) and as tall as its
/// content. [actions] sit in the footer aligned to the right; list the
/// primary action last so it is the right-most. Close the dialog from an
/// action with `Navigator.pop(context, result)`. Present it with
/// [showRgDialog].
class RgDialog extends StatelessWidget {
  /// Creates a dialog panel titled [title].
  const RgDialog({
    required this.width,
    required this.title,
    this.description,
    this.child,
    this.actions = const [],
    super.key,
  });

  /// Padding between the panel border and the content.
  static const double padding = 20;

  /// Space between title, description, body and footer.
  static const double gap = RgSpacing.x4;

  /// Space between footer actions.
  static const double actionGap = RgSpacing.x2;

  /// Line height of the description, 140% in the design.
  static const double _descriptionHeight = 1.4;

  /// The outer width of the panel.
  final double width;

  /// The dialog title.
  final String title;

  /// A sentence or two under the title.
  final String? description;

  /// The body between the description and the footer, for example a form.
  final Widget? child;

  /// The footer buttons, left to right; the primary action goes last.
  final List<Widget> actions;

  @override
  Widget build(BuildContext context) {
    return RgDialogScope(
      child: Semantics(
        container: true,
        scopesRoute: true,
        namesRoute: true,
        label: title,
        explicitChildNodes: true,
        child: SizedBox(
          width: width,
          child: Container(
            padding: const EdgeInsets.all(padding),
            decoration: BoxDecoration(
              color: RgColors.bgSurface,
              border: Border.all(color: RgColors.borderDefault),
              borderRadius: RgRadii.dialog,
              boxShadow: RgShadows.dialog,
            ),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: gap,
              children: [
                Text(
                  title,
                  style: RgTextStyles.dialogTitle.copyWith(
                    color: RgColors.textPrimary,
                  ),
                ),
                if (description != null)
                  Text(
                    description!,
                    style: RgTextStyles.body.copyWith(
                      color: RgColors.textSecondary,
                      height: _descriptionHeight,
                    ),
                  ),
                if (child != null) Flexible(child: child!),
                if (actions.isNotEmpty)
                  Row(
                    mainAxisAlignment: MainAxisAlignment.end,
                    spacing: actionGap,
                    children: actions,
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
