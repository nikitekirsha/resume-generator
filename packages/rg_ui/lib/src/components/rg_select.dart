import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../icons/rg_icon.dart';
import '../icons/rg_icon_theme.dart';
import '../icons/rg_icons.dart';
import '../interaction/rg_focus_ring.dart';
import '../interaction/rg_pressable.dart';
import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';
import 'rg_menu.dart';
import 'rg_menu_item.dart';
import 'rg_select_option.dart';

/// Space after the label and right padding of the control, 6 px in the design.
const double _trailingPadding = 6;

/// A dropdown that picks one of [options].
///
/// The control shows the selected option's label and a chevron (up while the
/// menu is open). The menu opens below the control with the current option
/// marked by a check. Return, Space or Arrow Down on the focused control open
/// it; Arrow Up/Down move, Return selects, Escape closes and returns focus to
/// the control. It is disabled when [onChanged] is null.
class RgSelect<T> extends StatefulWidget {
  /// Creates a select showing [value] among [options].
  const RgSelect({
    required this.options,
    required this.value,
    required this.onChanged,
    this.label,
    this.placeholder,
    this.focusNode,
    super.key,
  });

  /// Gap between the control and its menu.
  static const double menuGap = RgSpacing.x1;

  /// The choices.
  final List<RgSelectOption<T>> options;

  /// The selected value; null when nothing is selected.
  final T? value;

  /// Called with the chosen value; null disables the select.
  final ValueChanged<T>? onChanged;

  /// The label above the control.
  final String? label;

  /// Text shown when [value] matches no option.
  final String? placeholder;

  /// The focus node of the control; one is created when null.
  final FocusNode? focusNode;

  @override
  State<RgSelect<T>> createState() => _RgSelectState<T>();
}

class _RgSelectState<T> extends State<RgSelect<T>> {
  final OverlayPortalController _portal = OverlayPortalController();
  final LayerLink _link = LayerLink();
  final GlobalKey _controlKey = GlobalKey();
  FocusNode? _ownedFocusNode;
  bool _open = false;
  double _menuWidth = 0;

  FocusNode get _focusNode =>
      widget.focusNode ?? (_ownedFocusNode ??= FocusNode());

  RgSelectOption<T>? get _selected {
    for (final option in widget.options) {
      if (option.value == widget.value) return option;
    }
    return null;
  }

  @override
  void dispose() {
    _ownedFocusNode?.dispose();
    super.dispose();
  }

  void _openMenu() {
    if (_open || widget.onChanged == null) return;
    final box = _controlKey.currentContext?.findRenderObject() as RenderBox?;
    _menuWidth = box?.size.width ?? 0;
    setState(() => _open = true);
    _portal.show();
  }

  void _closeMenu() {
    if (!_open) return;
    setState(() => _open = false);
    _portal.hide();
    _focusNode.requestFocus();
  }

  void _choose(T value) {
    widget.onChanged?.call(value);
    _closeMenu();
  }

  Widget _buildMenu(BuildContext overlayContext) {
    final selected = _selected;
    return Stack(
      children: [
        Positioned.fill(
          child: GestureDetector(
            behavior: HitTestBehavior.translucent,
            onTap: _closeMenu,
          ),
        ),
        CompositedTransformFollower(
          link: _link,
          targetAnchor: Alignment.bottomLeft,
          followerAnchor: Alignment.topLeft,
          offset: const Offset(0, RgSelect.menuGap),
          child: Align(
            alignment: Alignment.topLeft,
            child: RgMenu(
              width: _menuWidth,
              onClose: _closeMenu,
              children: [
                for (final option in widget.options)
                  RgMenuItem(
                    label: option.label,
                    icon: option == selected ? RgIcons.check : null,
                    reserveIconSpace: true,
                    autofocus: option == selected,
                    onPressed: () => _choose(option.value),
                  ),
              ],
            ),
          ),
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final enabled = widget.onChanged != null;
    final selected = _selected;
    final valueText = selected?.label ?? widget.placeholder ?? '';
    final showPlaceholder = selected == null;

    final control = RgPressable(
      focusNode: _focusNode,
      onPressed: enabled ? (_open ? _closeMenu : _openMenu) : null,
      semanticLabel: widget.label,
      mouseCursor: SystemMouseCursors.click,
      builder: (context, interaction) {
        final Color borderColor;
        double borderWidth = 1;
        if (!enabled) {
          borderColor = RgColors.borderSubtle;
        } else if (_open) {
          borderColor = RgColors.borderFocus;
          borderWidth = 1.5;
        } else {
          borderColor = RgColors.borderDefault;
        }
        final textColor = !enabled
            ? RgColors.textDisabled
            : showPlaceholder
            ? RgColors.textTertiary
            : RgColors.textPrimary;
        return RgFocusRing(
          visible: interaction.focusVisible && !_open,
          radius: RgRadii.controlValue,
          child: Container(
            height: RgSpacing.control,
            padding: const EdgeInsets.only(
              left: RgSpacing.x2,
              right: _trailingPadding,
            ),
            decoration: BoxDecoration(
              color: enabled ? RgColors.bgRaised : null,
              borderRadius: RgRadii.control,
              border: Border.all(color: borderColor, width: borderWidth),
            ),
            child: RgIconTheme(
              tone: enabled ? RgIconTone.secondary : RgIconTone.disabled,
              child: Row(
                spacing: _trailingPadding,
                children: [
                  Expanded(
                    child: Text(
                      valueText,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: RgTextStyles.body.copyWith(color: textColor),
                    ),
                  ),
                  RgIcon(_open ? RgIcons.chevronUp : RgIcons.chevronDown),
                ],
              ),
            ),
          ),
        );
      },
    );

    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.arrowDown): _openMenu,
      },
      child: OverlayPortal(
        controller: _portal,
        overlayChildBuilder: _buildMenu,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: RgSpacing.x1,
          children: [
            if (widget.label != null)
              Text(
                widget.label!,
                style: RgTextStyles.small.copyWith(
                  color: enabled
                      ? RgColors.textSecondary
                      : RgColors.textDisabled,
                ),
              ),
            CompositedTransformTarget(
              link: _link,
              child: KeyedSubtree(key: _controlKey, child: control),
            ),
          ],
        ),
      ),
    );
  }
}
