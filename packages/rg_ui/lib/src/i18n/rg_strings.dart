/// The interface's texts in the person's language.
///
/// The English text is the key: code writes `tr('Add a bullet')`, and the catalog of the chosen
/// language maps it to the translation. A text the catalog lacks stays English. Placeholders
/// are named, `{name}`; a plural is keyed by its English `other` form and its translation holds
/// the forms the language uses (`one`, `few`, `many`, `other`).
abstract final class RgStrings {
  static String _language = 'en';
  static Map<String, Object?> _catalog = const {};

  /// The language in use, such as `pt-BR`.
  static String get language => _language;

  /// Uses [catalog] for [language] from now on; widgets built before keep their texts until
  /// they build again.
  static void use(String language, Map<String, Object?> catalog) {
    _language = language;
    _catalog = catalog;
  }

  /// Back to English.
  static void useEnglish() => use('en', const {});

  static Object? _entry(String english) => _catalog[english];
}

/// [english] in the interface language, with `{name}` placeholders filled from [args].
String tr(String english, [Map<String, Object?> args = const {}]) {
  final entry = RgStrings._entry(english);
  final text = entry is String && entry.isNotEmpty ? entry : english;
  return _fill(text, args);
}

/// The form of a plural for [count], keyed by the English [other]; `{count}` is filled with the
/// count and other placeholders from [args].
String trn(
  int count,
  String one,
  String other, [
  Map<String, Object?> args = const {},
]) {
  final english = count == 1 ? one : other;
  final entry = RgStrings._entry(other);
  var text = english;
  if (entry is Map) {
    final form =
        entry[rgPluralCategory(RgStrings.language, count)] ?? entry['other'];
    if (form is String && form.isNotEmpty) text = form;
  }
  return _fill(text, {'count': count, ...args});
}

String _fill(String text, Map<String, Object?> args) {
  var out = text;
  for (final MapEntry(:key, :value) in args.entries) {
    out = out.replaceAll('{$key}', '$value');
  }
  return out;
}

/// The plural category of [count] in [language], as the catalogs name them.
String rgPluralCategory(String language, int count) {
  final ten = count % 10;
  final hundred = count % 100;
  final few = ten >= 2 && ten <= 4 && (hundred < 12 || hundred > 14);
  switch (language) {
    case 'ru' || 'uk':
      if (ten == 1 && hundred != 11) return 'one';
      return few ? 'few' : 'many';
    case 'pl':
      if (count == 1) return 'one';
      return few ? 'few' : 'many';
    case 'fr' || 'pt-BR':
      return count <= 1 ? 'one' : 'other';
    case 'zh-Hans' || 'ja':
      return 'other';
    default:
      return count == 1 ? 'one' : 'other';
  }
}
