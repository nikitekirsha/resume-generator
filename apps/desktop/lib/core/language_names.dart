/// Names of the languages a resume can be written in, for menus and banners.
abstract final class LanguageNames {
  /// The languages offered by "Add a language", as BCP 47 tag and English name, in the order
  /// the select lists them.
  static const List<(String, String)> common = [
    ('en', 'English'),
    ('en-GB', 'English (United Kingdom)'),
    ('en-US', 'English (United States)'),
    ('de', 'German'),
    ('fr', 'French'),
    ('es', 'Spanish'),
    ('it', 'Italian'),
    ('pt', 'Portuguese'),
    ('pt-BR', 'Portuguese (Brazil)'),
    ('nl', 'Dutch'),
    ('pl', 'Polish'),
    ('cs', 'Czech'),
    ('sk', 'Slovak'),
    ('hu', 'Hungarian'),
    ('ro', 'Romanian'),
    ('bg', 'Bulgarian'),
    ('el', 'Greek'),
    ('tr', 'Turkish'),
    ('sv', 'Swedish'),
    ('da', 'Danish'),
    ('nb', 'Norwegian'),
    ('fi', 'Finnish'),
    ('ru', 'Russian'),
    ('uk', 'Ukrainian'),
    ('ar', 'Arabic'),
    ('he', 'Hebrew'),
    ('hi', 'Hindi'),
    ('zh', 'Chinese'),
    ('ja', 'Japanese'),
    ('ko', 'Korean'),
  ];

  static final Map<String, String> _names = {
    for (final (tag, name) in common) tag: name,
  };

  /// The English name of [tag] (`de` is German); the name of its base language when the tag has
  /// a region that is not listed, the tag itself when it is not known.
  static String of(String tag) =>
      _names[tag] ?? _names[tag.split('-').first] ?? tag;

  /// The short code for the language chip: `EN`, `DE`.
  static String code(String tag) => tag.split('-').first.toUpperCase();
}
