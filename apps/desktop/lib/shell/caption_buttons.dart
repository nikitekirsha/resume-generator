import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';
import 'package:window_manager/window_manager.dart';

/// Minimize, maximize or restore, and close, at the right end of the title bar of a frameless
/// window (Windows and Linux).
///
/// Written for those platforms and not run anywhere yet: the buttons call the current window of
/// `window_manager`, drawn from the design system's icons.
class CaptionButtons extends StatelessWidget {
  /// Creates the three buttons.
  const CaptionButtons({super.key});

  /// Width of one button.
  static const double buttonWidth = 46;

  static void _toggleMaximize() {
    final window = WindowManager.instance.getCurrent();
    if (window == null) return;
    window.isMaximized ? window.unmaximize() : window.maximize();
  }

  @override
  Widget build(BuildContext context) {
    return Row(
      children: [
        _CaptionButton(
          icon: RgIcons.minus,
          label: 'Minimize',
          onPressed: () => WindowManager.instance.getCurrent()?.minimize(),
        ),
        const _CaptionButton(
          icon: RgIcons.fit,
          label: 'Maximize',
          onPressed: _toggleMaximize,
        ),
        _CaptionButton(
          icon: RgIcons.close,
          label: 'Close',
          danger: true,
          onPressed: () => WindowManager.instance.getCurrent()?.close(),
        ),
      ],
    );
  }
}

class _CaptionButton extends StatelessWidget {
  const _CaptionButton({
    required this.icon,
    required this.label,
    required this.onPressed,
    this.danger = false,
  });

  final RgIcons icon;
  final String label;
  final VoidCallback onPressed;
  final bool danger;

  @override
  Widget build(BuildContext context) {
    return RgPressable(
      onPressed: onPressed,
      semanticLabel: label,
      mouseCursor: SystemMouseCursors.basic,
      builder: (context, interaction) {
        final hovered = interaction.hovered || interaction.pressed;
        return Container(
          width: CaptionButtons.buttonWidth,
          height: double.infinity,
          alignment: Alignment.center,
          color: hovered
              ? (danger ? RgColors.statusDanger : RgColors.bgHover)
              : null,
          child: RgIcon(
            icon,
            tone: hovered && danger
                ? RgIconTone.onAccent
                : RgIconTone.secondary,
          ),
        );
      },
    );
  }
}
