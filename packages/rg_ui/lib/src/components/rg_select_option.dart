import 'package:flutter/foundation.dart';

/// One choice of an `RgSelect`: a [value] and the [label] that represents it.
@immutable
class RgSelectOption<T> {
  /// Creates an option.
  const RgSelectOption({required this.value, required this.label});

  /// The value reported when the option is chosen.
  final T value;

  /// The text shown in the control and the menu.
  final String label;
}
