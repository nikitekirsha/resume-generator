import 'package:flutter/widgets.dart';

import '../i18n/rg_strings.dart';
import '../icons/rg_icon.dart';
import '../icons/rg_icon_theme.dart';
import '../icons/rg_icons.dart';
import '../interaction/rg_focus_ring.dart';
import '../interaction/rg_pressable.dart';
import '../tokens/colors.g.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';

/// A row of the outline: an icon, a label, optional [meta] text and an
/// optional visibility eye.
///
/// A [reorderable] row shows the drag grip in front of the icon while it is
/// hovered, selected or focused; the dragging itself is `RgReorderable`'s. The eye is shown when
/// [onToggleVisibility] is set, as on section rows; version rows have none.
/// A [hidden] row is dimmed, shows the crossed eye and no meta. Selecting the
/// row calls [onPressed]; the eye calls [onToggleVisibility].
class RgOutlineRow extends StatefulWidget {
  /// Creates an outline row.
  const RgOutlineRow({
    required this.icon,
    required this.label,
    required this.onPressed,
    required this.onToggleVisibility,
    this.meta,
    this.selected = false,
    this.hidden = false,
    this.reorderable = false,
    super.key,
  });

  /// Corner radius of the row.
  static const double radius = 5;

  /// The section icon.
  final RgIcons icon;

  /// The section name.
  final String label;

  /// Short text after the label: the entry count of a section or the
  /// screening score of a version.
  final String? meta;

  /// Whether this is the selected section.
  final bool selected;

  /// Whether the section is hidden in the current version.
  final bool hidden;

  /// Whether the row can be dragged to another place, which the grip announces.
  final bool reorderable;

  /// Called when the row is chosen.
  final VoidCallback? onPressed;

  /// Called when the eye is pressed; null leaves the row without an eye.
  final VoidCallback? onToggleVisibility;

  @override
  State<RgOutlineRow> createState() => _RgOutlineRowState();
}

class _RgOutlineRowState extends State<RgOutlineRow> {
  bool _hovered = false;
  bool _focused = false;

  @override
  void initState() {
    super.initState();
    FocusManager.instance.addHighlightModeListener(_handleHighlightMode);
  }

  @override
  void dispose() {
    FocusManager.instance.removeHighlightModeListener(_handleHighlightMode);
    super.dispose();
  }

  void _handleHighlightMode(FocusHighlightMode mode) {
    if (_focused) setState(() {});
  }

  bool get _focusVisible =>
      _focused &&
      FocusManager.instance.highlightMode == FocusHighlightMode.traditional;

  @override
  Widget build(BuildContext context) {
    final selected = widget.selected;
    final hidden = widget.hidden;
    final showHandle =
        widget.reorderable &&
        !hidden &&
        (_hovered || selected || _focusVisible);
    final showEye = widget.onToggleVisibility != null;

    final Color? background = selected
        ? RgColors.bgSelected
        : (_hovered ? RgColors.bgHover : null);
    final Color labelColor = hidden
        ? RgColors.textDisabled
        : selected
        ? RgColors.textAccent
        : (_hovered ? RgColors.textPrimary : RgColors.textSecondary);
    final RgIconTone iconTone = hidden
        ? RgIconTone.disabled
        : selected
        ? RgIconTone.accent
        : RgIconTone.secondary;
    final countColor = selected ? RgColors.textAccent : RgColors.textTertiary;

    return Focus(
      canRequestFocus: false,
      skipTraversal: true,
      onFocusChange: (value) => setState(() => _focused = value),
      child: MouseRegion(
        onEnter: (_) => setState(() => _hovered = true),
        onExit: (_) => setState(() => _hovered = false),
        child: RgFocusRing(
          visible: _focusVisible,
          radius: RgOutlineRow.radius,
          child: Container(
            height: RgSpacing.row,
            decoration: BoxDecoration(
              color: background,
              borderRadius: const BorderRadius.all(
                Radius.circular(RgOutlineRow.radius),
              ),
            ),
            // The controls stretch to the full row height, so a click anywhere on the row,
            // above and below the text as well, selects it.
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Expanded(
                  child: RgPressable(
                    onPressed: widget.onPressed,
                    selected: selected,
                    builder: (context, interaction) {
                      return Padding(
                        padding: EdgeInsets.only(
                          left: showHandle ? RgSpacing.x1 : RgSpacing.x2,
                        ),
                        child: RgIconTheme(
                          tone: iconTone,
                          child: Row(
                            spacing: RgSpacing.x2,
                            children: [
                              if (showHandle)
                                RgIcon(
                                  RgIcons.drag,
                                  tone: selected
                                      ? RgIconTone.accent
                                      : RgIconTone.tertiary,
                                ),
                              RgIcon(widget.icon),
                              Expanded(
                                child: Text(
                                  widget.label,
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style:
                                      (selected
                                              ? RgTextStyles.bodyStrong
                                              : RgTextStyles.body)
                                          .copyWith(color: labelColor),
                                ),
                              ),
                              if (widget.meta != null && !hidden)
                                Text(
                                  widget.meta!,
                                  style: RgTextStyles.caption.copyWith(
                                    color: countColor,
                                  ),
                                ),
                            ],
                          ),
                        ),
                      );
                    },
                  ),
                ),
                if (showEye)
                  Padding(
                    padding: const EdgeInsets.only(
                      left: RgSpacing.x2,
                      right: RgSpacing.x2,
                    ),
                    child: RgPressable(
                      onPressed: widget.onToggleVisibility,
                      semanticLabel: hidden
                          ? tr('Show section')
                          : tr('Hide section'),
                      builder: (context, interaction) => Center(
                        child: RgIcon(
                          hidden ? RgIcons.eyeOff : RgIcons.eye,
                          tone: hidden
                              ? RgIconTone.disabled
                              : RgIconTone.tertiary,
                        ),
                      ),
                    ),
                  )
                else
                  const SizedBox(width: RgSpacing.x2),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
