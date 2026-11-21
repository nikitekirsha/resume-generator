// Generates lib/src/tokens/colors.g.dart from the design variables export.
//
// Usage: dart run tool/generate_tokens.dart [path/to/variables.json]
// Run `dart format .` afterwards.

import 'dart:convert';
import 'dart:io';

const _defaultInput = '../../design/tokens/variables.json';
const _output = 'lib/src/tokens/colors.g.dart';

void main(List<String> args) {
  final input = args.isEmpty ? _defaultInput : args.first;
  final json =
      jsonDecode(File(input).readAsStringSync()) as Map<String, dynamic>;
  final collections = {
    for (final c in json['collections'] as List<dynamic>)
      (c as Map<String, dynamic>)['name'] as String: c,
  };

  final primitives = _variables(collections['Primitives']);
  final semantic = _variables(collections['Semantic']);
  final icon = _variables(collections['Icon']);
  final iconModes =
      ((collections['Icon'] as Map<String, dynamic>)['modes'] as List<dynamic>)
          .cast<String>();

  final primitiveColors = {
    for (final e in primitives.entries)
      e.key: _hex((e.value.values.single) as String),
  };

  final out = StringBuffer()
    ..writeln('// Generated from the design variables. Do not edit.')
    ..writeln(
      '// Source: design/tokens/variables.json, '
      'tool/generate_tokens.dart',
    )
    ..writeln()
    ..writeln("import 'dart:ui' show Color;")
    ..writeln();

  // Primitives that no semantic token aliases would be unused constants.
  final used = {
    for (final v in semantic.values)
      (v.values.single as Map<String, dynamic>)['alias'] as String,
  };
  for (final e in primitiveColors.entries.where((e) => used.contains(e.key))) {
    out.writeln('const Color ${_primitiveName(e.key)} = Color(${e.value});');
  }

  out
    ..writeln()
    ..writeln(
      '/// Semantic colors of the dark theme. Components use only these.',
    )
    ..writeln('abstract final class RgColors {')
    ..writeln('  RgColors._();');
  for (final e in semantic.entries) {
    final alias =
        (e.value.values.single as Map<String, dynamic>)['alias'] as String;
    out
      ..writeln()
      ..writeln('  /// Design token `${e.key}`.')
      ..writeln(
        '  static const Color ${_camel(e.key)} = '
        '${_primitiveName(alias)};',
      );
  }
  out
    ..writeln()
    ..writeln(
      '  /// Every semantic color by its design token name, in design order.',
    )
    ..writeln('  static const Map<String, Color> byToken = {');
  for (final name in semantic.keys) {
    out.writeln("    '$name': ${_camel(name)},");
  }
  out
    ..writeln('  };')
    ..writeln('}')
    ..writeln()
    ..writeln('/// Tones of the design\'s `icon` color variable.')
    ..writeln('enum RgIconTone {');
  final iconValues = icon.values.single;
  for (var i = 0; i < iconModes.length; i++) {
    final mode = iconModes[i];
    final target =
        (iconValues[mode] as Map<String, dynamic>)['alias'] as String;
    final end = i == iconModes.length - 1 ? ';' : ',';
    out.writeln('  /// Icon mode `$mode`, alias of `$target`.');
    out.writeln('  ${_camel(mode)}(RgColors.${_camel(target)})$end');
    if (i != iconModes.length - 1) out.writeln();
  }
  out
    ..writeln()
    ..writeln('  const RgIconTone(this.color);')
    ..writeln()
    ..writeln('  /// The resolved color of this tone.')
    ..writeln('  final Color color;')
    ..writeln('}');

  File(_output).writeAsStringSync(out.toString());
  stdout.writeln('Wrote $_output');
}

Map<String, Map<String, dynamic>> _variables(Object? collection) {
  final vars =
      (collection! as Map<String, dynamic>)['variables']
          as Map<String, dynamic>;
  return {
    for (final e in vars.entries)
      e.key: e.value['values'] as Map<String, dynamic>,
  };
}

/// Converts `#RRGGBB` or `#RRGGBBAA` to a Dart `0xAARRGGBB` literal.
String _hex(String css) {
  final h = css.substring(1).toUpperCase();
  final rgb = h.substring(0, 6);
  final alpha = h.length == 8 ? h.substring(6) : 'FF';
  return '0x$alpha$rgb';
}

String _primitiveName(String name) => '_${_camel(name)}';

/// `bg/canvas` -> `bgCanvas`, `text/on-accent` -> `textOnAccent`,
/// `On accent` -> `onAccent`, `violet/6` -> `violet6`.
String _camel(String name) {
  final words = name
      .split(RegExp(r'[/\- ]+'))
      .where((w) => w.isNotEmpty)
      .toList();
  final first = words.first;
  final head = first[0].toLowerCase() + first.substring(1);
  return head +
      words.skip(1).map((w) => w[0].toUpperCase() + w.substring(1)).join();
}
