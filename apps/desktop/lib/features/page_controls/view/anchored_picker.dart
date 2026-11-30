import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// An [RgPopover] open on a rectangle of the page. It opens when it is built and calls
/// [onClose] when the user dismisses it with an outside click or Escape.
class AnchoredPicker extends StatefulWidget {
  /// Opens [builder]'s panel at [anchor], a rectangle in logical pixels of the page widget.
  const AnchoredPicker({
    required this.anchor,
    required this.builder,
    required this.onClose,
    this.framed = true,
    this.padding = const EdgeInsets.all(RgPopover.defaultPadding),
    super.key,
  });

  /// What the panel points at.
  final Rect anchor;

  /// Builds the panel content.
  final WidgetBuilder builder;

  /// Called when the popover is dismissed.
  final VoidCallback onClose;

  /// Whether the popover draws the panel surface.
  final bool framed;

  /// Padding of a framed panel.
  final EdgeInsetsGeometry padding;

  @override
  State<AnchoredPicker> createState() => _AnchoredPickerState();
}

class _AnchoredPickerState extends State<AnchoredPicker> {
  final RgPopoverController _controller = RgPopoverController()..show();

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final anchor = widget.anchor;
    return Positioned(
      left: anchor.left,
      top: anchor.top,
      width: anchor.width,
      height: anchor.height,
      child: RgPopover(
        controller: _controller,
        onDismiss: widget.onClose,
        framed: widget.framed,
        padding: widget.padding,
        builder: widget.builder,
        child: const SizedBox.expand(),
      ),
    );
  }
}
