import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// Width of the selects at the right of a settings row (design: `Select`).
const double settingsSelectWidth = 200;

/// An [RgSelect] named for assistive tools by [label] (the row's title, which is visible
/// already) and [width] wide; without [width] it fills what it is given.
class SettingsSelect<T> extends StatelessWidget {
  /// A select showing [value] among [options].
  const SettingsSelect({
    required this.label,
    required this.value,
    required this.options,
    required this.onChanged,
    this.width = settingsSelectWidth,
    super.key,
  });

  /// What the select is for, as assistive tools announce it.
  final String label;

  /// The chosen value.
  final T? value;

  /// What can be chosen.
  final List<RgSelectOption<T>> options;

  /// Called with the choice.
  final ValueChanged<T> onChanged;

  /// The width; `null` fills the space.
  final double? width;

  @override
  Widget build(BuildContext context) {
    final select = Semantics(
      container: true,
      label: label,
      child: RgSelect<T>(value: value, options: options, onChanged: onChanged),
    );
    return width == null ? select : SizedBox(width: width, child: select);
  }
}
