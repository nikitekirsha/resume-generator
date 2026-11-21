import 'package:flutter/widgets.dart';

import '../icons/rg_icon.dart';
import '../icons/rg_icons.dart';
import '../interaction/rg_focus_ring.dart';
import '../interaction/rg_pressable.dart';
import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';
import 'rg_key_combo.dart';
import 'rg_shortcut.dart';
import 'rg_text_input.dart';

/// A search box with a leading magnifier and an optional shortcut hint.
///
/// It works in two modes. The default constructor is an editable field. The
/// [RgSearchField.trigger] constructor draws the same box as a button that
/// reports [onPressed], for a command bar that opens a palette instead of
/// taking text itself.
///
/// The box is 28 px high and as wide as its parent. The design gives the
/// search box a `border/subtle` outline, lighter than [RgTextField]; hovering
/// the trigger raises it to `border/default`.
class RgSearchField extends StatelessWidget {
  /// An editable search field editing [controller].
  const RgSearchField({
    required TextEditingController this.controller,
    this.placeholder,
    this.shortcut,
    this.onChanged,
    this.onSubmitted,
    this.focusNode,
    this.autofocus = false,
    this.enabled = true,
    super.key,
  }) : onPressed = null;

  /// A search box that acts as a button: it shows [placeholder] and
  /// [shortcut] and calls [onPressed] when activated; null disables it.
  const RgSearchField.trigger({
    required this.onPressed,
    this.placeholder,
    this.shortcut,
    this.focusNode,
    super.key,
  }) : controller = null,
       onChanged = null,
       onSubmitted = null,
       autofocus = false,
       enabled = true;

  /// Space between the magnifier, the text and the shortcut.
  static const double _gap = RgSpacing.x2;

  /// Space between the chips of the shortcut hint.
  static const double _chipGap = RgSpacing.x2;

  static const EdgeInsets _padding = EdgeInsets.only(
    left: RgSpacing.x2,
    right: 6,
  );

  /// The text being edited; null in trigger mode.
  final TextEditingController? controller;

  /// Text shown while the field is empty.
  final String? placeholder;

  /// The shortcut that opens the search, shown as key chips at the end.
  final RgKeyCombo? shortcut;

  /// Called when the text changes.
  final ValueChanged<String>? onChanged;

  /// Called when the user presses Return.
  final ValueChanged<String>? onSubmitted;

  /// The focus node of the field; one is created when null.
  final FocusNode? focusNode;

  /// Whether the field takes focus when first shown.
  final bool autofocus;

  /// Whether the field accepts input.
  final bool enabled;

  /// Called when the trigger is activated; null in editable mode.
  final VoidCallback? onPressed;

  Widget? get _shortcutChips =>
      shortcut == null ? null : RgShortcut(shortcut!, spacing: _chipGap);

  @override
  Widget build(BuildContext context) {
    final editing = controller;
    if (editing != null) {
      return RgTextInput(
        controller: editing,
        placeholder: placeholder,
        enabled: enabled,
        onChanged: onChanged,
        onSubmitted: onSubmitted,
        focusNode: focusNode,
        autofocus: autofocus,
        padding: _padding,
        contentGap: _gap,
        idleBorderColor: RgColors.borderSubtle,
        leading: RgIcon(
          RgIcons.search,
          tone: enabled ? RgIconTone.tertiary : RgIconTone.disabled,
        ),
        trailing: _shortcutChips,
      );
    }
    return RgPressable(
      onPressed: onPressed,
      focusNode: focusNode,
      mouseCursor: SystemMouseCursors.click,
      semanticLabel: placeholder,
      builder: (context, interaction) {
        return RgFocusRing(
          visible: interaction.focusVisible,
          radius: RgRadii.controlValue,
          child: Container(
            height: RgSpacing.control,
            padding: _padding,
            decoration: BoxDecoration(
              color: RgColors.bgInput,
              borderRadius: RgRadii.control,
              border: Border.all(
                color: interaction.hovered
                    ? RgColors.borderDefault
                    : RgColors.borderSubtle,
              ),
            ),
            child: Row(
              spacing: _gap,
              children: [
                RgIcon(
                  RgIcons.search,
                  tone: interaction.enabled
                      ? RgIconTone.tertiary
                      : RgIconTone.disabled,
                ),
                Expanded(
                  child: Text(
                    placeholder ?? '',
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: RgTextStyles.body.copyWith(
                      color: interaction.enabled
                          ? RgColors.textTertiary
                          : RgColors.textDisabled,
                    ),
                  ),
                ),
                ?_shortcutChips,
              ],
            ),
          ),
        );
      },
    );
  }
}
