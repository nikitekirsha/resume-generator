import 'package:flutter/widgets.dart';

import '../components/rg_toast_data.dart';
import 'rg_toaster_scope.dart';

/// Shows toasts in the closest [RgToasterHost].
abstract interface class RgToaster {
  /// How long a toast without an action stays on screen.
  static const Duration autoDismissAfter = Duration(seconds: 4);

  /// The toaster of the closest [RgToasterHost] above [context].
  static RgToaster of(BuildContext context) {
    final toaster = maybeOf(context);
    assert(toaster != null, 'No RgToasterHost above this context');
    return toaster!;
  }

  /// Like [of], or null when there is no host.
  static RgToaster? maybeOf(BuildContext context) =>
      context.getInheritedWidgetOfExactType<RgToasterScope>()?.toaster;

  /// Shows [data] at the bottom of the window, below the toasts already
  /// there, and returns a handle for [dismiss].
  RgToastHandle show(RgToastData data);

  /// Removes the toast of [handle]; does nothing when it is already gone.
  void dismiss(RgToastHandle handle);
}

/// Identifies a shown toast.
class RgToastHandle {
  /// Creates a handle; only toasters do.
  const RgToastHandle(this.id);

  /// A number unique within one host.
  final int id;

  @override
  bool operator ==(Object other) => other is RgToastHandle && other.id == id;

  @override
  int get hashCode => id.hashCode;
}
