import 'package:rg_ui/rg_ui.dart';

/// A part of the editor window the interface tour points at.
enum TourTarget {
  /// The outline panel with the versions.
  outline,

  /// The canvas with the page.
  page,

  /// The language chip of the title bar.
  language,

  /// The inspector.
  inspector,

  /// The search field of the title bar.
  search,

  /// The "Export PDF" button.
  export,
}

/// One stop of the interface tour: what it points at and what it says.
class InterfaceTourStep {
  const InterfaceTourStep({
    required this.target,
    required this.title,
    required this.message,
    this.sides = const [],
  });

  /// The part of the window that is highlighted.
  final TourTarget target;

  /// The heading of the popover.
  final String title;

  /// The text of the popover.
  final String message;

  /// The sides of the target the popover prefers; none puts it inside the target.
  final List<RgSpotlightSide> sides;
}

/// The six steps of the interface tour, in order. [undo] and [search] are the shortcuts the
/// texts name, written for the platform.
List<InterfaceTourStep> interfaceTourSteps({
  required String undo,
  required String search,
}) => [
  const InterfaceTourStep(
    target: TourTarget.outline,
    title: 'Your resume, part by part',
    message:
        'Every section is listed here. Click one to jump to it on the page. '
        'Drag the grip to reorder. Versions are at the bottom: one resume, one '
        'version per job.',
    sides: [RgSpotlightSide.right],
  ),
  InterfaceTourStep(
    target: TourTarget.page,
    title: 'Edit right on the page',
    message:
        'Click any text to change it. Hover a block for its controls: add, '
        'move or hide it. $undo undoes anything.',
  ),
  const InterfaceTourStep(
    target: TourTarget.language,
    title: 'One resume, several languages',
    message:
        'Switch the language you edit here. Every language shares the same '
        'versions and layout.',
    sides: [RgSpotlightSide.below],
  ),
  const InterfaceTourStep(
    target: TourTarget.inspector,
    title: 'Design, content, check',
    message:
        'Design sets the theme, page size and accent of this version. Content '
        'edits what you selected. Check scores the version the way screening '
        'tools read it.',
    sides: [RgSpotlightSide.left],
  ),
  InterfaceTourStep(
    target: TourTarget.search,
    title: 'Everything from the keyboard',
    message:
        'Press $search to jump to a section, run a command or open a setting.',
    sides: const [RgSpotlightSide.below],
  ),
  const InterfaceTourStep(
    target: TourTarget.export,
    title: "Export when you're ready",
    message:
        'The PDF matches the page exactly. Only real errors, like a missing '
        'name, stop the export.',
    sides: [RgSpotlightSide.below],
  ),
];
