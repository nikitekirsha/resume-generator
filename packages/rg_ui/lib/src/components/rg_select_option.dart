import 'package:flutter/foundation.dart';

/// One choice of an `RgSelect`: a [value] and the [label] that represents it.
@immutable
class RgSelectOption<T> {
  /// Creates an option.
  const RgSelectOption({
    required this.value,
    required this.label,
    this.fieldLabel,
  });

  /// The value reported when the option is chosen.
  final T value;

  /// The text shown in the menu, and in the control unless [fieldLabel] is set.
  final String label;

  /// A shorter text for the closed control when the menu's text does not fit in it.
  final String? fieldLabel;
}
