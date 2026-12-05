import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/features/inspector/controller/theme_files.dart';
import 'package:resume_generator/src/bridge/api/inspector_actions.dart';
import 'package:rg_ui/rg_ui.dart';

import 'inspector_group.dart';

/// Saves the open version's theme through the save panel; a canceled panel does nothing.
Future<void> saveThemeAs(WidgetRef ref, BuildContext context) async {
  final toaster = RgToaster.maybeOf(context);
  final editor = ref.read(editorControllerProvider);
  final name = editor.value?.views.customization.themeName ?? 'Theme';
  final path = await ref.read(themeFilesProvider).chooseSavePath(name);
  if (path == null) return;
  await ref.read(editorControllerProvider.notifier).saveTheme(path, name);
  toaster?.show(const RgToastData(message: 'Theme saved'));
}

/// Reads a theme file chosen in the open panel and makes it the version's theme; a file that is
/// not a theme shows an error toast.
Future<void> importTheme(WidgetRef ref, BuildContext context) async {
  final toaster = RgToaster.maybeOf(context);
  final path = await ref.read(themeFilesProvider).chooseOpenPath();
  if (path == null) return;
  final failure = await ref
      .read(editorControllerProvider.notifier)
      .importTheme(path);
  if (failure != null) {
    toaster?.show(RgToastData(message: failure, kind: RgToastKind.error));
  }
}

/// The Customize panel that replaces the Design tab: section headings, bullets and spacing,
/// edited on a live page ("Editor / Theme customizer"). Every change customizes the version's
/// theme in the core, and dragging a slider is one undo step.
class CustomizePanel extends ConsumerWidget {
  /// Creates the panel for [editor]; [onBack] returns to the Design tab.
  const CustomizePanel({required this.editor, required this.onBack, super.key});

  /// The open resume.
  final EditorState editor;

  /// Called by the back arrow.
  final VoidCallback onBack;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final values = editor.views.customization;
    final controller = ref.read(editorControllerProvider.notifier);
    void change(CustomizationPatchView patch) => controller.customize(patch);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 18,
      children: [
        Row(
          spacing: RgSpacing.x2,
          children: [
            RgTooltip(
              message: 'Back to the design',
              child: RgIconButton(
                icon: RgIcons.back,
                label: 'Back to the design',
                onPressed: onBack,
              ),
            ),
            Expanded(
              child: Text(
                '${values.themeName} · customizing',
                style: RgTextStyles.bodyStrong.copyWith(
                  color: RgColors.textPrimary,
                ),
              ),
            ),
            RgButton(
              label: 'Save as...',
              onPressed: () => saveThemeAs(ref, context),
            ),
          ],
        ),
        InspectorGroup(
          label: 'SECTION HEADINGS',
          children: [
            RgSegmentedControl<HeadingChoiceView?>(
              semanticLabel: 'Section headings',
              value: values.heading,
              segments: const [
                RgSegment(value: HeadingChoiceView.rule, label: 'Rule'),
                RgSegment(value: HeadingChoiceView.caps, label: 'Caps'),
                RgSegment(value: HeadingChoiceView.standard, label: 'Standard'),
                RgSegment(value: HeadingChoiceView.chip, label: 'Chip'),
              ],
              onChanged: (heading) =>
                  change(CustomizationPatchView(heading: heading)),
            ),
          ],
        ),
        InspectorGroup(
          label: 'BULLETS',
          children: [
            RgSelect<BulletView>(
              label: 'Bullet',
              value: values.bullet,
              options: const [
                RgSelectOption(value: BulletView.dot, label: '• Dot'),
                RgSelectOption(value: BulletView.dash, label: '– Dash'),
              ],
              onChanged: (bullet) =>
                  change(CustomizationPatchView(bullet: bullet)),
            ),
          ],
        ),
        InspectorGroup(
          label: 'SPACING',
          spacing: 14,
          children: [
            RgSlider(
              label: 'Section gap',
              value: values.sectionGap,
              min: values.sectionGapMin,
              max: values.sectionGapMax,
              step: 1,
              valueFormatter: (value) => '${value.round()} pt',
              onChanged: (gap) =>
                  change(CustomizationPatchView(sectionGap: gap)),
            ),
            RgSlider(
              label: 'Line height',
              value: values.lineHeight,
              min: values.lineHeightMin,
              max: values.lineHeightMax,
              step: 0.05,
              valueFormatter: (value) => value.toStringAsFixed(2),
              onChanged: (height) =>
                  change(CustomizationPatchView(lineHeight: height)),
            ),
          ],
        ),
        Align(
          alignment: Alignment.centerLeft,
          child: RgButton(
            label: 'Import theme...',
            icon: RgIcons.upload,
            kind: RgButtonKind.ghost,
            onPressed: () => importTheme(ref, context),
          ),
        ),
      ],
    );
  }
}
