import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/features/settings/model/settings_edit.dart';
import 'package:resume_generator/features/tour/model/interface_tour_step.dart';

/// The number of steps of the interface tour: one for each part of the window it points at.
final int interfaceTourStepCount = TourTarget.values.length;

/// The step of the interface tour that is showing, counted from 0; `null` while the tour is
/// not running. It lives as long as the editor window listens to it.
final interfaceTourProvider =
    NotifierProvider.autoDispose<InterfaceTourController, int?>(
      InterfaceTourController.new,
    );

/// The part of the window each tour target marks, to measure where it is.
final tourTargetKeysProvider = Provider<Map<TourTarget, GlobalKey>>(
  (ref) => {
    for (final target in TourTarget.values)
      target: GlobalKey(debugLabel: 'tour ${target.name}'),
  },
);

/// Counts the tour targets that were laid out, so the tour measures again when a target it
/// points at appears after the tour started (the editor's parts are built after its window).
final tourTargetsLaidOutProvider = NotifierProvider<TourTargetsLaidOut, int>(
  TourTargetsLaidOut.new,
);

/// Controller behind [tourTargetsLaidOutProvider].
class TourTargetsLaidOut extends Notifier<int> {
  @override
  int build() => 0;

  /// Records that a target was laid out.
  void laidOut() => state++;
}

/// Controller behind [interfaceTourProvider].
class InterfaceTourController extends Notifier<int?> {
  @override
  int? build() => null;

  /// Starts the tour at its first step with both panels open, and remembers in the settings that
  /// it was shown.
  void start() {
    ref.read(editorUiProvider.notifier).showPanels();
    ref
        .read(settingsProvider.notifier)
        .change((settings) => settings.copyWith(interfaceTourShown: true));
    state = 0;
  }

  /// Goes to the next step; after the last one the tour ends.
  void next() {
    final step = state;
    if (step == null) return;
    state = step + 1 < interfaceTourStepCount ? step + 1 : null;
  }

  /// Goes back one step.
  void back() {
    final step = state;
    if (step == null || step == 0) return;
    state = step - 1;
  }

  /// Ends the tour.
  void skip() => state = null;
}
