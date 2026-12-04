import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/shadows.dart';
import '../tokens/spacing.dart';

/// The popover panel of a menu: [RgMenuItem]s and [RgMenuSeparator]s on a
/// raised surface with a border and the popover shadow.
///
/// Arrow Up and Arrow Down move the highlight between enabled items, Return
/// or Space activates the highlighted one, and Escape calls [onClose]. The
/// menu does not position itself; place it with an overlay or a popup.
class RgMenu extends StatefulWidget {
  /// Creates a menu of [children].
  const RgMenu({
    required this.children,
    this.onClose,
    this.autofocus = true,
    this.width,
    super.key,
  });

  /// Padding between the panel border and the items.
  static const double padding = RgSpacing.x1;

  /// Space between items.
  static const double itemGap = 2;

  /// The items and separators, top to bottom.
  final List<Widget> children;

  /// Called when the user presses Escape.
  final VoidCallback? onClose;

  /// Whether the first enabled item (or the one with `autofocus`) takes
  /// keyboard focus when the menu appears.
  final bool autofocus;

  /// A fixed width; by default the menu is as wide as its widest item.
  final double? width;

  @override
  State<RgMenu> createState() => _RgMenuState();
}

class _RgMenuState extends State<RgMenu> {
  final FocusScopeNode _scope = FocusScopeNode(debugLabel: 'RgMenu');

  static const Map<ShortcutActivator, Intent> _shortcuts = {
    SingleActivator(LogicalKeyboardKey.arrowDown): NextFocusIntent(),
    SingleActivator(LogicalKeyboardKey.arrowUp): PreviousFocusIntent(),
    SingleActivator(LogicalKeyboardKey.escape): DismissIntent(),
  };

  late final Map<Type, Action<Intent>> _actions = {
    DismissIntent: CallbackAction<DismissIntent>(
      onInvoke: (_) {
        widget.onClose?.call();
        return null;
      },
    ),
    NextFocusIntent: CallbackAction<NextFocusIntent>(
      onInvoke: (_) => _scope.nextFocus(),
    ),
    PreviousFocusIntent: CallbackAction<PreviousFocusIntent>(
      onInvoke: (_) => _scope.previousFocus(),
    ),
  };

  @override
  void initState() {
    super.initState();
    if (widget.autofocus) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (!mounted) return;
        _scope.requestFocus();
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted && _scope.focusedChild == null) _scope.nextFocus();
        });
      });
    }
  }

  @override
  void dispose() {
    _scope.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    // Container adds the border width to the padding, as the design's
    // inside stroke does.
    Widget panel = Container(
      padding: const EdgeInsets.all(RgMenu.padding),
      decoration: BoxDecoration(
        color: RgColors.bgRaised,
        border: Border.all(color: RgColors.borderDefault),
        borderRadius: RgRadii.popover,
        boxShadow: RgShadows.popover,
      ),
      // A menu taller than the room it is given scrolls (a select of every region).
      child: SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: RgMenu.itemGap,
          children: widget.children,
        ),
      ),
    );
    panel = widget.width != null
        ? SizedBox(width: widget.width, child: panel)
        : IntrinsicWidth(child: panel);
    return FocusScope(
      node: _scope,
      child: FocusTraversalGroup(
        policy: ReadingOrderTraversalPolicy(),
        child: Shortcuts(
          shortcuts: _shortcuts,
          child: Actions(
            actions: _actions,
            child: Semantics(
              container: true,
              scopesRoute: false,
              explicitChildNodes: true,
              child: panel,
            ),
          ),
        ),
      ),
    );
  }
}
