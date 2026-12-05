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
  InterfaceTourStep(
    target: TourTarget.outline,
    title: tr('Your resume, part by part'),
    message: tr(
      'Every section is listed here. Click one to jump to it on the page. '
      'Drag the grip to reorder. Versions are at the bottom: one resume, one '
      'version per job.',
    ),
    sides: [RgSpotlightSide.right],
  ),
  InterfaceTourStep(
    target: TourTarget.page,
    title: tr('Edit right on the page'),
    message: tr(
      'Click any text to change it. Hover a block for its controls: add, '
      'move or hide it. {undo} undoes anything.',
      {'undo': undo},
    ),
  ),
  InterfaceTourStep(
    target: TourTarget.language,
    title: tr('One resume, several languages'),
    message: tr(
      'Switch the language you edit here. Every language shares the same '
      'versions and layout.',
    ),
    sides: [RgSpotlightSide.below],
  ),
  InterfaceTourStep(
    target: TourTarget.inspector,
    title: tr('Design, content, check'),
    message: tr(
      'Design sets the theme, page size and accent of this version. Content '
      'edits what you selected. Check scores the version the way screening '
      'tools read it.',
    ),
    sides: [RgSpotlightSide.left],
  ),
  InterfaceTourStep(
    target: TourTarget.search,
    title: tr('Everything from the keyboard'),
    message: tr(
      'Press {search} to jump to a section, run a command or open a setting.',
      {'search': search},
    ),
    sides: const [RgSpotlightSide.below],
  ),
  InterfaceTourStep(
    target: TourTarget.export,
    title: tr("Export when you're ready"),
    message: tr(
      'The PDF matches the page exactly. Only real errors, like a missing '
      'name, stop the export.',
    ),
    sides: [RgSpotlightSide.below],
  ),
];
