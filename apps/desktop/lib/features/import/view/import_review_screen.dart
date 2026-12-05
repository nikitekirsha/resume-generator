import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/import/controller/import_controller.dart';
import 'package:resume_generator/features/import/model/import_stage.dart';
import 'package:resume_generator/features/import/model/review_text.dart';
import 'package:resume_generator/features/page_controls/model/date_text.dart';
import 'package:resume_generator/src/bridge/api/import.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:rg_ui/rg_ui.dart';

import 'privacy_note.dart';

/// "Review what we found": the text of the original on the left; on the right what the importer
/// read, a row per part with "OK" or "Check", the doubts to settle, and Cancel and "Create
/// resume".
class ImportReviewScreen extends ConsumerWidget {
  /// The review of [stage].
  const ImportReviewScreen({required this.stage, super.key});

  /// Width of the original's column.
  static const double sourceWidth = 600;

  static const EdgeInsets _parsedPadding = EdgeInsets.fromLTRB(32, 24, 32, 0);

  /// What is reviewed.
  final ImportReviewStage stage;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final pending = stage.pending;
    final flow = ref.read(importFlowProvider.notifier);
    final rows = [
      for (final row in pending.rows)
        if (row.kind != ReviewRowKindView.notes) row,
    ];
    final firstToCheck = rows.indexWhere((row) => row.needsCheck);
    return Row(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        SizedBox(
          width: sourceWidth,
          child: _Original(stage: stage),
        ),
        Expanded(
          child: Padding(
            padding: _parsedPadding,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: RgSpacing.x4,
              children: [
                Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: RgSpacing.x1,
                  children: [
                    Semantics(
                      header: true,
                      child: Text(
                        tr('Review what we found'),
                        style: RgTextStyles.heading.copyWith(
                          color: RgColors.textPrimary,
                        ),
                      ),
                    ),
                    Text(
                      tr(
                        'Read on {computer}, nothing was uploaded. {summary}.',
                        {'computer': thisComputer, 'summary': pending.summary},
                      ),
                      style: RgTextStyles.body.copyWith(
                        color: RgColors.textTertiary,
                      ),
                    ),
                  ],
                ),
                Expanded(
                  child: SingleChildScrollView(
                    child: _Findings(
                      rows: rows,
                      active: firstToCheck,
                      pendingId: pending.id,
                    ),
                  ),
                ),
                _ActionBar(stage: stage, flow: flow),
              ],
            ),
          ),
        ),
      ],
    );
  }
}

class _Original extends StatelessWidget {
  const _Original({required this.stage});

  final ImportReviewStage stage;

  static const Color _paper = Color(0xFFFFFFFF);
  static const Color _ink = Color(0xFF2A2A33);
  static const double _paperWidth = 540;

  /// The sheet is at least as tall as an A4 page, so a short text still reads as a page.
  static const double _paperMinHeight = _paperWidth * 297 / 210;
  static const EdgeInsets _paperPadding = EdgeInsets.fromLTRB(36, 34, 36, 30);
  static const TextStyle _text = TextStyle(
    package: 'rg_ui',
    fontFamily: 'Inter',
    fontSize: 11.5,
    height: 1.45,
    color: _ink,
  );

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.only(top: RgSpacing.x4),
      decoration: const BoxDecoration(
        color: RgColors.bgCanvas,
        border: Border(right: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: Column(
        spacing: RgSpacing.x3,
        children: [
          Row(
            mainAxisSize: MainAxisSize.min,
            spacing: RgSpacing.x2,
            children: [
              Text(
                tr('ORIGINAL'),
                style: RgTextStyles.groupLabel.copyWith(
                  color: RgColors.textTertiary,
                ),
              ),
              Text(
                sourceHint(stage.pending),
                style: RgTextStyles.meta.copyWith(color: RgColors.textTertiary),
              ),
            ],
          ),
          Expanded(
            child: SingleChildScrollView(
              child: Container(
                width: _paperWidth,
                constraints: const BoxConstraints(minHeight: _paperMinHeight),
                padding: _paperPadding,
                color: _paper,
                child: Text(stage.originalText, style: _text),
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _Findings extends StatelessWidget {
  const _Findings({
    required this.rows,
    required this.active,
    required this.pendingId,
  });

  final List<ReviewRowView> rows;
  final int active;
  final String pendingId;

  @override
  Widget build(BuildContext context) {
    return DecoratedBox(
      decoration: BoxDecoration(
        color: RgColors.bgSurface,
        borderRadius: RgRadii.popover,
        border: Border.all(color: RgColors.borderSubtle),
      ),
      child: ClipRRect(
        borderRadius: RgRadii.popover,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            for (var i = 0; i < rows.length; i++)
              _FindingRow(
                key: ValueKey('${rows[i].kind}-${rows[i].sectionId}-$i'),
                row: rows[i],
                active: i == active,
                last: i == rows.length - 1,
              ),
          ],
        ),
      ),
    );
  }
}

const double _fieldWidth = 100;
const double _rowGap = RgSpacing.x3;

class _FindingRow extends StatelessWidget {
  const _FindingRow({
    required this.row,
    required this.active,
    required this.last,
    super.key,
  });

  final ReviewRowView row;
  final bool active;
  final bool last;

  @override
  Widget build(BuildContext context) {
    final doubts = [
      for (final doubt in row.doubts)
        if (doubt.kind != DoubtKindView.unmatchedLine) doubt,
    ];
    final check = row.needsCheck;
    final value = !check || doubts.isEmpty
        ? row.summary
        : doubts.first.kind == DoubtKindView.groupedSkills
        ? doubts.first.message
        : '${row.summary} · ${doubts.first.message}';
    return Container(
      padding: const EdgeInsets.fromLTRB(14, 10, 14, 10),
      decoration: BoxDecoration(
        color: check && active ? RgColors.bgSelected : null,
        border: Border(
          bottom: last
              ? BorderSide.none
              : BorderSide(
                  color: check && active
                      ? RgColors.accentSoftBorder
                      : RgColors.borderSubtle,
                ),
        ),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 10,
        children: [
          Row(
            spacing: _rowGap,
            children: [
              SizedBox(
                width: _fieldWidth,
                child: Text(
                  rowLabel(row),
                  style: RgTextStyles.body.copyWith(
                    color: check && active
                        ? RgColors.textSecondary
                        : RgColors.textTertiary,
                  ),
                ),
              ),
              Expanded(
                child: Text(
                  value,
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: (check ? RgTextStyles.bodyStrong : RgTextStyles.body)
                      .copyWith(color: RgColors.textPrimary),
                ),
              ),
              RgBadge(
                label: check ? tr('Check') : tr('OK'),
                kind: check ? RgBadgeKind.warning : RgBadgeKind.success,
              ),
            ],
          ),
          if (check)
            for (final doubt in doubts) _DoubtFix(doubt: doubt),
        ],
      ),
    );
  }
}

class _DoubtFix extends ConsumerStatefulWidget {
  const _DoubtFix({required this.doubt});

  final DoubtView doubt;

  @override
  ConsumerState<_DoubtFix> createState() => _DoubtFixState();
}

class _DoubtFixState extends ConsumerState<_DoubtFix> {
  late final TextEditingController _start;
  late final TextEditingController _end;
  late final TextEditingController _name;

  static const double _dateWidth = 140;
  static const double _indent = _fieldWidth + _rowGap;

  DoubtView get _doubt => widget.doubt;

  @override
  void initState() {
    super.initState();
    final dates = _doubt.suggestedDates;
    _start = TextEditingController(
      text: dates?.start == null ? '' : DateText.of(dates!.start!),
    );
    _end = TextEditingController(text: _endText(dates));
    _name = TextEditingController();
  }

  static String _endText(DateRangeView? dates) {
    if (dates == null) return '';
    return switch (dates.endKind) {
      DateEndView.none => '',
      DateEndView.present => tr('Present'),
      DateEndView.date => dates.end == null ? '' : DateText.of(dates.end!),
    };
  }

  @override
  void dispose() {
    _start.dispose();
    _end.dispose();
    _name.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final flow = ref.read(importFlowProvider.notifier);
    final stage = ref.watch(importFlowProvider);
    final problem = stage is ImportReviewStage ? stage.problem : null;
    final hint = problem ?? _doubt.detail;
    final hintColor = problem == null
        ? RgColors.textSecondary
        : RgColors.statusDanger;
    switch (_doubt.kind) {
      case DoubtKindView.groupedSkills:
        return Padding(
          padding: const EdgeInsets.only(left: _indent),
          child: Wrap(
            spacing: 6,
            runSpacing: 6,
            children: [
              for (var i = 0; i < _doubt.suggestedGroups.length; i++)
                RgTag(
                  label: groupTag(_doubt.suggestedGroups[i]),
                  onRemove: () => flow.removeGroup(_doubt.id, i),
                ),
            ],
          ),
        );
      case DoubtKindView.missingName:
        return _fix(
          input: RgTextField(
            controller: _name,
            label: tr('Name'),
            placeholder: 'Jane Doe',
          ),
          hint: hint,
          hintColor: hintColor,
          onConfirm: () => flow.resolveText(_doubt.id, _name.text),
        );
      case DoubtKindView.unmatchedLine:
        return const SizedBox.shrink();
      case DoubtKindView.ambiguousDate ||
          DoubtKindView.datesOutOfOrder ||
          DoubtKindView.missingDates:
        final showStart =
            _doubt.kind != DoubtKindView.ambiguousDate ||
            _doubt.suggestedDates?.start == null;
        return _fix(
          input: Row(
            mainAxisSize: MainAxisSize.min,
            spacing: RgSpacing.x2,
            children: [
              if (showStart)
                SizedBox(
                  width: _dateWidth,
                  child: RgTextField(
                    controller: _start,
                    label: tr('Start date'),
                    placeholder: 'Mar 2021',
                  ),
                ),
              SizedBox(
                width: _dateWidth,
                child: RgTextField(
                  controller: _end,
                  label: tr('End date'),
                  placeholder: tr('Present'),
                  autofocus: true,
                ),
              ),
            ],
          ),
          hint: hint,
          hintColor: hintColor,
          onConfirm: () =>
              flow.resolveDates(_doubt.id, start: _start.text, end: _end.text),
        );
    }
  }

  Widget _fix({
    required Widget input,
    required String hint,
    required Color hintColor,
    required VoidCallback onConfirm,
  }) {
    return Padding(
      padding: const EdgeInsets.only(left: _indent),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.end,
        spacing: RgSpacing.x2,
        children: [
          input,
          Expanded(
            child: Padding(
              padding: const EdgeInsets.only(bottom: 6),
              child: Text(
                hint,
                style: RgTextStyles.small.copyWith(color: hintColor),
              ),
            ),
          ),
          RgButton(label: tr('Confirm'), onPressed: onConfirm),
        ],
      ),
    );
  }
}

class _ActionBar extends StatelessWidget {
  const _ActionBar({required this.stage, required this.flow});

  final ImportReviewStage stage;
  final ImportFlow flow;

  @override
  Widget build(BuildContext context) {
    final notes = stage.pending.notes.length;
    return Container(
      padding: const EdgeInsets.symmetric(vertical: 14),
      decoration: const BoxDecoration(
        border: Border(top: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: Row(
        spacing: RgSpacing.x2,
        children: [
          Expanded(
            child: Text(
              notes == 0 ? '' : notesText(notes),
              style: RgTextStyles.small.copyWith(color: RgColors.textTertiary),
            ),
          ),
          RgButton(label: tr('Cancel'), onPressed: flow.cancel),
          RgButton(
            label: tr('Create resume'),
            icon: RgIcons.arrowRight,
            kind: RgButtonKind.primary,
            onPressed: stage.creating ? null : flow.create,
          ),
        ],
      ),
    );
  }
}
