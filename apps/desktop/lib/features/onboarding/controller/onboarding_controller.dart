import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/features/import/controller/import_controller.dart';
import 'package:resume_generator/features/library/controller/library_controller.dart';
import 'package:resume_generator/features/page_controls/controller/phone_region.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/features/settings/model/settings_edit.dart';
import 'package:resume_generator/shell/app_notices.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';

/// How the person starts, chosen in the first step.
enum OnboardingStart {
  /// Read a resume that already exists.
  importResume,

  /// Open a new blank resume in the editor.
  blankPage,
}

/// Where the onboarding is.
@immutable
final class OnboardingState {
  /// The state at [step] (1 or 2) with the [start] chosen and the defaults picked so far.
  const OnboardingState({
    required this.step,
    required this.start,
    required this.paperSize,
    required this.phoneRegion,
  });

  /// Which of the two steps is showing.
  final int step;

  /// The way to start that is chosen.
  final OnboardingStart start;

  /// The paper size picked in step 2.
  final PageSizeView paperSize;

  /// The phone region picked in step 2; `null` is "from your system".
  final String? phoneRegion;

  /// This state with the given values replaced.
  OnboardingState copyWith({
    int? step,
    OnboardingStart? start,
    PageSizeView? paperSize,
    String? phoneRegion,
    bool clearPhoneRegion = false,
  }) => OnboardingState(
    step: step ?? this.step,
    start: start ?? this.start,
    paperSize: paperSize ?? this.paperSize,
    phoneRegion: clearPhoneRegion ? null : phoneRegion ?? this.phoneRegion,
  );
}

/// The first-run welcome: step 1 picks a way to start, step 2 two defaults.
final onboardingProvider =
    NotifierProvider<OnboardingController, OnboardingState>(
      OnboardingController.new,
    );

/// Controller behind [onboardingProvider].
class OnboardingController extends Notifier<OnboardingState> {
  @override
  OnboardingState build() => OnboardingState(
    step: 1,
    start: OnboardingStart.importResume,
    // US Letter where it is the habit, else A4.
    paperSize: ref
        .read(resumeCoreProvider)
        .paperSizeFor(ref.read(systemRegionProvider)),
    phoneRegion: null,
  );

  /// Chooses a way to start.
  void choose(OnboardingStart start) => state = state.copyWith(start: start);

  /// Goes to step 2.
  void next() => state = state.copyWith(step: 2);

  /// Goes back to step 1.
  void back() => state = state.copyWith(step: 1);

  /// Picks the paper size.
  void setPaperSize(PageSizeView size) =>
      state = state.copyWith(paperSize: size);

  /// Picks the phone region; `null` is "from your system".
  void setPhoneRegion(String? region) => state = region == null
      ? state.copyWith(clearPhoneRegion: true)
      : state.copyWith(phoneRegion: region);

  /// "Skip, open the library": the onboarding is done and the defaults stay as they are.
  Future<void> skip() async {
    _complete(saveDefaults: false);
    await ref.read(navigationProvider).showLibrary();
  }

  /// "Open Resume Generator": saves the defaults, marks the onboarding done and does what step
  /// 1 chose.
  Future<void> finish() async {
    final start = state.start;
    final settings = _complete(saveDefaults: true);
    switch (start) {
      case OnboardingStart.importResume:
        ref.read(importFlowProvider.notifier).showDrop();
      case OnboardingStart.blankPage:
        await _openBlank(settings);
    }
  }

  /// The settings with the onboarding done (and the chosen defaults when [saveDefaults]).
  SettingsView _complete({required bool saveDefaults}) {
    final chosen = state;
    ref
        .read(settingsProvider.notifier)
        .change(
          (settings) => settings.copyWith(
            general: saveDefaults
                ? chosen.phoneRegion == null
                      ? settings.general.copyWith(
                          paperSize: chosen.paperSize,
                          clearPhoneRegion: true,
                        )
                      : settings.general.copyWith(
                          paperSize: chosen.paperSize,
                          phoneRegion: chosen.phoneRegion,
                        )
                : settings.general,
            onboardingCompleted: true,
          ),
        );
    return ref.read(currentSettingsProvider);
  }

  Future<void> _openBlank(SettingsView settings) async {
    try {
      final library = await ref.read(libraryProvider.future);
      // The new resume must take the paper size just chosen.
      await library.applySettings(settings);
      final id = await ref
          .read(libraryControllerProvider.notifier)
          .createBlank();
      await ref.read(navigationProvider).openResume(id, focusName: true);
    } on BridgeError catch (error) {
      ref.read(appNoticesProvider.notifier).postError(error.message);
      await ref.read(navigationProvider).showLibrary();
    }
  }
}
