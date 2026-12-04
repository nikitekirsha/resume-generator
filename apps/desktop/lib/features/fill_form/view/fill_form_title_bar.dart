import 'package:flutter/widgets.dart';
import 'package:resume_generator/shell/caption_buttons.dart';
import 'package:resume_generator/shell/window_chrome.dart';
import 'package:rg_ui/rg_ui.dart';
import 'package:window_manager/window_manager.dart';

/// The title bar of the Fill a form window: the title centered, the room for the platform's
/// window controls, and the drag area behind them.
///
/// On macOS the system's traffic lights stay where the system puts them. On Windows and Linux
/// the window is frameless and the bar ends in caption buttons. Where the system draws the title
/// bar there is none here.
class FillFormTitleBar extends StatelessWidget {
  /// The bar for [chrome].
  const FillFormTitleBar({
    required this.chrome,
    this.draggable = true,
    super.key,
  });

  /// Height from the design (`Title bar`).
  static const double height = 40;

  /// The width the three native traffic lights take, and the same on the other side to keep the
  /// title centered.
  static const double controlsWidth = 52;

  /// The title.
  static const String title = 'Fill a form';

  /// Who draws the window's controls.
  final WindowChrome chrome;

  /// Whether dragging the bar moves the window.
  final bool draggable;

  @override
  Widget build(BuildContext context) {
    if (chrome == WindowChrome.system) return const SizedBox.shrink();
    final macos = chrome == WindowChrome.macos;
    final frameless = chrome == WindowChrome.frameless;
    return Container(
      height: height,
      decoration: const BoxDecoration(
        color: RgColors.bgWindow,
        border: Border(bottom: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: Stack(
        children: [
          Positioned.fill(
            child: draggable
                // Not const: the package's constructor does not compile as one.
                // ignore: prefer_const_constructors
                ? DragToMoveArea(child: const SizedBox.expand())
                : const SizedBox.expand(),
          ),
          Positioned.fill(
            child: Padding(
              padding: EdgeInsets.only(
                left: macos ? RgSpacing.x4 - 2 : RgSpacing.x3,
                right: frameless ? 0 : RgSpacing.x3,
              ),
              child: Row(
                spacing: RgSpacing.x2,
                children: [
                  if (macos) const SizedBox(width: controlsWidth),
                  Expanded(
                    child: IgnorePointer(
                      child: Text(
                        title,
                        textAlign: TextAlign.center,
                        maxLines: 1,
                        style: RgTextStyles.bodyStrong.copyWith(
                          color: RgColors.textSecondary,
                        ),
                      ),
                    ),
                  ),
                  if (macos) const SizedBox(width: controlsWidth),
                  if (frameless) const CaptionButtons(),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
