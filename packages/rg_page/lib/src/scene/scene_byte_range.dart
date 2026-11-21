import 'scene_json.dart';

/// A half-open range of UTF-8 byte offsets into a text, as `rg_scene` writes cluster and source
/// ranges.
final class SceneByteRange {
  /// The bytes from [start] up to, not including, [end].
  const SceneByteRange(this.start, this.end);

  /// Reads `{start, end}`; the end may not precede the start.
  factory SceneByteRange.read(SceneJson json) {
    final start = json.field('start').integer();
    final end = json.field('end');
    final endValue = end.integer();
    if (endValue < start) {
      throw end.error('the range ends ($endValue) before it starts ($start)');
    }
    return SceneByteRange(start, endValue);
  }

  /// First byte.
  final int start;

  /// One past the last byte.
  final int end;

  @override
  bool operator ==(Object other) =>
      other is SceneByteRange && other.start == start && other.end == end;

  @override
  int get hashCode => Object.hash(start, end);

  @override
  String toString() => '[$start, $end)';
}
