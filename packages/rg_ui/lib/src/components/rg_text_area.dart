import 'package:flutter/widgets.dart';

import '../tokens/radii.dart';
import '../tokens/spacing.dart';
import 'rg_text_input.dart';

/// How a [RgTextArea] is dressed.
enum RgTextAreaKind {
  /// A multi-line form field: 13 px text, 6 px radius, 8 × 10 padding.
  form,

  /// A large surface for pasted or long text: 12.5 px mono text, 8 px radius,
  /// 14 px padding.
  document,
}

/// A multi-line text input with a label above and a hint or error below.
///
/// Shares its editing behavior and states with [RgTextField]: the border turns
/// to `border/focus` while focused and to `status/danger` on [errorText], and
/// the caret is the accent color. Return starts a new line, and text that
/// does not fit scrolls inside the box. The box is [height] high, or fills the
/// height it is given when [height] is null.
class RgTextArea extends StatelessWidget {
  /// Creates a text area editing [controller].
  const RgTextArea({
    required this.controller,
    this.label,
    this.placeholder,
    this.hint,
    this.errorText,
    this.enabled = true,
    this.readOnly = false,
    this.onChanged,
    this.focusNode,
    this.autofocus = false,
    this.height = defaultHeight,
    this.kind = RgTextAreaKind.form,
    super.key,
  });

  /// Height of the box in the inspector.
  static const double defaultHeight = 84;

  static const TextStyle _formStyle = TextStyle(
    package: 'rg_ui',
    fontFamily: 'Inter',
    fontSize: 13,
    fontWeight: FontWeight.w400,
    height: 1.4,
  );

  static const TextStyle _documentStyle = TextStyle(
    package: 'rg_ui',
    fontFamily: 'JetBrains Mono',
    fontSize: 12.5,
    fontWeight: FontWeight.w400,
    height: 1.6,
  );

  /// The text being edited.
  final TextEditingController controller;

  /// The label above the box.
  final String? label;

  /// Text shown while the box is empty.
  final String? placeholder;

  /// Helper text below the box; replaced by [errorText] when set.
  final String? hint;

  /// An error message below the box; also turns the border red.
  final String? errorText;

  /// Whether the box accepts input.
  final bool enabled;

  /// Whether the text can be selected and copied but not changed.
  final bool readOnly;

  /// Called when the text changes.
  final ValueChanged<String>? onChanged;

  /// The focus node of the box; one is created when null.
  final FocusNode? focusNode;

  /// Whether the box takes focus when first shown.
  final bool autofocus;

  /// Height of the box; null fills the available height.
  final double? height;

  /// The dress of the box.
  final RgTextAreaKind kind;

  @override
  Widget build(BuildContext context) {
    final document = kind == RgTextAreaKind.document;
    return RgTextInput(
      controller: controller,
      label: label,
      placeholder: placeholder,
      hint: hint,
      errorText: errorText,
      enabled: enabled,
      readOnly: readOnly,
      onChanged: onChanged,
      focusNode: focusNode,
      autofocus: autofocus,
      multiline: true,
      height: height,
      textStyle: document ? _documentStyle : _formStyle,
      padding: document
          ? const EdgeInsets.all(RgSpacing.x4 - 2)
          : const EdgeInsets.symmetric(vertical: RgSpacing.x2, horizontal: 10),
      radius: document ? RgRadii.popover : RgRadii.control,
    );
  }
}
