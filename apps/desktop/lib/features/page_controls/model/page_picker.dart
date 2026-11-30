import 'package:flutter/foundation.dart';
import 'package:flutter/painting.dart';

/// A picker open on the page: a popover or an inline editor anchored to a rectangle of a page
/// (in points from the page's top-left corner).
@immutable
sealed class PagePicker {
  const PagePicker({required this.page, required this.anchor});

  /// Zero-based page index.
  final int page;

  /// What the picker points at.
  final Rect anchor;
}

/// The start or the end of the dates of an entry, typed in place and picked from the months.
final class DatesPicker extends PagePicker {
  /// The start (or, with [end], the end) of the dates of [entry].
  const DatesPicker({
    required this.entry,
    required this.end,
    required super.page,
    required super.anchor,
  });

  /// The entry.
  final String entry;

  /// Whether the end is edited rather than the start.
  final bool end;
}

/// A contact; with no [contact] a new one is being added.
final class ContactPicker extends PagePicker {
  /// A contact popover.
  const ContactPicker({
    required super.page,
    required super.anchor,
    this.contact,
  });

  /// The contact, or `null` while a new one is added.
  final String? contact;
}

/// The tags of a line, edited in place; [node] is any node of the line.
final class TagsPicker extends PagePicker {
  /// The tag line holding [node].
  const TagsPicker({
    required this.node,
    required super.page,
    required super.anchor,
  });

  /// A tag or the owner of the line.
  final String node;
}

/// The settings of a section.
final class SectionSettingsPicker extends PagePicker {
  /// Settings of [section].
  const SectionSettingsPicker({
    required this.section,
    required super.page,
    required super.anchor,
  });

  /// The section.
  final String section;
}

/// The menu of sections to add, below [after].
final class AddSectionPicker extends PagePicker {
  /// Adds below the section [after]; at the end when `null`.
  const AddSectionPicker({
    required super.page,
    required super.anchor,
    this.after,
  });

  /// The section the new one goes below.
  final String? after;
}
