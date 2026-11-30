import 'dart:ui';

import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The region phone numbers typed without a country code are read in. It starts as the region
/// of the system's locale; a setting can replace it.
final phoneRegionProvider = Provider<String?>((ref) {
  final code = PlatformDispatcher.instance.locale.countryCode;
  return code == null || code.isEmpty ? null : code;
});
