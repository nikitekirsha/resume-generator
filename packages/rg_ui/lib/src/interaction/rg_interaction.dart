import 'package:flutter/foundation.dart';

/// The interaction state of a control, derived from pointer and keyboard
/// input.
///
/// Components choose their colors from this state instead of taking hover,
/// pressed or focus flags as parameters.
@immutable
class RgInteraction {
  /// Creates an interaction state.
  const RgInteraction({
    this.enabled = true,
    this.hovered = false,
    this.pressed = false,
    this.focusVisible = false,
  });

  /// Whether the control accepts input.
  final bool enabled;

  /// Whether a pointer is over the control.
  final bool hovered;

  /// Whether a pointer or key is pressing the control.
  final bool pressed;

  /// Whether the control has keyboard focus and the focus should be shown.
  ///
  /// False when focus came from a pointer, so clicked controls do not show a
  /// focus ring.
  final bool focusVisible;

  /// Returns a copy with the given fields replaced.
  RgInteraction copyWith({
    bool? enabled,
    bool? hovered,
    bool? pressed,
    bool? focusVisible,
  }) {
    return RgInteraction(
      enabled: enabled ?? this.enabled,
      hovered: hovered ?? this.hovered,
      pressed: pressed ?? this.pressed,
      focusVisible: focusVisible ?? this.focusVisible,
    );
  }

  @override
  bool operator ==(Object other) =>
      other is RgInteraction &&
      other.enabled == enabled &&
      other.hovered == hovered &&
      other.pressed == pressed &&
      other.focusVisible == focusVisible;

  @override
  int get hashCode => Object.hash(enabled, hovered, pressed, focusVisible);

  @override
  String toString() =>
      'RgInteraction(enabled: $enabled, hovered: $hovered, '
      'pressed: $pressed, focusVisible: $focusVisible)';
}
