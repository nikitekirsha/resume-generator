import 'dart:ui';

import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The languages whose headings, months and "Present" the core prints without a translation.
const Set<String> _builtInLanguages = {
  'en',
  'es',
  'pt',
  'fr',
  'de',
  'it',
  'ru',
  'uk',
  'pl',
  'tr',
  'zh',
  'ja',
};

/// The language a new resume starts in: the system's when the core prints it, else English.
final systemLanguageProvider = Provider<String>((ref) {
  final code = PlatformDispatcher.instance.locale.languageCode.toLowerCase();
  return _builtInLanguages.contains(code) ? code : 'en';
});
