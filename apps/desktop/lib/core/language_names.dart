/// Names of the languages a resume can be written in, for menus and banners.
abstract final class LanguageNames {
  static const Map<String, String> _names = {
    'en': 'English',
    'de': 'German',
    'fr': 'French',
    'es': 'Spanish',
    'it': 'Italian',
    'pt': 'Portuguese',
    'nl': 'Dutch',
    'pl': 'Polish',
    'ru': 'Russian',
    'uk': 'Ukrainian',
    'tr': 'Turkish',
    'sv': 'Swedish',
    'cs': 'Czech',
  };

  /// The English name of [tag] (`de` is German); the tag itself when it is not known.
  static String of(String tag) => _names[tag.split('-').first] ?? tag;

  /// The short code for the language chip: `EN`, `DE`.
  static String code(String tag) => tag.split('-').first.toUpperCase();
}
