import 'package:flutter/gestures.dart';
import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// The handle beside a block: a plus that adds below, and a grip that drags the block to a new
/// place (design: `Editing a bullet`, left of the block).
class BlockHandle extends StatelessWidget {
  /// A handle with the given actions.
  const BlockHandle({
    required this.onAdd,
    this.onDragStart,
    this.onDragUpdate,
    this.onDragEnd,
    this.message,
    super.key,
  });

  /// The plus was pressed.
  final VoidCallback onAdd;

  /// The grip was pressed; a handle without it has no grip (a block that cannot be moved).
  final VoidCallback? onDragStart;

  /// The grip moved; the offset is in the page widget's coordinates.
  final ValueChanged<Offset>? onDragUpdate;

  /// The grip was released.
  final VoidCallback? onDragEnd;

  /// The tooltip; the default describes both the plus and the grip.
  final String? message;

  /// Width of the handle with a grip.
  static const double width = 42;

  /// Width of the handle without one.
  static const double addOnlyWidth = 24;

  /// Height of the handle.
  static const double height = 22;

  /// The tooltip of the handle.
  static const String tooltip = 'Click to add below. Drag to move';

  static const double _buttonWidth = 18;

  bool get _draggable => onDragStart != null;

  @override
  Widget build(BuildContext context) {
    return RgTooltip(
      message: message ?? tooltip,
      child: Container(
        width: _draggable ? width : addOnlyWidth,
        height: height,
        padding: const EdgeInsets.all(2),
        decoration: BoxDecoration(
          color: RgColors.bgRaised,
          border: Border.all(color: RgColors.borderDefault),
          borderRadius: RgRadii.control,
        ),
        child: Row(
          children: [
            RgPressable(
              onPressed: onAdd,
              semanticLabel: 'Add below',
              mouseCursor: SystemMouseCursors.click,
              builder: (context, interaction) => SizedBox(
                width: _buttonWidth,
                child: RgIcon(
                  RgIcons.plus,
                  tone: interaction.hovered
                      ? RgIconTone.primary
                      : RgIconTone.secondary,
                ),
              ),
            ),
            if (_draggable)
              Listener(
                onPointerDown: (event) {
                  if (event.buttons == kPrimaryButton) onDragStart?.call();
                },
                onPointerMove: (event) => onDragUpdate?.call(event.position),
                onPointerUp: (_) => onDragEnd?.call(),
                onPointerCancel: (_) => onDragEnd?.call(),
                child: const MouseRegion(
                  cursor: SystemMouseCursors.grab,
                  child: SizedBox(
                    width: _buttonWidth,
                    child: RgIcon(RgIcons.grip, tone: RgIconTone.secondary),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}
