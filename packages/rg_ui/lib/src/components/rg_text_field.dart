import 'package:flutter/widgets.dart';

import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';
import 'rg_text_input.dart';

/// A single-line text input with a label above and a hint or error below.
///
/// Built on [EditableText]. The border is `border/default`, `border/focus`
/// (1.5 px) while focused, and `status/danger` when [errorText] is set. The
/// caret is the accent color. The selection is the accent color at 35%
/// opacity: `bg/selected` is too close to the input background to read as a
/// highlight over text.
class RgTextField extends StatelessWidget {
  /// Creates a text field editing [controller].
  const RgTextField({
    required this.controller,
    this.label,
    this.placeholder,
    this.hint,
    this.errorText,
    this.enabled = true,
    this.onChanged,
    this.onSubmitted,
    this.focusNode,
    this.code = false,
    this.autofocus = false,
    super.key,
  });

  /// Height of the field box.
  static const double fieldHeight = RgSpacing.control;

  /// Border width of the focused field.
  static const double focusBorderWidth = RgTextInput.focusBorderWidth;

  /// Opacity of the accent color used as the selection highlight.
  static const double selectionOpacity = RgTextInput.selectionOpacity;

  /// The text being edited.
  final TextEditingController controller;

  /// The label above the field.
  final String? label;

  /// Text shown while the field is empty.
  final String? placeholder;

  /// Helper text below the field; replaced by [errorText] when set.
  final String? hint;

  /// An error message below the field; also turns the border red.
  final String? errorText;

  /// Whether the field accepts input.
  final bool enabled;

  /// Called when the text changes.
  final ValueChanged<String>? onChanged;

  /// Called when the user presses Return.
  final ValueChanged<String>? onSubmitted;

  /// The focus node of the field; one is created when null.
  final FocusNode? focusNode;

  /// Whether the field takes focus when first shown.
  final bool autofocus;

  /// Whether the value is code-like, such as a hex color, and is set in the monospaced style.
  final bool code;

  @override
  Widget build(BuildContext context) {
    return RgTextInput(
      controller: controller,
      label: label,
      placeholder: placeholder,
      hint: hint,
      errorText: errorText,
      enabled: enabled,
      onChanged: onChanged,
      onSubmitted: onSubmitted,
      focusNode: focusNode,
      autofocus: autofocus,
      textStyle: code ? RgTextStyles.code : RgTextStyles.body,
    );
  }
}
