import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';

/// The color of the filled part of an [RgProgressBar].
enum RgProgressTone {
  /// The accent color: work in progress, such as reading a file.
  accent,

  /// The success color: a measured result, such as a keyword match.
  success,
}

/// A 4 px bar that shows how far something has come.
///
/// [value] runs from 0 to 1 and is clamped. The bar fills the width it is
/// given. Assistive technology reads the value as a percentage.
class RgProgressBar extends StatelessWidget {
  /// Creates a bar filled to [value].
  const RgProgressBar({
    required this.value,
    this.tone = RgProgressTone.accent,
    this.semanticLabel,
    super.key,
  });

  /// Height of the bar.
  static const double height = 4;

  static const BorderRadius _radius = BorderRadius.all(Radius.circular(2));

  /// How far the bar is filled, from 0 to 1.
  final double value;

  /// The color of the filled part.
  final RgProgressTone tone;

  /// Names what is progressing, for assistive technology.
  final String? semanticLabel;

  @override
  Widget build(BuildContext context) {
    final fraction = value.clamp(0.0, 1.0);
    final fill = switch (tone) {
      RgProgressTone.accent => RgColors.accentDefault,
      RgProgressTone.success => RgColors.statusSuccess,
    };
    return Semantics(
      label: semanticLabel,
      value: '${(fraction * 100).round()}%',
      child: Container(
        height: height,
        decoration: const BoxDecoration(
          color: RgColors.bgRaised,
          borderRadius: _radius,
        ),
        clipBehavior: Clip.antiAlias,
        alignment: Alignment.centerLeft,
        child: FractionallySizedBox(
          widthFactor: fraction,
          heightFactor: 1,
          child: DecoratedBox(
            decoration: BoxDecoration(color: fill, borderRadius: _radius),
          ),
        ),
      ),
    );
  }
}
