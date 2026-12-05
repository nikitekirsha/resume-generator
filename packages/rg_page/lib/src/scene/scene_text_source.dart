import 'scene_byte_range.dart';
import 'scene_json.dart';

/// What a text run shows, so a click can be mapped to a field and an offset.
sealed class SceneSourceTarget {
  const SceneSourceTarget();

  /// Reads `{kind: "field", field}` or `{kind: "value", node, value}`.
  factory SceneSourceTarget.read(SceneJson json) {
    final kind = json.field('kind');
    return switch (kind.string()) {
      'field' => SceneFieldTarget(json.field('field').string()),
      'value' => SceneValueTarget(
        node: json.field('node').string(),
        value: _readValueKind(json.field('value')),
      ),
      final other => throw kind.error(
        'unknown source kind "$other", expected "field" or "value"',
      ),
    };
  }
}

/// A text field of a node, written `<node>.<field>` by the core.
final class SceneFieldTarget extends SceneSourceTarget {
  /// The field reference `<node>.<field>`.
  const SceneFieldTarget(this.field);

  /// The field reference as the core writes it.
  final String field;
}

/// A value derived from a node (its dates, email, phone or link), not one of its texts.
final class SceneValueTarget extends SceneSourceTarget {
  /// The [value] of [node].
  const SceneValueTarget({required this.node, required this.value});

  /// The node id.
  final String node;

  /// Which value.
  final SceneValueKind value;
}

/// The kinds of derived values a run can show.
enum SceneValueKind {
  /// A formatted date range.
  dates,

  /// An email address.
  email,

  /// A phone number.
  phone,

  /// A web link.
  link,
}

SceneValueKind _readValueKind(SceneJson json) {
  final name = json.string();
  for (final kind in SceneValueKind.values) {
    if (kind.name == name) return kind;
  }
  throw json.error(
    'unknown value kind "$name", expected one of '
    '${SceneValueKind.values.map((kind) => kind.name).join(', ')}',
  );
}

/// Where a text run comes from and which bytes of that text it shows.
final class SceneTextSource {
  /// A source naming [target] and the [range] of its text that the run shows.
  const SceneTextSource({
    required this.target,
    required this.range,
    required this.generated,
    this.placeholder = false,
  });

  /// Reads `{target, range, generated}` and the optional `placeholder`.
  factory SceneTextSource.read(SceneJson json) => SceneTextSource(
    target: SceneSourceTarget.read(json.field('target')),
    range: SceneByteRange.read(json.field('range')),
    generated: json.field('generated').boolean(),
    placeholder: json.optionalField('placeholder')?.boolean() ?? false,
  );

  /// The field or value.
  final SceneSourceTarget target;

  /// The bytes of the target's text that the run shows.
  final SceneByteRange range;

  /// Whether the text was made by the core (a default title, a formatted date) and is not typed
  /// by the user.
  final bool generated;

  /// Whether the run is the hint of an empty field, shown by the editor in place of text.
  final bool placeholder;
}
