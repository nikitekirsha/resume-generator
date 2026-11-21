import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/shadows.dart';

/// The raised panel of the on-page toolbars: [children] in a row, usually
/// [RgIconButton]s, [RgToolbarDivider]s and ghost [RgButton]s.
///
/// The default form is the section toolbar (3 px padding, 2 px gap). The
/// [RgFloatingToolbar.chip] form is the roomier strip of the own-text chip
/// (a badge, a hint and a ghost button). The toolbar sizes itself to its
/// content; the caller positions it over the page.
class RgFloatingToolbar extends StatelessWidget {
  /// Creates a section toolbar of [children].
  const RgFloatingToolbar({required this.children, super.key})
    : _padding = const EdgeInsets.all(3),
      _gap = 2;

  /// Creates the own-text chip toolbar of [children].
  const RgFloatingToolbar.chip({required this.children, super.key})
    : _padding = const EdgeInsets.fromLTRB(8, 4, 4, 4),
      _gap = 6;

  /// The toolbar content, left to right.
  final List<Widget> children;

  final EdgeInsets _padding;
  final double _gap;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      container: true,
      explicitChildNodes: true,
      child: Container(
        padding: _padding,
        decoration: BoxDecoration(
          color: RgColors.bgRaised,
          border: Border.all(color: RgColors.borderDefault),
          borderRadius: RgRadii.popover,
          boxShadow: RgShadows.toolbar,
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: _gap,
          children: children,
        ),
      ),
    );
  }
}
