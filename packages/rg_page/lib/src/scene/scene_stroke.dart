import 'dart:ui';

import 'scene_json.dart';

/// An outline: width and color in points, and an optional dash pattern.
final class SceneStroke {
  /// A stroke of [width] points in [color], dashed with [dashOn] and [dashOff] when both are set.
  const SceneStroke({
    required this.width,
    required this.color,
    this.dashOn,
    this.dashOff,
  }) : assert(
         (dashOn == null) == (dashOff == null),
         'a dash needs both lengths',
       );

  /// Reads `{width, color, dash?}` where `dash` is `[on, off]`.
  factory SceneStroke.read(SceneJson json) {
    final dash = json.optionalField('dash')?.list();
    if (dash != null && dash.length != 2) {
      throw json
          .field('dash')
          .error('expected [on, off], found ${dash.length} values');
    }
    return SceneStroke(
      width: json.field('width').nonNegativeNumber(),
      color: json.field('color').color(),
      dashOn: dash?[0].nonNegativeNumber(),
      dashOff: dash?[1].nonNegativeNumber(),
    );
  }

  /// Line width in points.
  final double width;

  /// Line color.
  final Color color;

  /// Length of a dash in points, or `null` for a solid line.
  final double? dashOn;

  /// Length of the gap after a dash in points, or `null` for a solid line.
  final double? dashOff;

  /// Whether the line is broken into dashes.
  bool get isDashed => dashOn != null;
}
