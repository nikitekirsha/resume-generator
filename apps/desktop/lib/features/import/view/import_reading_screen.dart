import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/import/controller/import_controller.dart';
import 'package:resume_generator/features/import/model/import_stage.dart';
import 'package:resume_generator/src/bridge/api/import.dart';
import 'package:rg_ui/rg_ui.dart';

/// A source being read: its name, a progress bar and the steps the core reports.
class ImportReadingScreen extends ConsumerWidget {
  /// The reading screen for [stage].
  const ImportReadingScreen({required this.stage, super.key});

  /// Width of the progress bar.
  static const double barWidth = 320;

  /// What is being read and how far it is.
  final ImportReadingStage stage;

  static String _label(ImportReadingStage stage, ImportStepView step) {
    final state = stage.stateOf(step);
    final done = state == ImportStepState.done;
    switch (step) {
      case ImportStepView.readText:
        final pages = stage.pages;
        if (!done) return tr('Reading the text');
        if (pages == null) return tr('Read the text');
        return trn(
          pages,
          'Read the text layer: {count} page',
          'Read the text layer: {count} pages',
        );
      case ImportStepView.findSectionsAndDates:
        return done
            ? tr('Found sections and dates')
            : tr('Finding sections and dates');
      case ImportStepView.checkContacts:
        return done
            ? tr('Checked contacts and links')
            : tr('Checking contacts and links');
    }
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return Center(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        spacing: 14,
        children: [
          const RgIcon(RgIcons.doc, tone: RgIconTone.secondary, size: 28),
          Text(
            stage.source,
            style: RgTextStyles.dialogTitle.copyWith(
              color: RgColors.textPrimary,
            ),
          ),
          SizedBox(
            width: barWidth,
            child: RgProgressBar(
              value: stage.fraction,
              semanticLabel: tr('Reading {source}', {'source': stage.source}),
            ),
          ),
          Padding(
            padding: const EdgeInsets.only(top: RgSpacing.x2),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: RgSpacing.x2,
              children: [
                for (final step in ImportStepView.values)
                  _StepRow(
                    state: stage.stateOf(step),
                    label: _label(stage, step),
                  ),
              ],
            ),
          ),
          RgButton(
            label: tr('Cancel'),
            kind: RgButtonKind.ghost,
            onPressed: ref.read(importFlowProvider.notifier).cancel,
          ),
        ],
      ),
    );
  }
}

class _StepRow extends StatelessWidget {
  const _StepRow({required this.state, required this.label});

  final ImportStepState state;
  final String label;

  @override
  Widget build(BuildContext context) {
    final (icon, tone, color) = switch (state) {
      ImportStepState.done => (
        RgIcons.check,
        RgIconTone.success,
        RgColors.textSecondary,
      ),
      ImportStepState.running => (
        RgIcons.refresh,
        RgIconTone.accent,
        RgColors.textPrimary,
      ),
      ImportStepState.waiting => (
        RgIcons.dot,
        RgIconTone.tertiary,
        RgColors.textTertiary,
      ),
    };
    return Row(
      mainAxisSize: MainAxisSize.min,
      spacing: RgSpacing.x2,
      children: [
        RgIcon(icon, tone: tone),
        Text(label, style: RgTextStyles.body.copyWith(color: color)),
      ],
    );
  }
}
