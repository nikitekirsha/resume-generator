import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:path/path.dart' as p;

/// The folders whose `tr` and `trn` calls the catalogs translate, from apps/desktop.
const List<String> _sources = [
  'lib',
  '../../packages/rg_ui/lib',
  '../../packages/rg_page/lib',
];

/// What the code asks the catalogs for: the English key and whether it is a plural.
typedef _Key = ({String english, String? one, bool plural});

/// Run with `UPDATE_CATALOGS=1` to add the keys the catalogs lack (with empty translations) and
/// drop the ones the code no longer uses.
void main() {
  final keys = _keysInCode();
  final problems = keys.problems;

  test('every interface text is a literal the catalogs can key', () {
    expect(problems, isEmpty, reason: problems.join('\n'));
  });

  for (final language in _languages) {
    test('the $language catalog translates every interface text', () {
      final file = File('assets/i18n/$language.json');
      final catalog = (jsonDecode(file.readAsStringSync()) as Map)
          .cast<String, Object?>();
      if (Platform.environment['UPDATE_CATALOGS'] == '1') {
        file.writeAsStringSync(_updated(catalog, keys.list, language));
        return;
      }
      final errors = _errors(catalog, keys.list, language);
      expect(errors, isEmpty, reason: errors.join('\n'));
    });
  }
}

/// The languages with a catalog: every interface language but English.
const List<String> _languages = [
  'es',
  'pt-BR',
  'fr',
  'de',
  'it',
  'ru',
  'uk',
  'pl',
  'tr',
  'zh-Hans',
  'ja',
];

/// The plural forms a catalog gives for [language].
List<String> _forms(String language) => switch (language) {
  'ru' || 'uk' || 'pl' => const ['one', 'few', 'many'],
  'zh-Hans' || 'ja' => const ['other'],
  _ => const ['one', 'other'],
};

final RegExp _placeholder = RegExp(r'\{[a-z_]+\}');

Set<String> _placeholders(String text) =>
    _placeholder.allMatches(text).map((m) => m[0]!).toSet();

List<String> _errors(
  Map<String, Object?> catalog,
  List<_Key> keys,
  String language,
) {
  final errors = <String>[];
  final wanted = {for (final key in keys) key.english: key};
  for (final key in catalog.keys) {
    if (!wanted.containsKey(key)) errors.add('unused: $key');
  }
  for (final key in keys) {
    final value = catalog[key.english];
    final english = {
      ..._placeholders(key.english),
      ..._placeholders(key.one ?? ''),
    }..remove('{count}');
    if (key.plural) {
      if (value is! Map) {
        errors.add('not plural forms: ${key.english}');
        continue;
      }
      for (final form in _forms(language)) {
        final text = value[form];
        if (text is! String || text.isEmpty) {
          errors.add('no "$form" form: ${key.english}');
        } else if (!_placeholders(text).containsAll(english)) {
          errors.add('placeholders differ in "$form": ${key.english}');
        }
      }
    } else if (value is! String || value.isEmpty) {
      errors.add('missing: ${key.english}');
    } else if (!_same(_placeholders(value), _placeholders(key.english))) {
      errors.add('placeholders differ: ${key.english}');
    }
  }
  return errors;
}

bool _same(Set<String> a, Set<String> b) =>
    a.length == b.length && a.containsAll(b);

String _updated(
  Map<String, Object?> catalog,
  List<_Key> keys,
  String language,
) {
  final out = <String, Object?>{};
  for (final key in keys) {
    final value = catalog[key.english];
    if (key.plural) {
      final forms = value is Map ? value : const <String, Object?>{};
      out[key.english] = {
        for (final form in _forms(language)) form: forms[form] ?? '',
      };
    } else {
      out[key.english] = value is String ? value : '';
    }
  }
  return '${const JsonEncoder.withIndent('  ').convert(out)}\n';
}

({List<_Key> list, List<String> problems}) _keysInCode() {
  final list = <_Key>[];
  final seen = <String>{};
  final problems = <String>[];
  final files = [
    for (final folder in _sources)
      ...Directory(folder)
          .listSync(recursive: true)
          .whereType<File>()
          .where((f) => f.path.endsWith('.dart'))
          .where((f) => !f.path.contains('${p.separator}bridge${p.separator}'))
          .where((f) => !f.path.contains('${p.separator}i18n${p.separator}')),
  ]..sort((a, b) => a.path.compareTo(b.path));
  for (final file in files) {
    final scanner = _Scanner(file.readAsStringSync());
    for (final call in scanner.calls()) {
      final where = '${file.path}:${call.line}';
      if (call.error != null) {
        problems.add('$where: ${call.error}');
        continue;
      }
      if (seen.add(call.key.english)) list.add(call.key);
    }
  }
  return (list: list, problems: problems);
}

/// Finds `tr(` and `trn(` calls in Dart source and reads their literal English arguments.
class _Scanner {
  _Scanner(this.source);

  final String source;
  int _at = 0;

  Iterable<({_Key key, int line, String? error})> calls() sync* {
    final call = RegExp(r'(?<![\w.$])(trn?)\(');
    for (final match in call.allMatches(source)) {
      if (_inComment(match.start)) continue;
      _at = match.end;
      final line = '\n'.allMatches(source.substring(0, match.start)).length + 1;
      const none = (english: '', one: null, plural: false);
      if (match[1] == 'tr') {
        final english = _literals();
        yield english == null
            ? (key: none, line: line, error: 'tr needs a string literal')
            : (
                key: (english: english, one: null, plural: false),
                line: line,
                error: null,
              );
      } else {
        _skipArgument();
        final one = _literals();
        _skipSpace();
        if (one == null || !_take(',')) {
          yield (key: none, line: line, error: 'trn needs literal forms');
          continue;
        }
        final other = _literals();
        yield other == null
            ? (key: none, line: line, error: 'trn needs literal forms')
            : (
                key: (english: other, one: one, plural: true),
                line: line,
                error: null,
              );
      }
    }
  }

  bool _inComment(int index) {
    final start = source.lastIndexOf('\n', index) + 1;
    return source.substring(start, index).trimLeft().startsWith('//');
  }

  void _skipSpace() {
    while (_at < source.length && ' \t\r\n'.contains(source[_at])) {
      _at++;
    }
  }

  bool _take(String text) {
    if (source.startsWith(text, _at)) {
      _at += text.length;
      return true;
    }
    return false;
  }

  /// Skips the count of `trn`, up to the comma after it.
  void _skipArgument() {
    var depth = 0;
    while (_at < source.length) {
      final c = source[_at];
      if (c == "'" || c == '"') {
        _literal();
        continue;
      }
      if ('([{'.contains(c)) depth++;
      if (')]}'.contains(c)) depth--;
      _at++;
      if (c == ',' && depth == 0) return;
    }
  }

  /// One or more adjacent string literals without interpolation, joined; `null` otherwise.
  String? _literals() {
    _skipSpace();
    final parts = <String>[];
    while (true) {
      final part = _literal();
      if (part == null) break;
      parts.add(part);
      final before = _at;
      _skipSpace();
      if (_at >= source.length || !"'\"r".contains(source[_at])) {
        _at = before;
        break;
      }
    }
    return parts.isEmpty ? null : parts.join();
  }

  String? _literal() {
    final raw = _take('r');
    if (_at >= source.length) return null;
    final quote = source[_at];
    if (quote != "'" && quote != '"') return null;
    _at++;
    final out = StringBuffer();
    var interpolated = false;
    while (_at < source.length && source[_at] != quote) {
      final c = source[_at];
      if (c == r'\' && !raw) {
        final next = source[_at + 1];
        out.write(switch (next) {
          'n' => '\n',
          't' => '\t',
          _ => next,
        });
        _at += 2;
        continue;
      }
      if (c == r'$' && !raw) interpolated = true;
      out.write(c);
      _at++;
    }
    _at++;
    return interpolated ? null : out.toString();
  }
}
