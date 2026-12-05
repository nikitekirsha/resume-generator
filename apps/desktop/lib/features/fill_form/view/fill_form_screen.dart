import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/fill_form/controller/fill_form_controller.dart';
import 'package:resume_generator/shell/window_chrome.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/fill_form.dart';
import 'package:rg_ui/rg_ui.dart';

import 'fill_form_row.dart';
import 'fill_form_stepper.dart';
import 'fill_form_title_bar.dart';

/// The Fill a form window: every field of a version in the order employer forms ask for them,
/// each one copied by a click, with the version to list, "Keep on top" and "Copy all as text".
class FillFormScreen extends ConsumerWidget {
  /// The screen for [chrome].
  const FillFormScreen({this.chrome = WindowChrome.system, super.key});

  /// The size of the window.
  static const Size windowSize = Size(400, 760);

  /// Who draws the window's controls.
  final WindowChrome chrome;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final state = ref.watch(fillFormControllerProvider);
    return ColoredBox(
      color: RgColors.bgWindow,
      child: Column(
        children: [
          FillFormTitleBar(chrome: chrome),
          Expanded(
            child: state.when(
              data: (state) => _Content(state: state),
              loading: () => const SizedBox.expand(),
              error: (error, _) => _Failure(error: error),
            ),
          ),
        ],
      ),
    );
  }
}

class _Failure extends StatelessWidget {
  const _Failure({required this.error});

  final Object error;

  @override
  Widget build(BuildContext context) {
    final cause = error;
    return Padding(
      padding: const EdgeInsets.all(RgSpacing.x4),
      child: Text(
        tr("This resume can't be read: {reason}", {
          'reason': cause is BridgeError ? cause.message : cause,
        }),
        style: RgTextStyles.smallParagraph.copyWith(
          color: RgColors.statusDanger,
        ),
      ),
    );
  }
}

class _Content extends ConsumerWidget {
  const _Content({required this.state});

  final FillFormState state;

  static String get hint => tr(
    'Click a value to copy it, then paste into the application form. '
    'Nothing leaves this Mac.',
  );

  /// Line height of the hint.
  static const double _hintHeight = 1.45;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final controller = ref.read(fillFormControllerProvider.notifier);
    final fields = state.fields;
    final groups = <Widget>[
      _Group(
        title: tr('Contact'),
        rows: fields.contact,
        keyOf: FillFormRowKey.contact,
        copied: state.copied,
        onCopy: controller.copy,
        closed: fields.jobs.isEmpty && fields.schools.isEmpty,
      ),
      if (fields.jobs.isNotEmpty)
        _Group(
          title: tr('Experience'),
          rows: state.job,
          position: (state.jobIndex, fields.jobs.length),
          onStep: controller.stepJob,
          keyOf: (label) => FillFormRowKey.job(state.jobIndex, label),
          copied: state.copied,
          onCopy: controller.copy,
          closed: fields.schools.isEmpty,
        ),
      if (fields.schools.isNotEmpty)
        _Group(
          title: tr('Education'),
          rows: state.school,
          position: (state.schoolIndex, fields.schools.length),
          onStep: controller.stepSchool,
          keyOf: (label) => FillFormRowKey.school(state.schoolIndex, label),
          copied: state.copied,
          onCopy: controller.copy,
          closed: true,
        ),
    ];
    return Column(
      children: [
        Expanded(
          child: SingleChildScrollView(
            padding: const EdgeInsets.fromLTRB(
              RgSpacing.x4,
              14,
              RgSpacing.x4,
              RgSpacing.x4,
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: 14,
              children: [
                Text(
                  hint,
                  style: RgTextStyles.smallParagraph.copyWith(
                    height: _hintHeight,
                    color: RgColors.textTertiary,
                  ),
                ),
                RgSelect<String>(
                  label: tr('Version'),
                  value: state.versionId,
                  options: [
                    for (final version in state.versions)
                      RgSelectOption(value: version.id, label: version.name),
                  ],
                  onChanged: controller.selectVersion,
                ),
                ...groups,
              ],
            ),
          ),
        ),
        _Footer(state: state),
      ],
    );
  }
}

/// A titled list of rows. [position] (the index and the count) adds "1 of 3" and the arrows that
/// call [onStep].
class _Group extends StatelessWidget {
  const _Group({
    required this.title,
    required this.rows,
    required this.keyOf,
    required this.copied,
    required this.onCopy,
    required this.closed,
    this.position,
    this.onStep,
  });

  static const double _stepperPadding = 4;

  final String title;
  final List<FormFieldView> rows;
  final (int, int)? position;
  final void Function(int step)? onStep;
  final String Function(String label) keyOf;
  final String? copied;
  final void Function(String key, String value) onCopy;

  /// Whether the last row ends with a line: the list is the last thing in the window.
  final bool closed;

  @override
  Widget build(BuildContext context) {
    final position = this.position;
    final paged = position != null && position.$2 > 1;
    final label = paged
        ? tr('{title}  ·  {index} of {total}', {
            'title': title,
            'index': position.$1 + 1,
            'total': position.$2,
          }).toUpperCase()
        : title.toUpperCase();
    final heading = Text(
      label,
      style: RgTextStyles.groupLabel.copyWith(color: RgColors.textTertiary),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          child: paged
              ? Padding(
                  padding: const EdgeInsets.only(bottom: _stepperPadding),
                  child: Row(
                    mainAxisAlignment: MainAxisAlignment.spaceBetween,
                    children: [
                      heading,
                      FillFormStepper(
                        previousLabel: tr('Previous {title}', {
                          'title': title.toLowerCase(),
                        }),
                        nextLabel: tr('Next {title}', {
                          'title': title.toLowerCase(),
                        }),
                        onPrevious: position.$1 > 0
                            ? () => onStep?.call(-1)
                            : null,
                        onNext: position.$1 < position.$2 - 1
                            ? () => onStep?.call(1)
                            : null,
                      ),
                    ],
                  ),
                )
              : heading,
        ),
        for (var i = 0; i < rows.length; i++)
          FillFormRow(
            label: rows[i].label,
            display: rows[i].display,
            copied: copied == keyOf(rows[i].label),
            divider: closed || i < rows.length - 1,
            onCopy: () => onCopy(keyOf(rows[i].label), rows[i].value),
          ),
      ],
    );
  }
}

class _Footer extends ConsumerWidget {
  const _Footer({required this.state});

  final FillFormState state;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final controller = ref.read(fillFormControllerProvider.notifier);
    return Container(
      padding: const EdgeInsets.symmetric(
        horizontal: RgSpacing.x4,
        vertical: 10,
      ),
      decoration: const BoxDecoration(
        border: Border(top: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: Row(
        spacing: RgSpacing.x2,
        children: [
          RgTooltip(
            message: tr('Keep this window above the browser'),
            child: Semantics(
              label: tr('Keep on top'),
              container: true,
              child: Row(
                spacing: RgSpacing.x2,
                children: [
                  RgSwitch(
                    value: state.keepOnTop,
                    onChanged: controller.setKeepOnTop,
                  ),
                  GestureDetector(
                    behavior: HitTestBehavior.opaque,
                    onTap: () => controller.setKeepOnTop(!state.keepOnTop),
                    child: Text(
                      tr('Keep on top'),
                      style: RgTextStyles.hint.copyWith(
                        color: RgColors.textSecondary,
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
          const Spacer(),
          RgButton(
            label: state.copiedAll ? tr('Copied') : tr('Copy all as text'),
            onPressed: controller.copyAll,
          ),
        ],
      ),
    );
  }
}
