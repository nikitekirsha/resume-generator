import 'package:flutter/widgets.dart';

import '../icons/rg_icon.dart';
import '../icons/rg_icons.dart';
import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';

/// Which surface a skeleton bar is drawn in.
enum RgSkeletonTone {
  /// `bg/surface`: the bar of a placeholder row on the window background.
  surface,

  /// `bg/raised`: the heading bar, a step lighter than the rows.
  raised,
}

/// A placeholder shown while content loads.
///
/// The default constructor is one rounded bar. [RgSkeleton.outline] is the
/// placeholder of the outline panel (a heading bar and four row bars) and
/// [RgSkeleton.page] is the placeholder of the page with a spinner icon and a
/// message. Skeletons are static: the design has no shimmer.
class RgSkeleton extends StatelessWidget {
  /// A bar [width] by [height].
  const RgSkeleton({
    this.width,
    this.height = rowBarHeight,
    this.tone = RgSkeletonTone.surface,
    super.key,
  }) : _kind = _Kind.bar,
       message = null;

  /// The outline panel placeholder.
  const RgSkeleton.outline({super.key})
    : _kind = _Kind.outline,
      width = null,
      height = null,
      tone = RgSkeletonTone.surface,
      message = null;

  /// The page placeholder showing [message] under a refresh icon; it fills
  /// the space it is given.
  const RgSkeleton.page({required String this.message, super.key})
    : _kind = _Kind.page,
      width = null,
      height = null,
      tone = RgSkeletonTone.surface;

  /// Height of a row bar.
  static const double rowBarHeight = 14;

  /// Height of the heading bar of the outline placeholder.
  static const double headingBarHeight = 10;

  /// Widths of the heading bar and the row bars of the outline placeholder.
  static const List<double> _outlineWidths = [90, 130, 110, 120, 100];

  /// Space between the bars of the outline placeholder.
  static const double _outlineGap = 10;

  final _Kind _kind;

  /// Width of the bar; the bar fills its parent's width when null.
  final double? width;

  /// Height of the bar.
  final double? height;

  /// The surface of the bar.
  final RgSkeletonTone tone;

  /// The message of the page placeholder.
  final String? message;

  @override
  Widget build(BuildContext context) {
    return switch (_kind) {
      _Kind.bar => _bar(width, height!, tone),
      _Kind.outline => ExcludeSemantics(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: _outlineGap,
          children: [
            for (var i = 0; i < _outlineWidths.length; i++)
              _bar(
                _outlineWidths[i],
                i == 0 ? headingBarHeight : rowBarHeight,
                i == 0 ? RgSkeletonTone.raised : RgSkeletonTone.surface,
              ),
          ],
        ),
      ),
      _Kind.page => Semantics(
        label: message,
        container: true,
        child: Container(
          decoration: const BoxDecoration(
            color: RgColors.bgSurface,
            borderRadius: RgRadii.control,
          ),
          alignment: Alignment.center,
          child: ExcludeSemantics(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              spacing: RgSpacing.x3,
              children: [
                const RgIcon(RgIcons.refresh, tone: RgIconTone.accent),
                Text(
                  message!,
                  style: RgTextStyles.bodyLarge.copyWith(
                    color: RgColors.textSecondary,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    };
  }

  static Widget _bar(double? width, double height, RgSkeletonTone tone) {
    return ExcludeSemantics(
      child: Container(
        width: width,
        height: height,
        decoration: BoxDecoration(
          color: tone == RgSkeletonTone.raised
              ? RgColors.bgRaised
              : RgColors.bgSurface,
          borderRadius: RgRadii.chip,
        ),
      ),
    );
  }
}

enum _Kind { bar, outline, page }
