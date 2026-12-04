import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:rg_ui/rg_ui.dart';

/// Toasts that code without a widget context asks for: a damaged settings file, a failed
/// automatic backup. [AppNoticeHost] shows them.
class AppNotices extends Notifier<List<RgToastData>> {
  @override
  List<RgToastData> build() => const [];

  /// Queues [toast] for the window.
  void post(RgToastData toast) => state = [...state, toast];

  /// Queues an error toast with [message].
  void postError(String message) =>
      post(RgToastData(message: message, kind: RgToastKind.error));

  /// Returns the queued toasts and forgets them.
  List<RgToastData> take() {
    final queued = state;
    if (queued.isNotEmpty) state = const [];
    return queued;
  }
}

/// The queue of toasts waiting for the window.
final appNoticesProvider = NotifierProvider<AppNotices, List<RgToastData>>(
  AppNotices.new,
);

/// Shows the toasts of [appNoticesProvider] as they arrive. It sits below the toaster.
class AppNoticeHost extends ConsumerStatefulWidget {
  /// Wraps [child].
  const AppNoticeHost({required this.child, super.key});

  /// The window content.
  final Widget child;

  @override
  ConsumerState<AppNoticeHost> createState() => _AppNoticeHostState();
}

class _AppNoticeHostState extends ConsumerState<AppNoticeHost> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) => _show());
  }

  void _show() {
    if (!mounted) return;
    final toaster = RgToaster.maybeOf(context);
    if (toaster == null) return;
    for (final toast in ref.read(appNoticesProvider.notifier).take()) {
      toaster.show(toast);
    }
  }

  @override
  Widget build(BuildContext context) {
    ref.listen(appNoticesProvider, (_, queued) {
      if (queued.isNotEmpty) _show();
    });
    return widget.child;
  }
}
