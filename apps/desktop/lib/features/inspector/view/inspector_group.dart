import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// A labelled group of the inspector: the group label above its content.
class InspectorGroup extends StatelessWidget {
  /// A group named [label] around [children], [spacing] apart.
  const InspectorGroup({
    required this.label,
    required this.children,
    this.spacing = RgSpacing.x2,
    super.key,
  });

  /// The group name, in capitals.
  final String label;

  /// The content.
  final List<Widget> children;

  /// Space between the label and the children and between the children.
  final double spacing;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: spacing,
      children: [
        RgGroupHeader(label: label, padding: EdgeInsets.zero),
        ...children,
      ],
    );
  }
}
