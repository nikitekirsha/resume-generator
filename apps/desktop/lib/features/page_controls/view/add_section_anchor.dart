import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:rg_ui/rg_ui.dart';

import '../controller/page_controls_controller.dart';
import 'add_section_menu.dart';

/// Opens the "Add section" menu under whatever [builder] builds (the outline's row or its rail
/// button). The section goes at the end of the open version's sections.
class AddSectionAnchor extends ConsumerStatefulWidget {
  /// Anchors the menu to the widget [builder] returns; call the function it gets to open it.
  const AddSectionAnchor({required this.builder, super.key});

  /// Builds the anchor with the function that opens the menu.
  final Widget Function(BuildContext context, VoidCallback open) builder;

  @override
  ConsumerState<AddSectionAnchor> createState() => _AddSectionAnchorState();
}

class _AddSectionAnchorState extends ConsumerState<AddSectionAnchor> {
  final RgPopoverController _controller = RgPopoverController();

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return RgPopover(
      controller: _controller,
      framed: false,
      builder: (_) => AddSectionMenu(
        onClose: _controller.hide,
        onPick: (kind) {
          _controller.hide();
          ref.read(pageControlsProvider.notifier).insertSection(kind);
        },
      ),
      child: widget.builder(context, _controller.show),
    );
  }
}
