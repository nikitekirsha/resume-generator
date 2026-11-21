import 'dart:ui';

import 'scene_format_exception.dart';

/// A position in a scene JSON document that reads typed values and reports failures with the
/// path to the value.
final class SceneJson {
  const SceneJson._(this._value, this.path);

  /// The root of a document.
  const SceneJson.root(Object? value) : this._(value, r'$');

  final Object? _value;

  /// Where this value is, for error messages.
  final String path;

  /// An error at this position.
  SceneFormatException error(String message) =>
      SceneFormatException(path, message);

  static String _describe(Object? value) => switch (value) {
    null => 'null',
    String() => 'a string',
    bool() => 'a boolean',
    num() => 'a number',
    List<Object?>() => 'an array',
    Map<Object?, Object?>() => 'an object',
    _ => 'a ${value.runtimeType}',
  };

  SceneFormatException _expected(String what) =>
      error('expected $what, found ${_describe(_value)}');

  /// The member [key] of an object; fails when this is not an object or has no such member.
  SceneJson field(String key) {
    final value = _value;
    if (value is! Map<Object?, Object?>) throw _expected('an object');
    if (!value.containsKey(key)) {
      throw error('missing "$key"');
    }
    return SceneJson._(value[key], '$path.$key');
  }

  /// The member [key], or `null` when it is absent or null.
  SceneJson? optionalField(String key) {
    final value = _value;
    if (value is! Map<Object?, Object?>) throw _expected('an object');
    final member = value[key];
    return member == null ? null : SceneJson._(member, '$path.$key');
  }

  /// The members of an object, in document order.
  List<MapEntry<String, SceneJson>> entries() {
    final value = _value;
    if (value is! Map<Object?, Object?>) throw _expected('an object');
    return [
      for (final MapEntry(:key, :value) in value.entries)
        MapEntry('$key', SceneJson._(value, '$path.$key')),
    ];
  }

  /// The elements of an array.
  List<SceneJson> list() {
    final value = _value;
    if (value is! List<Object?>) throw _expected('an array');
    return [
      for (var i = 0; i < value.length; i++) SceneJson._(value[i], '$path[$i]'),
    ];
  }

  /// A finite number.
  double number() {
    final value = _value;
    if (value is! num) throw _expected('a number');
    if (!value.isFinite) throw error('expected a finite number');
    return value.toDouble();
  }

  /// A number that must not be negative.
  double nonNegativeNumber() {
    final value = number();
    if (value < 0) throw error('expected a number of at least 0, found $value');
    return value;
  }

  /// An integer in `[min, max]`.
  int integer({int min = 0, int max = 0xFFFFFFFF}) {
    final value = _value;
    if (value is! int) throw _expected('an integer');
    if (value < min || value > max) {
      throw error('expected an integer from $min to $max, found $value');
    }
    return value;
  }

  /// A string.
  String string() {
    final value = _value;
    if (value is! String) throw _expected('a string');
    return value;
  }

  /// A boolean.
  bool boolean() {
    final value = _value;
    if (value is! bool) throw _expected('a boolean');
    return value;
  }

  /// A `#RRGGBB` or `#RRGGBBAA` color.
  Color color() {
    final text = string();
    final match = _hexColor.firstMatch(text);
    if (match == null) {
      throw error('expected a #RRGGBB or #RRGGBBAA color, found "$text"');
    }
    final hex = match.group(1)!;
    final rgb = int.parse(hex.substring(0, 6), radix: 16);
    final alpha = hex.length == 8
        ? int.parse(hex.substring(6), radix: 16)
        : 255;
    return Color((alpha << 24) | rgb);
  }

  /// A point `{x, y}`.
  Offset point() => Offset(field('x').number(), field('y').number());

  /// A rectangle `{x, y, width, height}`; width and height must not be negative.
  Rect rect() => Rect.fromLTWH(
    field('x').number(),
    field('y').number(),
    field('width').nonNegativeNumber(),
    field('height').nonNegativeNumber(),
  );

  /// A size `{width, height}`; both must be positive.
  Size size() {
    final width = field('width');
    final height = field('height');
    final size = Size(width.number(), height.number());
    if (size.width <= 0) throw width.error('expected a positive number');
    if (size.height <= 0) throw height.error('expected a positive number');
    return size;
  }

  static final _hexColor = RegExp(r'^#([0-9a-fA-F]{6}(?:[0-9a-fA-F]{2})?)$');
}
