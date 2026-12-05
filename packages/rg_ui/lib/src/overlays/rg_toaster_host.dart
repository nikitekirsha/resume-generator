import 'dart:async';

import 'package:flutter/widgets.dart';

import '../components/rg_toast.dart';
import '../components/rg_toast_data.dart';
import '../tokens/spacing.dart';
import 'rg_toaster.dart';
import 'rg_toaster_scope.dart';

/// Hosts toasts above [child], bottom center of the window.
///
/// Place it once under the application (for example in `WidgetsApp.builder`)
/// so toasts appear over dialogs as well. Toasts are stacked with the newest
/// at the bottom. A toast without an action disappears after
/// [RgToaster.autoDismissAfter]; one with an action stays until it is pressed.
class RgToasterHost extends StatefulWidget {
  /// Hosts toasts over [child].
  const RgToasterHost({required this.child, this.bottomInset = 0, super.key});

  /// Distance between the stack and the bottom of the window's content.
  static const double bottomMargin = RgSpacing.x4;

  /// Space between stacked toasts.
  static const double stackGap = RgSpacing.x3;

  /// The application.
  final Widget child;

  /// The height of a bar along the window bottom (a status bar) that toasts stay above.
  final double bottomInset;

  @override
  State<RgToasterHost> createState() => _RgToasterHostState();
}

class _Entry {
  _Entry(this.handle, this.data);

  final RgToastHandle handle;
  final RgToastData data;
  Timer? timer;
}

class _RgToasterHostState extends State<RgToasterHost> implements RgToaster {
  final List<_Entry> _entries = [];
  int _nextId = 0;

  @override
  void dispose() {
    for (final entry in _entries) {
      entry.timer?.cancel();
    }
    super.dispose();
  }

  @override
  RgToastHandle show(RgToastData data) {
    final entry = _Entry(RgToastHandle(_nextId++), data);
    if (!data.persistent) {
      entry.timer = Timer(
        RgToaster.autoDismissAfter,
        () => dismiss(entry.handle),
      );
    }
    setState(() => _entries.add(entry));
    return entry.handle;
  }

  @override
  void dismiss(RgToastHandle handle) {
    final index = _entries.indexWhere((e) => e.handle == handle);
    if (index < 0) return;
    _entries[index].timer?.cancel();
    if (mounted) setState(() => _entries.removeAt(index));
  }

  void _act(_Entry entry) {
    dismiss(entry.handle);
    entry.data.onAction?.call();
  }

  @override
  Widget build(BuildContext context) {
    return RgToasterScope(
      toaster: this,
      child: Stack(
        children: [
          Positioned.fill(child: widget.child),
          if (_entries.isNotEmpty)
            Positioned(
              left: RgSpacing.x4,
              right: RgSpacing.x4,
              bottom: widget.bottomInset + RgToasterHost.bottomMargin,
              child: Semantics(
                container: true,
                liveRegion: true,
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  spacing: RgToasterHost.stackGap,
                  children: [
                    for (final entry in _entries)
                      RgToast(
                        key: ValueKey(entry.handle.id),
                        data: entry.data,
                        onAction: () => _act(entry),
                      ),
                  ],
                ),
              ),
            ),
        ],
      ),
    );
  }
}
