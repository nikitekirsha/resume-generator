import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:rg_ui/rg_ui.dart';

import '../model/date_text.dart';

/// One end of the dates of an entry, edited where it is printed: the text of that end becomes a
/// field on the page ("Mar 2021", "Present") and the month grid of the design's date picker
/// opens below it. What is typed ("mar 21", "3/2021", "now") goes to the core on every key; text
/// that is not a date stays a draft ("Unsaved changes") and the reason shows under the field.
class DatesEditor extends ConsumerStatefulWidget {
  /// Edits the start of the dates of [entry], or with [end] the end.
  const DatesEditor({
    required this.entry,
    required this.end,
    required this.fontSize,
    required this.onClose,
    super.key,
  });

  /// The entry.
  final String entry;

  /// Whether the end is edited rather than the start.
  final bool end;

  /// Size of the text of the dates on screen, in logical pixels.
  final double fontSize;

  /// Closes the editor.
  final VoidCallback onClose;

  /// The least width of the field, in logical pixels, so that an empty end can be typed into.
  static const double minimumWidth = 64;

  /// Height of the strip under the field that holds the reason a text is not a date.
  static const double hintHeight = 16;

  static const Color _paper = Color(0xFFFFFFFF);
  static const Color _ink = Color(0xFF14141A);
  static const double _borderWidth = 1.5;
  static const double _radius = 3;

  @override
  ConsumerState<DatesEditor> createState() => _DatesEditorState();
}

class _DatesEditorState extends ConsumerState<DatesEditor> {
  final TextEditingController _text = TextEditingController();
  final FocusNode _focus = FocusNode(debugLabel: 'Dates input');
  final RgPopoverController _popover = RgPopoverController();
  late EntryDatesView _dates;

  CoreSession get _session =>
      ref.read(editorControllerProvider).requireValue.session;

  DateFieldView get _field =>
      widget.end ? DateFieldView.end : DateFieldView.start;

  @override
  void initState() {
    super.initState();
    _dates = _session.entryDates(widget.entry);
    _text.text = widget.end ? DateText.end(_dates) : DateText.start(_dates);
    _text.selection = TextSelection(
      baseOffset: 0,
      extentOffset: _text.text.length,
    );
    _popover.show();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) _focus.requestFocus();
    });
  }

  @override
  void dispose() {
    _text.dispose();
    _focus.dispose();
    _popover.dispose();
    super.dispose();
  }

  Future<void> _send(String text) async {
    await ref
        .read(editorControllerProvider.notifier)
        .edit(
          (session) => session.setDate(widget.entry, _field, text),
          viewsLater: true,
        );
    if (mounted) setState(() => _dates = _session.entryDates(widget.entry));
  }

  void _picked(RgDateValue? value) {
    final text = DateText.typed(value);
    _text.value = TextEditingValue(
      text: text,
      selection: TextSelection.collapsed(offset: text.length),
    );
    _send(text);
  }

  String? get _reason =>
      (widget.end ? _dates.endDraft : _dates.startDraft)?.reason;

  @override
  Widget build(BuildContext context) {
    final value = widget.end
        ? DateText.endValue(_dates)
        : DateText.startValue(_dates);
    final reason = _reason;
    return RgPopover(
      controller: _popover,
      padding: EdgeInsets.zero,
      onDismiss: widget.onClose,
      builder: (_) => RgDatePicker(value: value, onChanged: _picked),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Container(
            constraints: const BoxConstraints(
              minWidth: DatesEditor.minimumWidth,
            ),
            padding: const EdgeInsets.symmetric(horizontal: 2),
            decoration: BoxDecoration(
              color: DatesEditor._paper,
              border: Border.all(
                color: RgColors.borderFocus,
                width: DatesEditor._borderWidth,
              ),
              borderRadius: BorderRadius.circular(DatesEditor._radius),
            ),
            child: IntrinsicWidth(
              child: EditableText(
                controller: _text,
                focusNode: _focus,
                style: RgTextStyles.small.copyWith(
                  fontSize: widget.fontSize,
                  color: DatesEditor._ink,
                  height: 1.2,
                ),
                cursorColor: RgColors.borderFocus,
                backgroundCursorColor: RgColors.bgHover,
                selectionColor: RgColors.accentDefault.withValues(alpha: 0.35),
                onChanged: _send,
                onSubmitted: (_) => widget.onClose(),
                onTapOutside: (_) {},
              ),
            ),
          ),
          SizedBox(
            height: DatesEditor.hintHeight,
            child: reason == null
                ? null
                : Text(
                    reason,
                    maxLines: 1,
                    softWrap: false,
                    style: RgTextStyles.hint.copyWith(
                      color: RgColors.statusDanger,
                    ),
                  ),
          ),
        ],
      ),
    );
  }
}
