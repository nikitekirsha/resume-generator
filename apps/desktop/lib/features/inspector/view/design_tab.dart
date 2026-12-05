import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:rg_ui/rg_ui.dart';

import 'custom_accent_popover.dart';
import 'customize_panel.dart';
import 'inspector_group.dart';

/// The design of the open version: theme, page, density, fit to one page, font and accent. Every
/// control sends a design intent and the page is laid out again.
class DesignTab extends ConsumerStatefulWidget {
  /// Creates the tab for [editor].
  const DesignTab({required this.editor, super.key});

  /// The open resume.
  final EditorState editor;

  /// The accent swatches. The first is the theme's own accent, drawn as ink.
  static List<RgSwatchOption<AccentView>> get accents => [
    RgSwatchOption(
      value: AccentView.themeDefault,
      name: tr('Theme default'),
      color: const Color(0xFF14141A),
    ),
    RgSwatchOption(
      value: AccentView.violet,
      name: tr('Violet'),
      color: const Color(0xFF5B4BD1),
    ),
    RgSwatchOption(
      value: AccentView.blue,
      name: tr('Blue'),
      color: const Color(0xFF2F6BDB),
    ),
    RgSwatchOption(
      value: AccentView.teal,
      name: tr('Teal'),
      color: const Color(0xFF1F8A7A),
    ),
    RgSwatchOption(
      value: AccentView.orange,
      name: tr('Orange'),
      color: const Color(0xFFC2581C),
    ),
  ];

  @override
  ConsumerState<DesignTab> createState() => _DesignTabState();
}

class _DesignTabState extends ConsumerState<DesignTab> {
  static const String _customThemeId = 'custom';
  static const String _themeDefaultFont = '';
  static String get _densityHelp =>
      tr('Compact fits more on a page. Fit to one page tightens spacing');
  final RgPopoverController _customAccent = RgPopoverController();

  @override
  void dispose() {
    _customAccent.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final editor = widget.editor;
    final design = editor.views.design;
    final controller = ref.read(editorControllerProvider.notifier);
    final customizing = ref.watch(
      editorUiProvider.select((ui) => ui.customizing),
    );
    if (customizing) {
      return CustomizePanel(
        editor: editor,
        onBack: ref.read(editorUiProvider.notifier).closeCustomizing,
      );
    }
    void change(DesignPatchView patch) => controller.setDesign(patch);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 18,
      children: [
        InspectorGroup(
          label: tr('THEME'),
          children: [
            RgSelect<String>(
              label: null,
              value: design.themeId ?? _customThemeId,
              options: [
                for (final theme in editor.themes)
                  RgSelectOption(value: theme.id, label: theme.name),
                if (design.themeId == null)
                  RgSelectOption(
                    value: _customThemeId,
                    label: tr('{name} (custom)', {'name': design.themeName}),
                  ),
              ],
              onChanged: (id) {
                if (id != _customThemeId) change(DesignPatchView(themeId: id));
              },
            ),
            Align(
              alignment: Alignment.centerLeft,
              child: RgTooltip(
                message: tr(
                  'Change colors, fonts, spacing and headings of this theme',
                ),
                child: RgButton(
                  label: tr('Customize...'),
                  icon: RgIcons.sliders,
                  kind: RgButtonKind.ghost,
                  onPressed: ref.read(editorUiProvider.notifier).customizeTheme,
                ),
              ),
            ),
          ],
        ),
        InspectorGroup(
          label: tr('PAGE'),
          spacing: 10,
          children: [
            RgSegmentedControl<PageSizeView>(
              semanticLabel: tr('Page size'),
              value: design.page,
              segments: [
                const RgSegment(value: PageSizeView.a4, label: 'A4'),
                RgSegment(value: PageSizeView.usLetter, label: tr('US Letter')),
              ],
              onChanged: (page) => change(DesignPatchView(page: page)),
            ),
            RgTooltip(
              message: _densityHelp,
              child: RgSelect<DensityView>(
                label: tr('Density'),
                value: design.density,
                options: [
                  RgSelectOption(
                    value: DensityView.regular,
                    label: tr('Regular'),
                  ),
                  RgSelectOption(
                    value: DensityView.compact,
                    label: tr('Compact'),
                  ),
                ],
                onChanged: (density) =>
                    change(DesignPatchView(density: density)),
              ),
            ),
            RgTooltip(
              message: _densityHelp,
              child: Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 3,
                    children: [
                      Text(
                        tr('Fit to one page'),
                        style: RgTextStyles.body.copyWith(
                          color: RgColors.textPrimary,
                        ),
                      ),
                      Text(
                        tr('Tightens spacing'),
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
            ),
          ],
        ),
        InspectorGroup(
          label: tr('TYPE'),
          spacing: 10,
          children: [
            RgSelect<String>(
              label: tr('Font'),
              value: design.font ?? _themeDefaultFont,
              options: [
                RgSelectOption(
                  value: _themeDefaultFont,
                  label: tr('Theme default'),
                ),
                for (final family in editor.fonts)
                  RgSelectOption(value: family, label: family),
              ],
              onChanged: (family) => change(DesignPatchView(font: family)),
            ),
          ],
        ),
        InspectorGroup(
          label: tr('ACCENT'),
          children: [
            Align(
              alignment: Alignment.centerLeft,
              child: RgPopover(
                controller: _customAccent,
                child: RgSwatchPicker<AccentView>(
                  semanticLabel: tr('Accent'),
                  options: DesignTab.accents,
                  value: design.accent == AccentView.custom
                      ? null
                      : design.accent,
                  onChanged: (accent) =>
                      change(DesignPatchView(accent: accent)),
                  onCustom: _customAccent.toggle,
                  customLabel: tr('Custom...'),
                  customSelected: design.accent == AccentView.custom,
                ),
                builder: (context) => CustomAccentPopover(
                  current: design.customAccent,
                  start: _accentColor(design),
                  onChanged: (hex) =>
                      change(DesignPatchView(customAccent: hex)),
                ),
              ),
            ),
          ],
        ),
      ],
    );
  }

  /// Where the custom picker starts: the accent in use, or the first hue after the theme's own
  /// near-black, which is a poor place to start picking from.
  static Color _accentColor(DesignView design) {
    final chosen = DesignTab.accents
        .where((option) => option.value == design.accent)
        .firstOrNull;
    if (chosen == null || chosen.value == AccentView.themeDefault) {
      return DesignTab.accents[1].color;
    }
    return chosen.color;
  }
}
