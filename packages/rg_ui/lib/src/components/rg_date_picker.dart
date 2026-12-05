import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../i18n/rg_strings.dart';
import '../icons/rg_icons.dart';
import '../interaction/rg_pressable.dart';
import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';
import 'rg_button.dart';
import 'rg_checkbox.dart';
import 'rg_date_value.dart';
import 'rg_divider.dart';
import 'rg_icon_button.dart';

/// The content of the date popover: a year with previous and next buttons, a
/// grid of twelve months, and a footer with "Year only" and "Ongoing".
///
/// The picker edits an [RgDateValue]. Choosing a month reports a date in the
/// shown year; with "Year only" ticked the months are off and the shown year
/// is the value, so paging the year reports it. "Ongoing" reports
/// [RgDateValue.ongoing], and pressing it again reports null. Paging the year
/// alone does not change the value.
///
/// In the month grid the arrow keys move focus (Left and Right by one month,
/// Up and Down by a row, without wrapping) and Return or Space picks the
/// focused month. Tab reaches the selected month, or January.
///
/// The widget draws only the content, 268 px wide with 12 px padding, so a
/// popover can host it with its own surface.
class RgDatePicker extends StatefulWidget {
  /// Creates a picker showing [value].
  const RgDatePicker({
    required this.value,
    required this.onChanged,
    this.initialYear,
    super.key,
  });

  /// Width of the picker including its padding. A popover with a 1 px border
  /// around it is 270 px wide.
  static const double width = 268;

  /// Height of a month cell.
  static const double monthHeight = 30;

  /// Number of month columns.
  static const int columns = 3;

  static const double _padding = RgSpacing.x3;
  static const double _sectionGap = 10;
  static const double _monthGap = RgSpacing.x1;

  /// The date being edited, or null when none is set.
  final RgDateValue? value;

  /// Called when the user picks a date; null means the date was cleared.
  final ValueChanged<RgDateValue?> onChanged;

  /// The year shown first when [value] has none; the current year by
  /// default.
  final int? initialYear;

  @override
  State<RgDatePicker> createState() => _RgDatePickerState();
}

/// The months' names, looked up when shown.
List<String> get _monthNames => [
  tr('January'),
  tr('February'),
  tr('March'),
  tr('April'),
  tr('May'),
  tr('June'),
  tr('July'),
  tr('August'),
  tr('September'),
  tr('October'),
  tr('November'),
  tr('December'),
];

/// The months' short names on the grid. "May " keeps its space to differ from the full name,
/// which is the same word in English; it is trimmed when shown.
List<String> get _shortMonthNames => [
  tr('Jan'),
  tr('Feb'),
  tr('Mar'),
  tr('Apr'),
  tr('May '),
  tr('Jun'),
  tr('Jul'),
  tr('Aug'),
  tr('Sep'),
  tr('Oct'),
  tr('Nov'),
  tr('Dec'),
];

class _RgDatePickerState extends State<RgDatePicker> {
  late int _shownYear;
  late bool _yearOnly;
  final List<FocusNode> _monthNodes = [
    for (var month = 1; month <= 12; month++)
      FocusNode(debugLabel: 'RgDatePicker month $month'),
  ];

  @override
  void initState() {
    super.initState();
    _shownYear =
        widget.value?.year ?? widget.initialYear ?? DateTime.now().year;
    _yearOnly = widget.value?.yearOnly ?? false;
  }

  @override
  void didUpdateWidget(RgDatePicker oldWidget) {
    super.didUpdateWidget(oldWidget);
    final value = widget.value;
    if (value != oldWidget.value) {
      if (value?.year != null) _shownYear = value!.year!;
      if (value != null && !value.ongoing) _yearOnly = value.yearOnly;
    }
  }

  @override
  void dispose() {
    for (final node in _monthNodes) {
      node.dispose();
    }
    super.dispose();
  }

  void _pageYear(int delta) {
    setState(() => _shownYear += delta);
    if (_yearOnly && widget.value?.ongoing != true) {
      widget.onChanged(RgDateValue(year: _shownYear));
    }
  }

  void _pickMonth(int month) =>
      widget.onChanged(RgDateValue(year: _shownYear, month: month));

  void _toggleYearOnly() {
    final next = !_yearOnly;
    setState(() => _yearOnly = next);
    if (next) widget.onChanged(RgDateValue(year: _shownYear));
  }

  void _toggleOngoing() {
    widget.onChanged(
      widget.value?.ongoing == true ? null : const RgDateValue.ongoing(),
    );
  }

  /// Moves focus by [dx] columns and [dy] rows from the focused month.
  void _moveFocus(int dx, int dy) {
    final from = _monthNodes.indexWhere((node) => node.hasFocus);
    if (from < 0) return;
    final column = from % RgDatePicker.columns + dx;
    final row = from ~/ RgDatePicker.columns + dy;
    const rows = 12 ~/ RgDatePicker.columns;
    if (column < 0 || column >= RgDatePicker.columns) return;
    if (row < 0 || row >= rows) return;
    _monthNodes[row * RgDatePicker.columns + column].requestFocus();
  }

  Widget _month(int index) {
    final value = widget.value;
    final month = index + 1;
    final selected =
        value != null &&
        !value.ongoing &&
        !_yearOnly &&
        value.year == _shownYear &&
        value.month == month;
    final enabled = !_yearOnly && value?.ongoing != true;
    final tabStop = value?.year == _shownYear && value?.month != null
        ? value!.month == month
        : index == 0;
    final node = _monthNodes[index]..skipTraversal = !tabStop;
    return RgPressable(
      focusNode: node,
      onPressed: enabled ? () => _pickMonth(month) : null,
      selected: selected,
      semanticLabel: '${_monthNames[index]} $_shownYear',
      mouseCursor: SystemMouseCursors.click,
      builder: (context, interaction) {
        final Color color;
        if (!interaction.enabled) {
          color = RgColors.textDisabled;
        } else if (selected) {
          color = RgColors.textOnAccent;
        } else if (interaction.hovered || interaction.pressed) {
          color = RgColors.textPrimary;
        } else {
          color = RgColors.textSecondary;
        }
        return Container(
          height: RgDatePicker.monthHeight,
          alignment: Alignment.center,
          decoration: BoxDecoration(
            color: selected
                ? RgColors.accentDefault
                : interaction.hovered && interaction.enabled
                ? RgColors.bgHover
                : null,
            borderRadius: RgRadii.control,
            border: interaction.focusVisible
                ? Border.all(color: RgColors.borderFocus)
                : null,
          ),
          child: ExcludeSemantics(
            child: Text(
              _shortMonthNames[index].trim(),
              style: (selected ? RgTextStyles.bodyStrong : RgTextStyles.body)
                  .copyWith(color: color),
            ),
          ),
        );
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    final ongoing = widget.value?.ongoing == true;
    return SizedBox(
      width: RgDatePicker.width,
      child: Padding(
        padding: const EdgeInsets.all(RgDatePicker._padding),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: RgDatePicker._sectionGap,
          children: [
            Row(
              spacing: RgSpacing.x1,
              children: [
                RgIconButton(
                  icon: RgIcons.back,
                  label: tr('Previous year'),
                  onPressed: () => _pageYear(-1),
                ),
                Expanded(
                  child: Semantics(
                    header: true,
                    child: Text(
                      '$_shownYear',
                      textAlign: TextAlign.center,
                      style: RgTextStyles.cardTitle.copyWith(
                        color: RgColors.textPrimary,
                      ),
                    ),
                  ),
                ),
                RgIconButton(
                  icon: RgIcons.chevronRight,
                  label: tr('Next year'),
                  onPressed: () => _pageYear(1),
                ),
              ],
            ),
            CallbackShortcuts(
              bindings: {
                const SingleActivator(LogicalKeyboardKey.arrowLeft): () =>
                    _moveFocus(-1, 0),
                const SingleActivator(LogicalKeyboardKey.arrowRight): () =>
                    _moveFocus(1, 0),
                const SingleActivator(LogicalKeyboardKey.arrowUp): () =>
                    _moveFocus(0, -1),
                const SingleActivator(LogicalKeyboardKey.arrowDown): () =>
                    _moveFocus(0, 1),
              },
              child: Column(
                spacing: RgDatePicker._monthGap,
                children: [
                  for (var row = 0; row < 12 ~/ RgDatePicker.columns; row++)
                    Row(
                      spacing: RgDatePicker._monthGap,
                      children: [
                        for (
                          var column = 0;
                          column < RgDatePicker.columns;
                          column++
                        )
                          Expanded(
                            child: _month(row * RgDatePicker.columns + column),
                          ),
                      ],
                    ),
                ],
              ),
            ),
            Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: RgSpacing.x2,
              children: [
                const RgDivider(),
                Row(
                  spacing: RgSpacing.x2 + 2,
                  children: [
                    RgCheckbox(
                      value: _yearOnly && !ongoing,
                      onChanged: ongoing ? null : (_) => _toggleYearOnly(),
                    ),
                    Expanded(
                      child: GestureDetector(
                        behavior: HitTestBehavior.opaque,
                        onTap: ongoing ? null : _toggleYearOnly,
                        child: Text(
                          tr('Year only'),
                          style: RgTextStyles.body.copyWith(
                            color: ongoing
                                ? RgColors.textDisabled
                                : RgColors.textPrimary,
                          ),
                        ),
                      ),
                    ),
                    RgButton(
                      label: tr('Ongoing'),
                      kind: ongoing
                          ? RgButtonKind.primary
                          : RgButtonKind.secondary,
                      onPressed: _toggleOngoing,
                    ),
                  ],
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
