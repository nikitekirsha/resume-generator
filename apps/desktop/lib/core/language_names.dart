import 'package:rg_ui/rg_ui.dart';

/// Names of the languages a resume can be written in, for menus and banners.
abstract final class LanguageNames {
  /// The languages offered by "Add a language", as BCP 47 tag and English name, in the order
  /// the select lists them.
  static List<(String, String)> get common => [
    ('en', tr('English')),
    ('en-GB', tr('English (United Kingdom)')),
    ('en-US', tr('English (United States)')),
    ('de', tr('German')),
    ('fr', tr('French')),
    ('es', tr('Spanish')),
    ('it', tr('Italian')),
    ('pt', tr('Portuguese')),
    ('pt-BR', tr('Portuguese (Brazil)')),
    ('nl', tr('Dutch')),
    ('pl', tr('Polish')),
    ('cs', tr('Czech')),
    ('sk', tr('Slovak')),
    ('hu', tr('Hungarian')),
    ('ro', tr('Romanian')),
    ('bg', tr('Bulgarian')),
    ('el', tr('Greek')),
    ('tr', tr('Turkish')),
    ('sv', tr('Swedish')),
    ('da', tr('Danish')),
    ('nb', tr('Norwegian')),
    ('fi', tr('Finnish')),
    ('ru', tr('Russian')),
    ('uk', tr('Ukrainian')),
    ('ar', tr('Arabic')),
    ('he', tr('Hebrew')),
    ('hi', tr('Hindi')),
    ('zh', tr('Chinese')),
    ('ja', tr('Japanese')),
    ('ko', tr('Korean')),
  ];

  /// The English name of [tag] (`de` is German); the name of its base language when the tag has
  /// a region that is not listed, the tag itself when it is not known.
  static String of(String tag) {
    final names = {for (final (tag, name) in common) tag: name};
    return names[tag] ?? names[tag.split('-').first] ?? tag;
  }

  /// The short code for the language chip: `EN`, `DE`.
  static String code(String tag) => tag.split('-').first.toUpperCase();
}
