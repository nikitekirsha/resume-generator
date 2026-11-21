import 'package:flutter/widgets.dart';
import 'package:flutter_svg/flutter_svg.dart';

import '../tokens/colors.g.dart';
import 'rg_icon_theme.dart';
import 'rg_icons.dart';

/// An icon of the design system, tinted with a tone.
///
/// The tone is [tone] when given, otherwise the one set by the closest
/// [RgIconTheme]. The icon is hidden from semantics unless [semanticLabel] is
/// set.
class RgIcon extends StatelessWidget {
  /// Creates an icon showing [icon].
  const RgIcon(
    this.icon, {
    this.tone,
    this.size,
    this.semanticLabel,
    super.key,
  });

  /// The icon to draw.
  final RgIcons icon;

  /// Overrides the tone from [RgIconTheme].
  final RgIconTone? tone;

  /// Width and height in logical pixels; defaults to [RgIcons.designSize].
  final double? size;

  /// Describes the icon to assistive technology.
  final String? semanticLabel;

  @override
  Widget build(BuildContext context) {
    final color = (tone ?? RgIconTheme.toneOf(context)).color;
    final side = size ?? icon.designSize;
    return SvgPicture.asset(
      icon.assetPath,
      package: 'rg_ui',
      width: side,
      height: side,
      colorFilter: ColorFilter.mode(color, BlendMode.srcIn),
      semanticsLabel: semanticLabel,
      excludeFromSemantics: semanticLabel == null,
    );
  }
}
