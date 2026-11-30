import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/library/controller/library_controller.dart';
import 'package:resume_generator/features/library/model/library_item.dart';
import 'package:resume_generator/src/bridge/api/library.dart';
import 'package:rg_ui/rg_ui.dart';

/// The picture on a card: the first page of the resume as the core renders it, the design's
/// sketch of a page while it loads and for an import that is not a resume yet, and a notice
/// for a file that cannot be opened.
class ResumeThumbnail extends ConsumerWidget {
  /// The picture of [entry].
  const ResumeThumbnail({required this.entry, super.key});

  /// Width from the design (`Resume thumbnail`).
  static const double width = 220;

  /// Height from the design.
  static const double height = 286;

  /// Corner radius from the design.
  static const double radius = 3;

  /// The card whose page is shown.
  final LibraryEntry entry;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final id = entry.id;
    switch (kindOf(entry)) {
      case LibraryItemKind.damaged || LibraryItemKind.damagedImport:
        return const _DamagedPage();
      case LibraryItemKind.pendingImport:
        return const PageSketch();
      case LibraryItemKind.resume:
        if (id == null) return const PageSketch();
        final bytes = ref.watch(
          thumbnailProvider((id: id, modified: entry.modifiedUnixMs)),
        );
        return bytes.maybeWhen(
          data: (png) => ClipRRect(
            borderRadius: BorderRadius.circular(radius),
            child: SizedBox(
              width: width,
              height: height,
              child: Image.memory(
                png,
                fit: BoxFit.cover,
                alignment: Alignment.topCenter,
                gaplessPlayback: true,
                semanticLabel: 'First page of ${entry.name}',
              ),
            ),
          ),
          orElse: () => const PageSketch(),
        );
    }
  }
}

/// The design's sketch of a resume page: a white sheet with bars for the name, the headings and
/// the lines of text.
class PageSketch extends StatelessWidget {
  /// A sketch of a page.
  const PageSketch({super.key});

  static const Color _paper = Color(0xFFFFFFFF);
  static const Color _heading = Color(0xFF14141A);
  static const Color _subheading = Color(0xFF8A8A95);
  static const Color _entry = Color(0xFF6A6A75);
  static const Color _line = Color(0xFFC4C4CC);
  static const double _padding = 20;
  static const double _gap = 7;
  static const double _barRadius = 2;

  static const List<(double, double, Color)> _bars = [
    (96, 9, _heading),
    (70, 4, _subheading),
    (150, 3, _line),
    (40, 4, _heading),
    (180, 3, _line),
    (150, 3, _line),
    (54, 4, _heading),
    (120, 4, _entry),
    (170, 3, _line),
    (176, 3, _line),
    (140, 3, _line),
    (110, 4, _entry),
    (168, 3, _line),
    (150, 3, _line),
    (44, 4, _heading),
    (160, 3, _line),
  ];

  @override
  Widget build(BuildContext context) {
    return Container(
      width: ResumeThumbnail.width,
      height: ResumeThumbnail.height,
      padding: const EdgeInsets.all(_padding),
      decoration: BoxDecoration(
        color: _paper,
        borderRadius: BorderRadius.circular(ResumeThumbnail.radius),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: _gap,
        children: [
          for (final (width, height, color) in _bars)
            Container(
              width: width,
              height: height,
              decoration: BoxDecoration(
                color: color,
                borderRadius: BorderRadius.circular(_barRadius),
              ),
            ),
        ],
      ),
    );
  }
}

class _DamagedPage extends StatelessWidget {
  const _DamagedPage();

  @override
  Widget build(BuildContext context) {
    return Container(
      width: ResumeThumbnail.width,
      height: ResumeThumbnail.height,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: RgColors.bgSurface,
        borderRadius: BorderRadius.circular(ResumeThumbnail.radius),
        border: Border.all(color: RgColors.borderSubtle),
      ),
      child: const RgIcon(RgIcons.alert, tone: RgIconTone.danger, size: 28),
    );
  }
}
