import 'package:flutter/widgets.dart';

import 'rg_toaster.dart';

/// Exposes a toaster to the widgets below an [RgToasterHost].
class RgToasterScope extends InheritedWidget {
  /// Provides [toaster] to [child].
  const RgToasterScope({
    required this.toaster,
    required super.child,
    super.key,
  });

  /// The toaster of the host.
  final RgToaster toaster;

  @override
  bool updateShouldNotify(RgToasterScope oldWidget) =>
      toaster != oldWidget.toaster;
}
