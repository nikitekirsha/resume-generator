import 'dart:math' as math;

import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/page_controls/view/add_section_anchor.dart';
import 'package:rg_page/rg_page.dart';
import 'package:rg_ui/rg_ui.dart';

/// What the first page says while the open version has no section: under the header, the way
/// to add one or to include the sections that exist. It is laid over
/// the page, so the header stays editable above it.
class EmptyVersionState extends ConsumerWidget {
  /// The message for [page] drawn at [scale] logical pixels per point.
  const EmptyVersionState({required this.page, required this.scale, super.key});

  /// The first page, whose header the message sits under.
  final ScenePage page;

  /// Logical pixels per point.
  final double scale;

  static const Color _title = Color(0xFF14141A);
  static const Color _hint = Color(0xFF6A6A75);

  /// The lowest point of what the page draws, in points: the header and its rule.
  static double contentBottom(ScenePage page) {
    var bottom = 0.0;
    for (final item in page.items) {
      final itemBottom = switch (item) {
        SceneText() => item.origin.dy + item.descent,
        SceneRectItem() => item.rect.bottom,
        SceneLine() => math.max(item.from.dy, item.to.dy),
        SceneEllipse() => item.rect.bottom,
        SceneLink() => 0.0,
      };
      bottom = math.max(bottom, itemBottom);
    }
    return bottom;
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return Positioned(
      left: 0,
      right: 0,
      top: contentBottom(page) * scale,
      bottom: 0,
      child: Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          spacing: 10,
          children: [
            Text(
              tr('This version has no sections yet'),
              style: const TextStyle(
                package: 'rg_ui',
                fontFamily: 'Inter',
                fontSize: 18,
                fontWeight: FontWeight.w600,
                color: _title,
              ),
            ),
            Text(
              tr(
                "Add a section from the outline, or tick some in What's included.",
              ),
              style: const TextStyle(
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
                  AddSectionAnchor(
                    builder: (context, open) => RgButton(
                      label: tr('Add a section'),
                      icon: RgIcons.plus,
                      kind: RgButtonKind.primary,
                      onPressed: open,
                    ),
                  ),
                  RgButton(
                    label: tr('Include sections...'),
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
