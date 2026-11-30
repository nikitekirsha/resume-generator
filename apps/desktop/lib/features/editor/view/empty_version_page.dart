import 'package:flutter/widgets.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:rg_ui/rg_ui.dart';

/// The blank page shown while the open version includes no section.
class EmptyVersionPage extends ConsumerWidget {
  /// A blank page [width] wide at [zoom].
  const EmptyVersionPage({required this.width, required this.zoom, super.key});

  /// The width of the paper in logical pixels.
  final double width;

  /// The zoom of the canvas; the page keeps the design's proportion.
  final double zoom;

  /// Height of the empty page at 100 % (design: `Resume page (empty)`).
  static const double height = 790;

  static const Color _title = Color(0xFF14141A);
  static const Color _hint = Color(0xFF6A6A75);

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return Container(
      width: width,
      height: height * zoom,
      decoration: const BoxDecoration(
        color: Color(0xFFFFFFFF),
        boxShadow: RgShadows.page,
      ),
      child: Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          spacing: 10,
          children: [
            const Text(
              'This version has no sections yet',
              style: TextStyle(
                package: 'rg_ui',
                fontFamily: 'Inter',
                fontSize: 18,
                fontWeight: FontWeight.w600,
                color: _title,
              ),
            ),
            const Text(
              'Add a section from the outline, or tick some in “What’s included”.',
              style: TextStyle(
                package: 'rg_ui',
                fontFamily: 'Inter',
                fontSize: 14,
                color: _hint,
              ),
            ),
            Padding(
              padding: const EdgeInsets.only(top: 10),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                spacing: RgSpacing.x2,
                children: [
                  RgButton(
                    label: 'Add a section',
                    icon: RgIcons.plus,
                    kind: RgButtonKind.primary,
                    onPressed: () {},
                  ),
                  RgButton(
                    label: 'Include sections…',
                    onPressed: () => ref
                        .read(editorUiProvider.notifier)
                        .showTab(InspectorTab.content),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}
