import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';

/// The editing surface shared by [RgTextField], `RgTextArea` and
/// `RgSearchField`: a bordered box around an [EditableText] with an optional
/// label above and a hint or error below.
///
/// The border is [idleBorderColor], `border/focus` (1.5 px) while focused,
/// and `status/danger` when [errorText] is set. The caret is the accent color.
/// The selection is the accent color at 35% opacity: `bg/selected` is too
/// close to the input background to read as a highlight over text.
///
/// This widget is an implementation detail of the text components and is not
/// exported.
class RgTextInput extends StatefulWidget {
  /// Creates an editing surface for [controller].
  const RgTextInput({
    required this.controller,
    this.label,
    this.placeholder,
    this.hint,
    this.errorText,
    this.enabled = true,
    this.readOnly = false,
    this.onChanged,
    this.onSubmitted,
    this.focusNode,
    this.autofocus = false,
    this.textStyle = RgTextStyles.body,
    this.multiline = false,
    this.height = RgSpacing.control,
    this.padding = const EdgeInsets.symmetric(horizontal: RgSpacing.x2),
    this.radius = RgRadii.control,
    this.idleBorderColor = RgColors.borderDefault,
    this.leading,
    this.trailing,
    this.contentGap = RgSpacing.x2,
    super.key,
  });

  /// Border width of the focused box.
  static const double focusBorderWidth = 1.5;

  /// Opacity of the accent color used as the selection highlight.
  static const double selectionOpacity = 0.35;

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

  /// Called when the user presses Return in a single-line box.
  final ValueChanged<String>? onSubmitted;

  /// The focus node of the box; one is created when null.
  final FocusNode? focusNode;

  /// Whether the box takes focus when first shown.
  final bool autofocus;

  /// The style of the text and, in tertiary color, of the placeholder.
  final TextStyle textStyle;

  /// Whether the box takes several lines; Return then starts a new line and
  /// the text scrolls inside the box.
  final bool multiline;

  /// Height of the box; when null the box fills the height it is given.
  final double? height;

  /// Space between the border and the content.
  final EdgeInsets padding;

  /// Corner radius of the box.
  final BorderRadius radius;

  /// Border color while the box is neither focused nor in error.
  final Color idleBorderColor;

  /// A widget before the text, such as an icon.
  final Widget? leading;

  /// A widget after the text, such as a shortcut hint.
  final Widget? trailing;

  /// Space between [leading], the text and [trailing].
  final double contentGap;

  @override
  State<RgTextInput> createState() => _RgTextInputState();
}

class _RgTextInputState extends State<RgTextInput>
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
  void didUpdateWidget(RgTextInput oldWidget) {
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
      borderColor = widget.idleBorderColor;
    }
    final textColor = enabled ? RgColors.textPrimary : RgColors.textDisabled;
    final multiline = widget.multiline;

    final editable = EditableText(
      key: _editableKey,
      controller: widget.controller,
      focusNode: _focusNode,
      style: widget.textStyle.copyWith(color: textColor),
      cursorColor: RgColors.accentDefault,
      backgroundCursorColor: RgColors.bgRaised,
      selectionColor: RgColors.accentDefault.withValues(
        alpha: RgTextInput.selectionOpacity,
      ),
      cursorWidth: RgTextInput.focusBorderWidth,
      readOnly: !enabled || widget.readOnly,
      autofocus: widget.autofocus,
      maxLines: multiline ? null : 1,
      expands: multiline,
      keyboardType: multiline ? TextInputType.multiline : TextInputType.text,
      rendererIgnoresPointer: true,
      textInputAction: multiline
          ? TextInputAction.newline
          : TextInputAction.done,
      onChanged: widget.onChanged,
      onSubmitted: widget.onSubmitted,
      mouseCursor: SystemMouseCursors.text,
    );

    final placeholder = widget.placeholder == null
        ? null
        : ValueListenableBuilder<TextEditingValue>(
            valueListenable: widget.controller,
            builder: (context, value, _) => value.text.isEmpty
                ? IgnorePointer(
                    child: Text(
                      widget.placeholder!,
                      maxLines: multiline ? null : 1,
                      overflow: multiline
                          ? TextOverflow.clip
                          : TextOverflow.ellipsis,
                      style: widget.textStyle.copyWith(
                        color: enabled
                            ? RgColors.textTertiary
                            : RgColors.textDisabled,
                      ),
                    ),
                  )
                : const SizedBox.shrink(),
          );

    final text = Stack(
      fit: multiline ? StackFit.expand : StackFit.loose,
      alignment: multiline ? Alignment.topLeft : Alignment.centerLeft,
      children: [
        if (placeholder != null)
          multiline
              ? Align(alignment: Alignment.topLeft, child: placeholder)
              : placeholder,
        editable,
      ],
    );

    final box = Container(
      height: widget.height,
      padding: widget.padding,
      alignment: multiline ? null : Alignment.centerLeft,
      decoration: BoxDecoration(
        color: enabled ? RgColors.bgInput : null,
        borderRadius: widget.radius,
        border: Border.all(
          color: borderColor,
          width: focused && !hasError ? RgTextInput.focusBorderWidth : 1,
        ),
      ),
      child: Row(
        crossAxisAlignment: multiline
            ? CrossAxisAlignment.stretch
            : CrossAxisAlignment.center,
        spacing: widget.contentGap,
        children: [
          ?widget.leading,
          Expanded(child: text),
          ?widget.trailing,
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
        mainAxisSize: widget.height == null
            ? MainAxisSize.max
            : MainAxisSize.min,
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
          Flexible(
            fit: widget.height == null ? FlexFit.tight : FlexFit.loose,
            child: ExcludeFocus(
              excluding: !enabled,
              child: _gestures.buildGestureDetector(
                behavior: HitTestBehavior.opaque,
                child: box,
              ),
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
