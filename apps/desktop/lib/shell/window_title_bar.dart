import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';
import 'package:window_manager/window_manager.dart';

import 'caption_buttons.dart';
import 'window_chrome.dart';

/// The frame every screen's title bar shares: the design's 44 px bar with a bottom border, the
/// room for the platform's window controls and the drag area behind [content].
///
/// On macOS the system's traffic lights stay where the system puts them and [content] starts to
/// their right. On Windows and Linux the window is frameless and the bar ends in caption
/// buttons. The bar moves the window when dragged and zooms it on a double click, except over
/// the controls in [content].
class WindowTitleBar extends StatelessWidget {
  /// A bar for [chrome] around [content]; [draggable] lets the window be moved by it.
  const WindowTitleBar({
    required this.chrome,
    required this.draggable,
    required this.content,
    super.key,
  });

  /// Height from the design (`Title bar`).
  static const double height = 44;

  /// Where the content starts on macOS: the native traffic lights end before it (the design's
  /// 14 px padding, three lights, and the gaps after them).
  static const double trafficLightsInset = 88;

  /// Left padding where there are no traffic lights.
  static const double framelessInset = RgSpacing.x3;

  /// Which platform draws the window controls.
  final WindowChrome chrome;

  /// Whether dragging the bar moves the window.
  final bool draggable;

  /// The controls and the title.
  final Widget content;

  @override
  Widget build(BuildContext context) {
    final macos = chrome == WindowChrome.macos;
    return Container(
      height: height,
      decoration: const BoxDecoration(
        color: RgColors.bgWindow,
        border: Border(bottom: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: Stack(
        children: [
          // Behind the controls, so only the space between them moves the window.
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
                left: macos ? trafficLightsInset : framelessInset,
                right: chrome == WindowChrome.frameless ? 0 : RgSpacing.x3,
              ),
              child: Row(
                children: [
                  Expanded(child: content),
                  if (chrome == WindowChrome.frameless) ...[
                    const SizedBox(width: RgSpacing.x3),
                    const CaptionButtons(),
                  ],
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
