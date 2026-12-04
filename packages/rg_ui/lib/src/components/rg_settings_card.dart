import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';

/// A card of settings: an optional header, then rows ([RgSettingsRow]) separated by hairlines.
///
/// Used by the settings panes (design: `Card / New resumes`, `Card / Backups`).
class RgSettingsCard extends StatelessWidget {
  /// A card titled [title] holding [children]; [trailing] sits at the far end of the header.
  const RgSettingsCard({
    required this.children,
    this.title,
    this.trailing,
    super.key,
  });

  /// Radius of the card's corners.
  static const double radius = RgRadii.popoverValue;

  static const EdgeInsets _headerPadding = EdgeInsets.fromLTRB(
    RgSpacing.x4,
    RgSpacing.x3,
    RgSpacing.x4,
    RgSpacing.x1,
  );

  /// The header's title; no header when `null`.
  final String? title;

  /// A widget at the far end of the header, such as a badge.
  final Widget? trailing;

  /// The rows.
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    return DecoratedBox(
      decoration: BoxDecoration(
        color: RgColors.bgSurface,
        border: Border.all(color: RgColors.borderSubtle),
        borderRadius: BorderRadius.circular(radius),
      ),
      child: ClipRRect(
        borderRadius: BorderRadius.circular(radius - 1),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (title != null)
              Padding(
                padding: _headerPadding,
                child: Row(
                  mainAxisAlignment: MainAxisAlignment.spaceBetween,
                  children: [
                    Flexible(
                      child: Semantics(
                        header: true,
                        child: Text(
                          title!,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: RgTextStyles.bannerTitle.copyWith(
                            color: RgColors.textPrimary,
                          ),
                        ),
                      ),
                    ),
                    ?trailing,
                  ],
                ),
              ),
            ...children,
          ],
        ),
      ),
    );
  }
}
