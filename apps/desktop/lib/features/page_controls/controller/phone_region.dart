import 'dart:ui';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';

/// The region of the system's locale (`DE`), or `null` when the locale has none.
final systemRegionProvider = Provider<String?>((ref) {
  final code = PlatformDispatcher.instance.locale.countryCode;
  return code == null || code.isEmpty ? null : code;
});

/// The region phone numbers typed without a country code are read in: the one chosen in the
/// settings, else the region of the system's locale.
final phoneRegionProvider = Provider<String?>(
  (ref) =>
      ref.watch(
        settingsProvider.select(
          (settings) => settings.value?.general.phoneRegion,
        ),
      ) ??
      ref.watch(systemRegionProvider),
);
