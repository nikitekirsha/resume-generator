import 'package:flutter/painting.dart';
import 'package:flutter/foundation.dart';

/// One color of an `RgSwatchPicker`: a [value], its [name] and the [color]
/// painted in the swatch.
@immutable
class RgSwatchOption<T> {
  /// Creates a swatch option.
  const RgSwatchOption({
    required this.value,
    required this.name,
    required this.color,
  });

  /// The value reported when the swatch is picked.
  final T value;

  /// What the color is called, for the tooltip and assistive technology.
  final String name;

  /// The fill of the swatch.
  final Color color;
}
