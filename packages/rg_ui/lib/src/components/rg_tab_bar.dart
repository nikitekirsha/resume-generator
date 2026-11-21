import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import 'rg_tab.dart';

/// A row of [RgTab]s for [labels] with one tab selected.
///
/// Arrow Left and Arrow Right move to the neighbouring tab, select it and
/// move focus to it; only the selected tab is reached with Tab.
class RgTabBar extends StatefulWidget {
  /// Creates a tab bar.
  const RgTabBar({
    required this.labels,
    required this.selectedIndex,
    required this.onChanged,
    super.key,
  });

  /// The tab texts, in order.
  final List<String> labels;

  /// The index of the selected tab.
  final int selectedIndex;

  /// Called with the index of the tab the user picked.
  final ValueChanged<int> onChanged;

  @override
  State<RgTabBar> createState() => _RgTabBarState();
}

class _RgTabBarState extends State<RgTabBar> {
  late List<FocusNode> _nodes = _createNodes();

  List<FocusNode> _createNodes() => [
    for (var i = 0; i < widget.labels.length; i++)
      FocusNode(debugLabel: 'RgTab $i'),
  ];

  @override
  void didUpdateWidget(RgTabBar oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.labels.length != widget.labels.length) {
      for (final node in _nodes) {
        node.dispose();
      }
      _nodes = _createNodes();
    }
  }

  @override
  void dispose() {
    for (final node in _nodes) {
      node.dispose();
    }
    super.dispose();
  }

  void _move(int delta) {
    final count = widget.labels.length;
    if (count == 0) return;
    final current = _nodes.indexWhere((node) => node.hasFocus);
    final from = current >= 0 ? current : widget.selectedIndex;
    final next = (from + delta + count) % count;
    widget.onChanged(next);
    _nodes[next].requestFocus();
  }

  @override
  Widget build(BuildContext context) {
    return Semantics(
      container: true,
      explicitChildNodes: true,
      child: CallbackShortcuts(
        bindings: {
          const SingleActivator(LogicalKeyboardKey.arrowLeft): () => _move(-1),
          const SingleActivator(LogicalKeyboardKey.arrowRight): () => _move(1),
        },
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            for (var i = 0; i < widget.labels.length; i++)
              RgTab(
                label: widget.labels[i],
                selected: i == widget.selectedIndex,
                focusNode: _nodes[i]..skipTraversal = i != widget.selectedIndex,
                onPressed: () => widget.onChanged(i),
              ),
          ],
        ),
      ),
    );
  }
}
