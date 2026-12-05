import 'dart:convert';
import 'dart:ui';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:rg_ui/rg_ui.dart';

/// A language the interface is offered in: its tag and its name in that language.
typedef InterfaceLanguage = ({String tag, String name});

/// Every language of the interface, English first.
const List<InterfaceLanguage> interfaceLanguages = [
  (tag: 'en', name: 'English'),
  (tag: 'es', name: 'Español'),
  (tag: 'pt-BR', name: 'Português (Brasil)'),
  (tag: 'fr', name: 'Français'),
  (tag: 'de', name: 'Deutsch'),
  (tag: 'it', name: 'Italiano'),
  (tag: 'ru', name: 'Русский'),
  (tag: 'uk', name: 'Українська'),
  (tag: 'pl', name: 'Polski'),
  (tag: 'tr', name: 'Türkçe'),
  (tag: 'zh-Hans', name: '中文（简体）'),
  (tag: 'ja', name: '日本語'),
];

/// The interface language for [locale]: its language when the interface has it, else English.
String interfaceLanguageFor(Locale locale) {
  final code = locale.languageCode.toLowerCase();
  for (final language in interfaceLanguages) {
    if (language.tag.split('-').first == code) return language.tag;
  }
  return 'en';
}

/// The locale of the system.
final systemLocaleProvider = Provider<Locale>(
  (ref) => PlatformDispatcher.instance.locale,
);

/// The interface language in use: the one the settings choose, else the system's. Resolving it
/// loads its texts for the interface and for the core.
final interfaceLanguageProvider = FutureProvider<String>((ref) async {
  final chosen = await ref.watch(
    settingsProvider.selectAsync((settings) => settings.interfaceLanguage),
  );
  final tag = chosen ?? interfaceLanguageFor(ref.watch(systemLocaleProvider));
  await useInterfaceLanguage(tag, ref.read(resumeCoreProvider));
  return tag;
});

/// Loads the texts of [tag] for the interface and for [core].
Future<void> useInterfaceLanguage(String tag, ResumeCore core) async {
  RgStrings.use(tag, await _catalog(tag));
  core.setInterfaceLanguage(tag);
}

Future<Map<String, Object?>> _catalog(String tag) async {
  if (tag == 'en') return const {};
  try {
    // Decoded here: `loadString` hands files over 50 KB to another isolate, which a catalog
    // does not need.
    final data = await rootBundle.load('assets/i18n/$tag.json');
    final text = utf8.decode(
      data.buffer.asUint8List(data.offsetInBytes, data.lengthInBytes),
    );
    return (jsonDecode(text) as Map).cast<String, Object?>();
  } on Object {
    // A catalog that is missing or damaged leaves the interface in English.
    return const {};
  }
}

/// Builds every widget again, so texts built in the previous language are replaced.
void rebuildForLanguage() {
  void mark(Element element) {
    element.markNeedsBuild();
    element.visitChildren(mark);
  }

  WidgetsBinding.instance.rootElement?.visitChildren(mark);
}
