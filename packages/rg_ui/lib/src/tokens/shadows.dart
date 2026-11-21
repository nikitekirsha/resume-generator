import 'package:flutter/painting.dart';

/// Elevation shadows, one per layer kind. Everything else is separated by a
/// lightness step or a 1 px border.
abstract final class RgShadows {
  RgShadows._();

  /// Tooltips and keyboard hints: `0 4 12`, black at 40%.
  static const List<BoxShadow> tooltip = [
    BoxShadow(color: Color(0x66000000), offset: Offset(0, 4), blurRadius: 12),
  ];

  /// Floating toolbars on the page: `0 6 16`, black at 60%.
  static const List<BoxShadow> toolbar = [
    BoxShadow(color: Color(0x99000000), offset: Offset(0, 6), blurRadius: 16),
  ];

  /// Toasts: `0 8 20`, black at 60%.
  static const List<BoxShadow> toast = [
    BoxShadow(color: Color(0x99000000), offset: Offset(0, 8), blurRadius: 20),
  ];

  /// Popovers and menus: `0 10 24`, black at 60%.
  static const List<BoxShadow> popover = [
    BoxShadow(color: Color(0x99000000), offset: Offset(0, 10), blurRadius: 24),
  ];

  /// Dialogs and windows: `0 20 48`, black at 65%.
  static const List<BoxShadow> dialog = [
    BoxShadow(color: Color(0xA6000000), offset: Offset(0, 20), blurRadius: 48),
  ];

  /// The resume page on the canvas: `0 8 28`, black at 50%.
  static const List<BoxShadow> page = [
    BoxShadow(color: Color(0x80000000), offset: Offset(0, 8), blurRadius: 28),
  ];
}
