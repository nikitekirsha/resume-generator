import 'package:flutter/widgets.dart';

/// Wraps [child] in the ancestors overlay components need: text direction,
/// media query and an [Overlay] that fills the window.
Widget overlayApp(Widget child) {
  return Directionality(
    textDirection: TextDirection.ltr,
    child: MediaQuery(
      data: const MediaQueryData(),
      child: Overlay(initialEntries: [OverlayEntry(builder: (_) => child)]),
    ),
  );
}
