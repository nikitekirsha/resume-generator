import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:rg_ui/rg_ui.dart';

import 'inspector_group.dart';

/// The design of the open version: theme, page, density, fit to one page, font and accent. Every
/// control sends a design intent and the page is laid out again.
class DesignTab extends ConsumerWidget {
  /// Creates the tab for [editor].
  const DesignTab({required this.editor, super.key});

  /// The open resume.
  final EditorState editor;

  static const String _themeDefaultFont = '';

  /// The accent swatches. The first is the theme's own accent, drawn as the ink of the design.
  static const List<RgSwatchOption<AccentView>> accents = [
    RgSwatchOption(
      value: AccentView.themeDefault,
      name: 'Theme default',
      color: Color(0xFF14141A),
    ),
    RgSwatchOption(
      value: AccentView.violet,
      name: 'Violet',
      color: Color(0xFF5B4BD1),
    ),
    RgSwatchOption(
      value: AccentView.blue,
      name: 'Blue',
      color: Color(0xFF2F6BDB),
    ),
    RgSwatchOption(
      value: AccentView.teal,
      name: 'Teal',
      color: Color(0xFF1F8A7A),
    ),
    RgSwatchOption(
      value: AccentView.orange,
      name: 'Orange',
      color: Color(0xFFC2581C),
    ),
  ];

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final design = editor.views.design;
    final controller = ref.read(editorControllerProvider.notifier);
    void change(DesignPatchView patch) => controller.setDesign(patch);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 18,
      children: [
        InspectorGroup(
          label: 'THEME',
          children: [
            RgSelect<String>(
              label: null,
              value: design.themeId,
              placeholder: design.themeName,
              options: [
                for (final theme in editor.themes)
                  RgSelectOption(value: theme.id, label: theme.name),
              ],
              onChanged: (id) => change(DesignPatchView(themeId: id)),
            ),
            Align(
              alignment: Alignment.centerLeft,
              child: RgButton(
                label: 'Customize…',
                icon: RgIcons.sliders,
                kind: RgButtonKind.ghost,
                onPressed: () {},
              ),
            ),
          ],
        ),
        InspectorGroup(
          label: 'PAGE',
          spacing: 10,
          children: [
            RgSegmentedControl<PageSizeView>(
              semanticLabel: 'Page size',
              value: design.page,
              segments: const [
                RgSegment(value: PageSizeView.a4, label: 'A4'),
                RgSegment(value: PageSizeView.usLetter, label: 'US Letter'),
              ],
              onChanged: (page) => change(DesignPatchView(page: page)),
            ),
            RgSelect<DensityView>(
              label: 'Density',
              value: design.density,
              options: const [
                RgSelectOption(value: DensityView.regular, label: 'Regular'),
                RgSelectOption(value: DensityView.compact, label: 'Compact'),
              ],
              onChanged: (density) => change(DesignPatchView(density: density)),
            ),
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 3,
                  children: [
                    Text(
                      'Fit to one page',
                      style: RgTextStyles.body.copyWith(
                        color: RgColors.textPrimary,
                      ),
                    ),
                    Text(
                      'Tightens spacing',
                      style: RgTextStyles.meta.copyWith(
                        color: RgColors.textTertiary,
                      ),
                    ),
                  ],
                ),
                RgSwitch(
                  value: design.fitToOnePage,
                  onChanged: (value) =>
                      change(DesignPatchView(fitToOnePage: value)),
                ),
              ],
            ),
          ],
        ),
        InspectorGroup(
          label: 'TYPE',
          spacing: 10,
          children: [
            RgSelect<String>(
              label: 'Font',
              value: design.font ?? _themeDefaultFont,
              options: [
                const RgSelectOption(
                  value: _themeDefaultFont,
                  label: 'Theme default',
                ),
                for (final family in editor.fonts)
                  RgSelectOption(value: family, label: family),
              ],
              onChanged: (family) => change(DesignPatchView(font: family)),
            ),
          ],
        ),
        InspectorGroup(
          label: 'ACCENT',
          children: [
            Align(
              alignment: Alignment.centerLeft,
              child: RgSwatchPicker<AccentView>(
                semanticLabel: 'Accent',
                options: accents,
                value: design.accent == AccentView.custom
                    ? null
                    : design.accent,
                onChanged: (accent) => change(DesignPatchView(accent: accent)),
                onCustom: () {},
                customLabel: 'Custom…',
              ),
            ),
          ],
        ),
      ],
    );
  }
}
