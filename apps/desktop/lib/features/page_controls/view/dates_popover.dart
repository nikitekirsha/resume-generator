import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:rg_ui/rg_ui.dart';

import '../model/date_text.dart';

/// The dates of an entry: a start and an end that are typed ("mar 21", "3/2021", "now") or
/// picked from the month grid, one after the other (design: `Popover / Date picker`, with a
/// segmented switch between the two ends). What is typed goes to the core on every key; a text
/// that is not a date stays a draft ("Unsaved changes") and shows why under the field.
class DatesPopover extends ConsumerStatefulWidget {
  /// The dates of [entry].
  const DatesPopover({required this.entry, required this.onDone, super.key});

  /// The entry.
  final String entry;

  /// Closes the popover.
  final VoidCallback onDone;

  @override
  ConsumerState<DatesPopover> createState() => _DatesPopoverState();
}

class _DatesPopoverState extends ConsumerState<DatesPopover> {
  final TextEditingController _start = TextEditingController();
  final TextEditingController _end = TextEditingController();
  final FocusNode _startFocus = FocusNode();
  final FocusNode _endFocus = FocusNode();
  DateFieldView _field = DateFieldView.start;
  late EntryDatesView _dates;

  CoreSession get _session =>
      ref.read(editorControllerProvider).requireValue.session;

  @override
  void initState() {
    super.initState();
    _dates = _session.entryDates(widget.entry);
    _start.text = DateText.start(_dates);
    _end.text = DateText.end(_dates);
    _startFocus.addListener(() {
      if (_startFocus.hasFocus) setState(() => _field = DateFieldView.start);
    });
    _endFocus.addListener(() {
      if (_endFocus.hasFocus) setState(() => _field = DateFieldView.end);
    });
  }

  @override
  void dispose() {
    _start.dispose();
    _end.dispose();
    _startFocus.dispose();
    _endFocus.dispose();
    super.dispose();
  }

  Future<void> _send(DateFieldView field, String text) async {
    await ref
        .read(editorControllerProvider.notifier)
        .edit(
          (session) => session.setDate(widget.entry, field, text),
          viewsLater: true,
        );
    if (mounted) setState(() => _dates = _session.entryDates(widget.entry));
  }

  void _picked(RgDateValue? value) {
    final text = DateText.typed(value);
    final controller = _field == DateFieldView.start ? _start : _end;
    controller.text = text;
    controller.selection = TextSelection.collapsed(offset: text.length);
    _send(_field, text);
  }

  @override
  Widget build(BuildContext context) {
    final startField = _field == DateFieldView.start;
    final picked = startField
        ? DateText.startValue(_dates)
        : DateText.endValue(_dates);
    return SizedBox(
      width: RgDatePicker.width + 2 * RgPopover.defaultPadding,
      child: Padding(
        padding: const EdgeInsets.all(RgPopover.defaultPadding),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: RgSpacing.x3,
          children: [
            RgSegmentedControl<DateFieldView>(
              semanticLabel: 'Start or end',
              value: _field,
              onChanged: (field) {
                setState(() => _field = field);
                (field == DateFieldView.start ? _startFocus : _endFocus)
                    .requestFocus();
              },
              segments: const [
                RgSegment(value: DateFieldView.start, label: 'Start'),
                RgSegment(value: DateFieldView.end, label: 'End'),
              ],
            ),
            Row(
              spacing: RgSpacing.x2,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Expanded(
                  child: RgTextField(
                    controller: _start,
                    focusNode: _startFocus,
                    placeholder: 'Mar 2021',
                    errorText: _dates.startDraft?.reason,
                    onChanged: (text) => _send(DateFieldView.start, text),
                    onSubmitted: (_) => widget.onDone(),
                  ),
                ),
                Expanded(
                  child: RgTextField(
                    controller: _end,
                    focusNode: _endFocus,
                    placeholder: 'Present',
                    errorText: _dates.endDraft?.reason,
                    onChanged: (text) => _send(DateFieldView.end, text),
                    onSubmitted: (_) => widget.onDone(),
                  ),
                ),
              ],
            ),
            Text(
              'Typing “mar 21”, “3/2021” or “now” works too.',
              style: RgTextStyles.hint.copyWith(color: RgColors.textTertiary),
            ),
            RgDatePicker(
              key: ValueKey(_field),
              value: picked,
              onChanged: _picked,
            ),
          ],
        ),
      ),
    );
  }
}
