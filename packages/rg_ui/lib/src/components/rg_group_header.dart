import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';

/// The small uppercase label above a group of rows or controls, with an
/// optional count at the far end ("26 of 29").
///
/// [label] is set in uppercase here, so it is written as normal text. The
/// default [padding] is the outline panel's header; the inspector sections
/// use [inspectorPadding], which has no side inset because the controls
/// below align with the label.
class RgGroupHeader extends StatelessWidget {
  /// Creates a header labelled [label].
  const RgGroupHeader({
    required this.label,
    this.trailing,
    this.padding = panelPadding,
    super.key,
  });

  /// Padding in a side panel: 8 px at the sides, 4 px below.
  static const EdgeInsets panelPadding = EdgeInsets.fromLTRB(
    RgSpacing.x2,
    0,
    RgSpacing.x2,
    RgSpacing.x1,
  );

  /// Padding in an inspector section: 6 px below only.
  static const EdgeInsets inspectorPadding = EdgeInsets.only(bottom: 6);

  /// The group name.
  final String label;

  /// A short text at the end of the row, such as a count.
  final String? trailing;

  /// Space around the row.
  final EdgeInsets padding;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      header: true,
      child: Padding(
        padding: padding,
        child: Row(
          mainAxisAlignment: MainAxisAlignment.spaceBetween,
          children: [
            Flexible(
              child: Text(
                label.toUpperCase(),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: RgTextStyles.groupLabel.copyWith(
                  color: RgColors.textTertiary,
                ),
              ),
            ),
            if (trailing != null)
              Text(
                trailing!,
                style: RgTextStyles.caption.copyWith(
                  color: RgColors.textTertiary,
                ),
              ),
          ],
        ),
      ),
    );
  }
}
