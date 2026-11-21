import 'package:flutter/foundation.dart';

/// One choice of an `RgSegmentedControl`: a [value] and the [label] shown.
@immutable
class RgSegment<T> {
  /// Creates a segment.
  const RgSegment({
    required this.value,
    required this.label,
    this.enabled = true,
  });

  /// The value reported when the segment is picked.
  final T value;

  /// The text shown in the segment.
  final String label;

  /// Whether the segment can be picked.
  final bool enabled;
}
