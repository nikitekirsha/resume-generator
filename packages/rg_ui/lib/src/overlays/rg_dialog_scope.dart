import 'package:flutter/widgets.dart';

/// Marks the widgets below it as the content of a dialog.
///
/// [RgDialog] sets it. Components that behave differently inside dialogs ask
/// for it: [RgTooltip] stays hidden there while the user is typing.
class RgDialogScope extends InheritedWidget {
  /// Marks [child] as dialog content.
  const RgDialogScope({required super.child, super.key});

  /// Whether [context] is inside a dialog.
  static bool isInside(BuildContext context) =>
      context.getInheritedWidgetOfExactType<RgDialogScope>() != null;

  @override
  bool updateShouldNotify(RgDialogScope oldWidget) => false;
}
