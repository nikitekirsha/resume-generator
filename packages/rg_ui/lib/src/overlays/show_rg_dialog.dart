import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../i18n/rg_strings.dart';
import '../tokens/colors.g.dart';
import '../tokens/spacing.dart';

/// How long a dialog takes to fade in and out.
const Duration rgDialogTransitionDuration = Duration(milliseconds: 150);

/// Minimum distance between a dialog and the window edge.
const double _windowMargin = RgSpacing.x6;

/// Presents the dialog built by [builder] centered over a dimmed window and
/// completes with the value passed to `Navigator.pop`, or null when it was
/// dismissed.
///
/// Focus stays inside the dialog while it is open and returns to the previous
/// control when it closes. Escape closes it; a click on the scrim closes it
/// unless [barrierDismissible] is false. [alignment] places the dialog in the
/// window; a command palette sits near the top instead of the center.
Future<T?> showRgDialog<T>(
  BuildContext context,
  WidgetBuilder builder, {
  bool barrierDismissible = true,
  String? barrierLabel,
  Alignment alignment = Alignment.center,
}) {
  return Navigator.of(context, rootNavigator: true).push(
    RawDialogRoute<T>(
      barrierDismissible: barrierDismissible,
      barrierColor: RgColors.overlayScrim,
      barrierLabel: barrierLabel ?? tr('Close dialog'),
      transitionDuration: rgDialogTransitionDuration,
      pageBuilder: (context, _, _) => _DialogShell(
        alignment: alignment,
        child: Builder(builder: builder),
      ),
      transitionBuilder: (context, animation, _, child) =>
          FadeTransition(opacity: animation, child: child),
    ),
  );
}

class _DialogShell extends StatefulWidget {
  const _DialogShell({required this.alignment, required this.child});

  final Alignment alignment;
  final Widget child;

  @override
  State<_DialogShell> createState() => _DialogShellState();
}

class _DialogShellState extends State<_DialogShell> {
  static const Map<ShortcutActivator, Intent> _shortcuts = {
    SingleActivator(LogicalKeyboardKey.escape): DismissIntent(),
  };

  late final Map<Type, Action<Intent>> _actions = {
    DismissIntent: CallbackAction<DismissIntent>(
      onInvoke: (_) {
        Navigator.of(context).maybePop();
        return null;
      },
    ),
  };

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      final scope = FocusScope.of(context);
      if (scope.focusedChild == null) scope.nextFocus();
    });
  }

  @override
  Widget build(BuildContext context) {
    return Shortcuts(
      shortcuts: _shortcuts,
      child: Actions(
        actions: _actions,
        child: FocusScope(
          child: Padding(
            padding: const EdgeInsets.all(_windowMargin),
            child: Align(alignment: widget.alignment, child: widget.child),
          ),
        ),
      ),
    );
  }
}
