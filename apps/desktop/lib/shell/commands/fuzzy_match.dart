import 'package:flutter/foundation.dart';

/// How well a query matches a text, and which characters of the text it matched.
@immutable
final class FuzzyMatch {
  /// A match of [score] on the characters at [indices].
  const FuzzyMatch(this.score, this.indices);

  /// Higher is better.
  final int score;

  /// The positions in the text of the characters that matched, in order.
  final List<int> indices;
}

/// Matches [query] against [text] as a subsequence, ignoring case: "exp" matches "Export PDF" and
/// "ldf" matches "Export PDF" too, but "fdp" does not. Returns `null` when [query] is not a
/// subsequence. An empty query matches everything with no highlighted characters.
///
/// Among the ways to place the characters the best is chosen: characters at the start of a word
/// and characters that follow each other score more, gaps cost a little.
FuzzyMatch? fuzzyMatch(String query, String text) {
  final wanted = query.replaceAll(RegExp(r'\s+'), '').toLowerCase();
  if (wanted.isEmpty) return const FuzzyMatch(0, []);
  final lower = text.toLowerCase();
  final n = lower.length;
  final m = wanted.length;
  if (m > n) return null;

  const impossible = -1 << 30;
  // best[i][j]: the best score of matching wanted[0..i] with wanted[i] placed at text[j].
  final best = List.generate(m, (_) => List.filled(n, impossible));
  final from = List.generate(m, (_) => List.filled(n, -1));
  for (var i = 0; i < m; i++) {
    for (var j = i; j < n; j++) {
      if (lower[j] != wanted[i]) continue;
      final here = _bonus(text, j);
      if (i == 0) {
        best[i][j] = here - j.clamp(0, 6);
        continue;
      }
      for (var k = i - 1; k < j; k++) {
        final before = best[i - 1][k];
        if (before == impossible) continue;
        final joined = k == j - 1 ? 8 : -(j - k - 1).clamp(0, 4);
        final score = before + here + joined;
        if (score > best[i][j]) {
          best[i][j] = score;
          from[i][j] = k;
        }
      }
    }
  }
  var end = -1;
  var top = impossible;
  for (var j = 0; j < n; j++) {
    if (best[m - 1][j] > top) {
      top = best[m - 1][j];
      end = j;
    }
  }
  if (end < 0) return null;
  final indices = List.filled(m, 0);
  var at = end;
  for (var i = m - 1; i >= 0; i--) {
    indices[i] = at;
    at = from[i][at];
  }
  return FuzzyMatch(top, indices);
}

/// Extra score for a character that starts the text or a word, or is a capital in a name.
int _bonus(String text, int index) {
  if (index == 0) return 10;
  final previous = text[index - 1];
  if (previous == ' ' ||
      previous == '-' ||
      previous == '·' ||
      previous == '/') {
    return 8;
  }
  return 1;
}
