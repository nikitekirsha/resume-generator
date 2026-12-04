import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import 'rg_interaction.dart';

/// Builds a control from its current [RgInteraction].
typedef RgInteractionBuilder = Widget Function(
  BuildContext context,
  RgInteraction interaction,
);

/// The interaction base of every pressable control in the design system.
///
/// Tracks hover, press and keyboard focus, activates [onPressed] on click,
/// Return or Space, and describes the control to assistive technology. The
/// control is disabled when [onPressed] is null.
class RgPressable extends StatefulWidget {
  /// Creates a pressable control drawn by [builder].
  const RgPressable({
    required this.builder,
    required this.onPressed,
    this.focusNode,
    this.autofocus = false,
    this.mouseCursor = SystemMouseCursors.basic,
    this.semanticLabel,
    this.isButton = true,
    this.selected,
    this.checked,
    this.toggled,
    super.key,
  });

  /// Draws the control for the current interaction state.
  final RgInteractionBuilder builder;

  /// Called when the control is activated; null disables the control.
  final VoidCallback? onPressed;

  /// The focus node of the control; one is created when null. Pass a node
  /// with `canRequestFocus: false` for controls that are skipped by keyboard
  /// navigation.
  final FocusNode? focusNode;

  /// Whether the control takes focus when first shown.
  final bool autofocus;

  /// The cursor shown over the enabled control.
  final MouseCursor mouseCursor;

  /// Overrides the label read by assistive technology.
  final String? semanticLabel;

  /// Whether assistive technology announces the control as a button.
  final bool isButton;

  /// Selection state announced to assistive technology, if any.
  final bool? selected;

  /// Checked state announced to assistive technology, if any.
  final bool? checked;

  /// On/off state announced to assistive technology, if any.
  final bool? toggled;

  @override
  State<RgPressable> createState() => _RgPressableState();
}

class _RgPressableState extends State<RgPressable> {
  static const Map<ShortcutActivator, Intent> _shortcuts = {
    SingleActivator(LogicalKeyboardKey.enter): ActivateIntent(),
    SingleActivator(LogicalKeyboardKey.numpadEnter): ActivateIntent(),
    SingleActivator(LogicalKeyboardKey.space): ActivateIntent(),
  };

  bool _hovered = false;
  bool _pressed = false;
  bool _focused = false;

  late final Map<Type, Action<Intent>> _actions = {
    ActivateIntent: CallbackAction<ActivateIntent>(
      onInvoke: (_) => _activate(),
    ),
  };

  bool get _enabled => widget.onPressed != null;

  void _activate() {
    widget.onPressed?.call();
  }

  void _setPressed(bool value) {
    if (_pressed != value) setState(() => _pressed = value);
  }

  void _handleHighlightModeChange(FocusHighlightMode mode) {
    if (_focused) setState(() {});
  }

  @override
  void initState() {
    super.initState();
    FocusManager.instance.addHighlightModeListener(_handleHighlightModeChange);
  }

  @override
  void dispose() {
    FocusManager.instance.removeHighlightModeListener(
      _handleHighlightModeChange,
    );
    super.dispose();
  }

  @override
  void didUpdateWidget(RgPressable oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!_enabled) {
      _pressed = false;
    }
  }

  @override
  Widget build(BuildContext context) {
    final interaction = RgInteraction(
      enabled: _enabled,
      hovered: _enabled && _hovered,
      pressed: _enabled && _pressed,
      focusVisible:
          _enabled &&
          _focused &&
          FocusManager.instance.highlightMode == FocusHighlightMode.traditional,
    );
    return Semantics(
      container: true,
      button: widget.isButton,
      enabled: _enabled,
      selected: widget.selected,
      checked: widget.checked,
      toggled: widget.toggled,
      label: widget.semanticLabel,
      onTap: widget.onPressed,
      child: FocusableActionDetector(
        enabled: _enabled,
        focusNode: widget.focusNode,
        autofocus: widget.autofocus,
        descendantsAreFocusable: false,
        shortcuts: _shortcuts,
        actions: _actions,
        mouseCursor: _enabled ? widget.mouseCursor : SystemMouseCursors.basic,
        onFocusChange: (value) => setState(() => _focused = value),
        child: MouseRegion(
          onEnter: (_) => setState(() => _hovered = true),
          onExit: (_) => setState(() => _hovered = false),
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            excludeFromSemantics: true,
            onTapDown: _enabled ? (_) => _setPressed(true) : null,
            onTapUp: _enabled ? (_) => _setPressed(false) : null,
            onTapCancel: _enabled ? () => _setPressed(false) : null,
            onTap: _enabled ? _activate : null,
            child: widget.builder(context, interaction),
          ),
        ),
      ),
    );
  }
}
