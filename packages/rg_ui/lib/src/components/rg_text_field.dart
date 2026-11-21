import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';

/// A single-line text input with a label above and a hint or error below.
///
/// Built on [EditableText]. The border is `border/default`, `border/focus`
/// (1.5 px) while focused, and `status/danger` when [errorText] is set. The
/// caret is the accent color. The selection is the accent color at 35%
/// opacity: `bg/selected` is too close to the input background to read as a
/// highlight over text.
class RgTextField extends StatefulWidget {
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
    this.autofocus = false,
    super.key,
  });

  /// Height of the field box.
  static const double fieldHeight = RgSpacing.control;

  /// Border width of the focused field.
  static const double focusBorderWidth = 1.5;

  /// Opacity of the accent color used as the selection highlight.
  static const double selectionOpacity = 0.35;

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

  @override
  State<RgTextField> createState() => _RgTextFieldState();
}

class _RgTextFieldState extends State<RgTextField>
    implements TextSelectionGestureDetectorBuilderDelegate {
  final GlobalKey<EditableTextState> _editableKey =
      GlobalKey<EditableTextState>();
  FocusNode? _ownedFocusNode;
  late final TextSelectionGestureDetectorBuilder _gestures =
      TextSelectionGestureDetectorBuilder(delegate: this);

  FocusNode get _focusNode =>
      widget.focusNode ?? (_ownedFocusNode ??= FocusNode());

  @override
  GlobalKey<EditableTextState> get editableTextKey => _editableKey;

  @override
  bool get forcePressEnabled => false;

  @override
  bool get selectionEnabled => widget.enabled;

  @override
  void initState() {
    super.initState();
    _focusNode.addListener(_handleFocusChange);
  }

  @override
  void didUpdateWidget(RgTextField oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.focusNode != widget.focusNode) {
      (oldWidget.focusNode ?? _ownedFocusNode)?.removeListener(
        _handleFocusChange,
      );
      _focusNode.addListener(_handleFocusChange);
    }
  }

  @override
  void dispose() {
    _focusNode.removeListener(_handleFocusChange);
    _ownedFocusNode?.dispose();
    super.dispose();
  }

  void _handleFocusChange() => setState(() {});

  @override
  Widget build(BuildContext context) {
    final enabled = widget.enabled;
    final hasError = widget.errorText != null && enabled;
    final focused = enabled && _focusNode.hasFocus;

    final Color borderColor;
    if (!enabled) {
      borderColor = RgColors.borderSubtle;
    } else if (hasError) {
      borderColor = RgColors.statusDanger;
    } else if (focused) {
      borderColor = RgColors.borderFocus;
    } else {
      borderColor = RgColors.borderDefault;
    }
    final textColor = enabled ? RgColors.textPrimary : RgColors.textDisabled;
    final style = RgTextStyles.body.copyWith(color: textColor);

    final editable = EditableText(
      key: _editableKey,
      controller: widget.controller,
      focusNode: _focusNode,
      style: style,
      cursorColor: RgColors.accentDefault,
      backgroundCursorColor: RgColors.bgRaised,
      selectionColor: RgColors.accentDefault.withValues(
        alpha: RgTextField.selectionOpacity,
      ),
      cursorWidth: RgTextField.focusBorderWidth,
      readOnly: !enabled,
      autofocus: widget.autofocus,
      maxLines: 1,
      rendererIgnoresPointer: true,
      textInputAction: TextInputAction.done,
      onChanged: widget.onChanged,
      onSubmitted: widget.onSubmitted,
      mouseCursor: SystemMouseCursors.text,
    );

    final field = Container(
      height: RgTextField.fieldHeight,
      padding: const EdgeInsets.symmetric(horizontal: RgSpacing.x2),
      alignment: Alignment.centerLeft,
      decoration: BoxDecoration(
        color: enabled ? RgColors.bgInput : null,
        borderRadius: RgRadii.control,
        border: Border.all(
          color: borderColor,
          width: focused && !hasError ? RgTextField.focusBorderWidth : 1,
        ),
      ),
      child: Stack(
        alignment: Alignment.centerLeft,
        children: [
          if (widget.placeholder != null)
            ValueListenableBuilder<TextEditingValue>(
              valueListenable: widget.controller,
              builder: (context, value, _) => value.text.isEmpty
                  ? IgnorePointer(
                      child: Text(
                        widget.placeholder!,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: RgTextStyles.body.copyWith(
                          color: enabled
                              ? RgColors.textTertiary
                              : RgColors.textDisabled,
                        ),
                      ),
                    )
                  : const SizedBox.shrink(),
            ),
          editable,
        ],
      ),
    );

    final message = hasError ? widget.errorText : widget.hint;
    return Semantics(
      container: true,
      label: widget.label,
      hint: message,
      enabled: enabled,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: RgSpacing.x1,
        children: [
          if (widget.label != null)
            Text(
              widget.label!,
              style: RgTextStyles.small.copyWith(
                color: enabled ? RgColors.textSecondary : RgColors.textDisabled,
              ),
            ),
          ExcludeFocus(
            excluding: !enabled,
            child: _gestures.buildGestureDetector(
              behavior: HitTestBehavior.opaque,
              child: field,
            ),
          ),
          if (message != null)
            Text(
              message,
              style: RgTextStyles.small.copyWith(
                color: hasError
                    ? RgColors.statusDanger
                    : enabled
                    ? RgColors.textTertiary
                    : RgColors.textDisabled,
              ),
            ),
        ],
      ),
    );
  }
}
