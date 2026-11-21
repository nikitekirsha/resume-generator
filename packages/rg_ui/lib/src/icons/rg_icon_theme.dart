import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';

/// Sets the tone of the [RgIcon]s below it, like the design's Icon variable
/// modes.
///
/// Components wrap their content in an [RgIconTheme] so that icons follow the
/// component's state (for example a disabled button uses
/// [RgIconTone.disabled]).
class RgIconTheme extends InheritedWidget {
  /// Creates a theme that applies [tone] to icons in [child].
  const RgIconTheme({required this.tone, required super.child, super.key});

  /// The tone icons use unless they are given one explicitly.
  final RgIconTone tone;

  /// The tone of the closest [RgIconTheme], or [RgIconTone.secondary] when
  /// there is none.
  static RgIconTone toneOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<RgIconTheme>()?.tone ??
      RgIconTone.secondary;

  @override
  bool updateShouldNotify(RgIconTheme oldWidget) => tone != oldWidget.tone;
}
