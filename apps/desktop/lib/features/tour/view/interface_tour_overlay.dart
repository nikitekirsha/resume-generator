import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/tour/controller/interface_tour_controller.dart';
import 'package:resume_generator/features/tour/model/interface_tour_step.dart';
import 'package:resume_generator/shell/commands/shortcut_catalog.dart';
import 'package:rg_ui/rg_ui.dart';

/// The interface tour at [step]: the part of the window it points at is outlined, the rest is
/// dimmed and a popover explains it.
///
/// Focus moves into the popover while the tour shows and goes back to where it was when the tour
/// ends. Esc skips, → and Return go to the next step and ← to the previous one.
class InterfaceTourOverlay extends ConsumerStatefulWidget {
  /// The overlay for the step counted from 0.
  const InterfaceTourOverlay({required this.step, super.key});

  /// The step that shows.
  final int step;

  @override
  ConsumerState<InterfaceTourOverlay> createState() =>
      _InterfaceTourOverlayState();
}

class _InterfaceTourOverlayState extends ConsumerState<InterfaceTourOverlay> {
  final FocusScopeNode _scope = FocusScopeNode(debugLabel: 'interface tour');
  FocusNode? _focusBefore;
  Rect? _target;

  @override
  void initState() {
    super.initState();
    _focusBefore = FocusManager.instance.primaryFocus;
    _scope.addListener(_keepFocus);
    WidgetsBinding.instance.addPostFrameCallback((_) => _focusPopover());
  }

  @override
  void dispose() {
    _scope
      ..removeListener(_keepFocus)
      ..dispose();
    final before = _focusBefore;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (before != null && before.context != null) before.requestFocus();
    });
    super.dispose();
  }

  void _focusPopover() {
    if (mounted && !_scope.hasFocus) _scope.requestFocus();
  }

  /// Takes focus back when something else took it (a dialog that was closing when the tour
  /// started), unless a dialog is open on top of the window.
  void _keepFocus() {
    if (_scope.hasFocus) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && (ModalRoute.of(context)?.isCurrent ?? true)) {
        _focusPopover();
      }
    });
  }

  /// Finds where the step's target is, in this overlay's coordinates.
  void _measure(TourTarget target) {
    final box = ref
        .read(tourTargetKeysProvider)[target]
        ?.currentContext
        ?.findRenderObject();
    final own = context.findRenderObject();
    Rect? rect;
    if (box is RenderBox &&
        box.attached &&
        box.hasSize &&
        own is RenderBox &&
        own.hasSize) {
      rect = own.globalToLocal(box.localToGlobal(Offset.zero)) & box.size;
    }
    if (rect != _target) setState(() => _target = rect);
  }

  @override
  Widget build(BuildContext context) {
    final shortcuts = ref.watch(shortcutMapProvider);
    // A target laid out after the tour started is measured on the next frame.
    ref.watch(tourTargetsLaidOutProvider);
    final controller = ref.read(interfaceTourProvider.notifier);
    final platform = defaultTargetPlatform;
    final steps = interfaceTourSteps(
      undo: (shortcuts.combo('undo') ?? const RgKeyCombo('Z', command: true))
          .text(platform),
      search:
          (shortcuts.combo('search') ?? const RgKeyCombo('K', command: true))
              .text(platform),
    );
    final step = widget.step;
    final current = steps[step];
    // The window's size changes where the target is.
    MediaQuery.sizeOf(context);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) _measure(current.target);
    });
    final last = step == steps.length - 1;
    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.escape): controller.skip,
        const SingleActivator(LogicalKeyboardKey.arrowRight): controller.next,
        const SingleActivator(LogicalKeyboardKey.enter): controller.next,
        const SingleActivator(LogicalKeyboardKey.numpadEnter): controller.next,
        const SingleActivator(LogicalKeyboardKey.arrowLeft): controller.back,
      },
      child: FocusScope(
        node: _scope,
        child: RgSpotlight(
          target: _target,
          step: tr('{step} of {count}', {
            'step': step + 1,
            'count': steps.length,
          }),
          title: current.title,
          message: current.message,
          sides: current.sides,
          leading: RgButton(
            label: tr('Skip'),
            kind: RgButtonKind.ghost,
            onPressed: controller.skip,
          ),
          actions: [
            RgButton(
              label: tr('Back'),
              onPressed: step == 0 ? null : controller.back,
            ),
            RgButton(
              label: last ? tr('Done') : tr('Next'),
              kind: RgButtonKind.primary,
              onPressed: controller.next,
            ),
          ],
        ),
      ),
    );
  }
}
