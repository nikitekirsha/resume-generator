import 'package:flutter/gestures.dart';
import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// The handle beside a block: a plus that adds below, and a grip that drags the block to a new
/// place (design: `Editing a bullet`, left of the block).
class BlockHandle extends StatelessWidget {
  /// A handle with the given actions.
  const BlockHandle({
    required this.onAdd,
    required this.onDragStart,
    required this.onDragUpdate,
    required this.onDragEnd,
    super.key,
  });

  /// The plus was pressed.
  final VoidCallback onAdd;

  /// The grip was pressed.
  final VoidCallback onDragStart;

  /// The grip moved; the offset is in the page widget's coordinates.
  final ValueChanged<Offset> onDragUpdate;

  /// The grip was released.
  final VoidCallback onDragEnd;

  /// Width of the handle.
  static const double width = 42;

  /// Height of the handle.
  static const double height = 22;

  /// The tooltip of the handle.
  static const String tooltip = 'Click to add below. Drag to move';

  static const double _buttonWidth = 18;

  @override
  Widget build(BuildContext context) {
    return RgTooltip(
      message: tooltip,
      child: Container(
        width: width,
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
            Listener(
              onPointerDown: (event) {
                if (event.buttons == kPrimaryButton) onDragStart();
              },
              onPointerMove: (event) => onDragUpdate(event.position),
              onPointerUp: (_) => onDragEnd(),
              onPointerCancel: (_) => onDragEnd(),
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
