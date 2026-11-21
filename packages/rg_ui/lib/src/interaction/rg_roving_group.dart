import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import 'rg_interaction.dart';
import 'rg_pressable.dart';

/// Draws one item of an [RgRovingGroup] from its interaction state and
/// whether it is the selected one.
typedef RgRovingItemBuilder =
    Widget Function(
      BuildContext context,
      RgInteraction interaction,
      bool selected,
    );

/// Keyboard behavior shared by controls that pick one value out of several:
/// segmented controls, radio groups and swatch pickers.
///
/// Arrow keys select the neighbouring item and move focus to it, wrapping at
/// the ends and skipping disabled items. Only the selected item is reached
/// with Tab (every item when nothing is selected). Items are ordered by their
/// position on screen, so the group does not depend on the order in which the
/// items were built. The group is disabled when [onChanged] is null.
///
/// Not exported: components use it through [RgRovingItem].
class RgRovingGroup<T> extends StatefulWidget {
  /// Creates a group with [value] selected.
  const RgRovingGroup({
    required this.value,
    required this.onChanged,
    required this.child,
    this.axis,
    super.key,
  });

  /// The selected value, or null when nothing is selected.
  final T? value;

  /// Called with the value the user picked; null disables the group.
  final ValueChanged<T>? onChanged;

  /// Restricts arrow keys to one axis: horizontal uses Left and Right,
  /// vertical uses Up and Down. Null accepts all four arrows.
  final Axis? axis;

  /// The items.
  final Widget child;

  @override
  State<RgRovingGroup<T>> createState() => _RgRovingGroupState<T>();
}

class _RgRovingGroupState<T> extends State<RgRovingGroup<T>> {
  final List<_RovingEntry<T>> _entries = [];

  void _register(_RovingEntry<T> entry) => _entries.add(entry);

  void _unregister(_RovingEntry<T> entry) => _entries.remove(entry);

  void _select(T value) => widget.onChanged?.call(value);

  /// The enabled items from top to bottom, then left to right.
  List<_RovingEntry<T>> _ordered() {
    final located = <(_RovingEntry<T>, Offset)>[];
    for (final entry in _entries) {
      final box = entry.context.findRenderObject();
      if (!entry.enabled || box is! RenderBox || !box.attached) continue;
      located.add((entry, box.localToGlobal(Offset.zero)));
    }
    located.sort((a, b) {
      final byRow = a.$2.dy.compareTo(b.$2.dy);
      return byRow != 0 ? byRow : a.$2.dx.compareTo(b.$2.dx);
    });
    return [for (final (entry, _) in located) entry];
  }

  void _move(int delta) {
    final items = _ordered();
    if (items.isEmpty || widget.onChanged == null) return;
    var from = items.indexWhere((item) => item.focusNode.hasFocus);
    if (from < 0) from = items.indexWhere((item) => item.value == widget.value);
    final to = from < 0
        ? (delta > 0 ? 0 : items.length - 1)
        : (from + delta + items.length) % items.length;
    _select(items[to].value);
    items[to].focusNode.requestFocus();
  }

  @override
  Widget build(BuildContext context) {
    final axis = widget.axis;
    final horizontal = axis != Axis.vertical;
    final vertical = axis != Axis.horizontal;
    return _RovingScope<T>(
      state: this,
      value: widget.value,
      enabled: widget.onChanged != null,
      child: CallbackShortcuts(
        bindings: {
          if (horizontal) ...{
            const SingleActivator(LogicalKeyboardKey.arrowLeft): () =>
                _move(-1),
            const SingleActivator(LogicalKeyboardKey.arrowRight): () =>
                _move(1),
          },
          if (vertical) ...{
            const SingleActivator(LogicalKeyboardKey.arrowUp): () => _move(-1),
            const SingleActivator(LogicalKeyboardKey.arrowDown): () => _move(1),
          },
        },
        child: widget.child,
      ),
    );
  }
}

class _RovingScope<T> extends InheritedWidget {
  const _RovingScope({
    required this.state,
    required this.value,
    required this.enabled,
    required super.child,
  });

  final _RgRovingGroupState<T> state;
  final T? value;
  final bool enabled;

  @override
  bool updateShouldNotify(_RovingScope<T> oldWidget) =>
      value != oldWidget.value || enabled != oldWidget.enabled;
}

class _RovingEntry<T> {
  _RovingEntry(this.context, this.focusNode, this.value, this.enabled);

  final BuildContext context;
  final FocusNode focusNode;
  T value;
  bool enabled;
}

/// One selectable item of an [RgRovingGroup], built on [RgPressable].
///
/// Activating the item (click, Return, Space) selects [value]. The item is
/// disabled when the group is or when [enabled] is false. Assistive
/// technology hears the item as selected, or as checked when [asRadio].
class RgRovingItem<T> extends StatefulWidget {
  /// Creates an item for [value] drawn by [builder].
  const RgRovingItem({
    required this.value,
    required this.builder,
    this.enabled = true,
    this.asRadio = false,
    this.semanticLabel,
    this.mouseCursor = SystemMouseCursors.click,
    super.key,
  });

  /// The value this item selects.
  final T value;

  /// Draws the item.
  final RgRovingItemBuilder builder;

  /// Whether the item can be picked.
  final bool enabled;

  /// Whether the item reports a checked state (a radio) instead of a selected
  /// state (a segment or a swatch).
  final bool asRadio;

  /// Overrides the label read by assistive technology.
  final String? semanticLabel;

  /// The cursor shown over the enabled item.
  final MouseCursor mouseCursor;

  @override
  State<RgRovingItem<T>> createState() => _RgRovingItemState<T>();
}

class _RgRovingItemState<T> extends State<RgRovingItem<T>> {
  final FocusNode _focusNode = FocusNode(debugLabel: 'RgRovingItem');
  _RgRovingGroupState<T>? _group;
  _RovingEntry<T>? _entry;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final scope = context.dependOnInheritedWidgetOfExactType<_RovingScope<T>>();
    assert(scope != null, 'RgRovingItem needs an RgRovingGroup above it.');
    final group = scope!.state;
    if (!identical(group, _group)) {
      _detach();
      _group = group;
      _entry = _RovingEntry<T>(context, _focusNode, widget.value, true);
      group._register(_entry!);
    }
  }

  void _detach() {
    final entry = _entry;
    if (entry != null) _group?._unregister(entry);
  }

  @override
  void dispose() {
    _detach();
    _focusNode.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final scope = context
        .dependOnInheritedWidgetOfExactType<_RovingScope<T>>()!;
    final enabled = scope.enabled && widget.enabled;
    final selected = scope.value != null && scope.value == widget.value;
    _entry
      ?..value = widget.value
      ..enabled = enabled;
    _focusNode.skipTraversal = scope.value != null && !selected;
    return RgPressable(
      focusNode: _focusNode,
      onPressed: enabled ? () => scope.state._select(widget.value) : null,
      mouseCursor: widget.mouseCursor,
      semanticLabel: widget.semanticLabel,
      isButton: !widget.asRadio,
      selected: widget.asRadio ? null : selected,
      checked: widget.asRadio ? selected : null,
      builder: (context, interaction) =>
          widget.builder(context, interaction, selected),
    );
  }
}
