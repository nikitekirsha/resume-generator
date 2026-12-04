import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:rg_ui/rg_ui.dart';

import 'settings_panel.dart';

/// The settings panel over a dimmed window. A click on the dimmed area or Escape closes it.
///
/// Flutter has no stable multi-window API yet, so the design's separate Settings window is a
/// panel of the same size inside the main window; it shrinks when the window is smaller.
/// Focus moves into the panel while it is open and goes back to where it was when it closes.
class SettingsOverlay extends ConsumerStatefulWidget {
  /// Creates the overlay.
  const SettingsOverlay({super.key});

  /// The least distance between the panel and the window's edge.
  static const double margin = RgSpacing.x6;

  @override
  ConsumerState<SettingsOverlay> createState() => _SettingsOverlayState();
}

class _SettingsOverlayState extends ConsumerState<SettingsOverlay> {
  final FocusScopeNode _scope = FocusScopeNode(debugLabel: 'Settings');
  FocusNode? _previous;

  @override
  void initState() {
    super.initState();
    _previous = FocusManager.instance.primaryFocus;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      _scope.requestFocus();
    });
  }

  @override
  void dispose() {
    final previous = _previous;
    _scope.dispose();
    if (previous != null && previous.context != null) {
      previous.requestFocus();
    }
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final close = ref.read(settingsPanelProvider.notifier).close;
    return CallbackShortcuts(
      bindings: {const SingleActivator(LogicalKeyboardKey.escape): close},
      child: FocusScope(
        node: _scope,
        child: Stack(
          children: [
            Positioned.fill(
              child: GestureDetector(
                behavior: HitTestBehavior.opaque,
                onTap: close,
                child: const ColoredBox(color: RgColors.overlayScrim),
              ),
            ),
            Padding(
              padding: const EdgeInsets.all(SettingsOverlay.margin),
              child: Center(
                child: ConstrainedBox(
                  constraints: const BoxConstraints(
                    maxWidth: SettingsPanel.width,
                    maxHeight: SettingsPanel.height,
                  ),
                  child: const RepaintBoundary(child: SettingsPanel()),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
