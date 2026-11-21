import 'package:flutter/widgets.dart';

import '../interaction/rg_roving_group.dart';

/// Holds the selection of the [RgRadio]s and [RgRadioCard]s below it and
/// gives them keyboard navigation.
///
/// The arrow keys select the previous or next enabled radio and move focus to
/// it, wrapping at the ends; Tab reaches only the selected radio. The group is
/// disabled when [onChanged] is null. Layout is up to the caller: put the
/// radios in a column or a row.
class RgRadioGroup<T> extends StatelessWidget {
  /// Creates a group with [value] selected.
  const RgRadioGroup({
    required this.value,
    required this.onChanged,
    required this.child,
    this.semanticLabel,
    super.key,
  });

  /// The selected value, or null when nothing is selected.
  final T? value;

  /// Called with the value of the radio the user picked; null disables the
  /// group.
  final ValueChanged<T>? onChanged;

  /// Names the choice for assistive technology.
  final String? semanticLabel;

  /// The radios.
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      container: true,
      explicitChildNodes: true,
      label: semanticLabel,
      child: RgRovingGroup<T>(value: value, onChanged: onChanged, child: child),
    );
  }
}
