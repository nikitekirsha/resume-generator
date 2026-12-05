import 'package:flutter/foundation.dart';

import 'package:rg_page/rg_page.dart';

/// Where a node of the resume sits on the laid-out pages.
@immutable
final class ScenePosition {
  /// The top of the first text of the node, [y] points from the top of page [page].
  const ScenePosition({required this.page, required this.y});

  /// Zero-based page index.
  final int page;

  /// Distance from the top of the page, in points.
  final double y;
}

/// Finds nodes on a scene through the sources of its text runs.
///
/// The core names the node of every run it lays out, so a node is where its first run is. A
/// section is found by its title run (the core writes one for default titles too); the contacts
/// block by its first contact, or by the hint of an empty contact line.
abstract final class ScenePositions {
  /// The id of the header node.
  static const String headerId = 'header';

  /// The id of the contact block node.
  static const String contactsId = 'contacts';

  /// The position of [nodeId] in [scene], or `null` when nothing of it is on the pages.
  static ScenePosition? find(SceneDocument scene, String nodeId) {
    for (var page = 0; page < scene.pages.length; page++) {
      for (final item in scene.pages[page].items) {
        if (item is! SceneText) continue;
        final target = item.source?.target;
        final node = switch (target) {
          SceneFieldTarget(:final field) => field.split('.').first,
          SceneValueTarget(:final node) => node,
          null => null,
        };
        final found = nodeId == contactsId
            ? _isContact(target)
            : node == nodeId;
        if (found) {
          return ScenePosition(page: page, y: item.origin.dy - item.ascent);
        }
      }
    }
    return null;
  }

  /// Whether [target] is a contact or the hint of the empty contact line: an email, phone or
  /// link value (the entry link comes after the header), or a location.
  static bool _isContact(SceneSourceTarget? target) => switch (target) {
    SceneValueTarget(:final value) => value != SceneValueKind.dates,
    SceneFieldTarget(:final field) => field.endsWith('.location'),
    null => false,
  };
}
