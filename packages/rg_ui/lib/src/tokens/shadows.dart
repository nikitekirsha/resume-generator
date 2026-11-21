import 'package:flutter/painting.dart';

/// Elevation shadows. Everything else is separated by a lightness step or a
/// 1 px border.
abstract final class RgShadows {
  RgShadows._();

  /// Popovers and menus: `0 10 24`, black at 50%.
  static const List<BoxShadow> popover = [
    BoxShadow(color: Color(0x80000000), offset: Offset(0, 10), blurRadius: 24),
  ];

  /// Dialogs: `0 24 56`, black at 65%.
  static const List<BoxShadow> dialog = [
    BoxShadow(color: Color(0xA6000000), offset: Offset(0, 24), blurRadius: 56),
  ];
}
