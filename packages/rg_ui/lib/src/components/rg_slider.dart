import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../interaction/rg_focus_ring.dart';
import '../tokens/colors.g.dart';
import '../tokens/text_styles.dart';

/// A horizontal slider for a number between [min] and [max], with an optional
/// label and value text above the track ("Section gap" and "14 pt").
///
/// The value moves in steps of [step] (a hundredth of the range when null).
/// Left, Down, Right and Up change it by one step; Page Down and Page Up by
/// ten steps; Home and End jump to the ends. A click or drag on the track
/// sets the value. The slider is disabled when [onChanged] is null.
///
/// [valueFormatter] turns a value into the text shown above the track at the
/// end ("14 pt") and read by assistive technology; without it no value text
/// is shown.
class RgSlider extends StatefulWidget {
  /// Creates a slider showing [value].
  const RgSlider({
    required this.value,
    required this.onChanged,
    this.min = 0,
    this.max = 1,
    this.step,
    this.label,
    this.valueFormatter,
    this.focusNode,
    this.autofocus = false,
    super.key,
  }) : assert(max > min, 'max must be greater than min');

  /// Height of the track area, which is also the diameter of the thumb.
  static const double thumbSize = 14;

  /// Thickness of the track line.
  static const double trackThickness = 3;

  /// Space between the label row and the track.
  static const double headGap = 6;

  /// Number of steps Page Up and Page Down move.
  static const int pageSteps = 10;

  /// The current value, from [min] to [max].
  final double value;

  /// Called with the new value as the user changes it; null disables the
  /// slider.
  final ValueChanged<double>? onChanged;

  /// The smallest value.
  final double min;

  /// The largest value.
  final double max;

  /// The distance between allowed values; the value is rounded to a multiple
  /// of it from [min].
  final double? step;

  /// A label above the track, at the start.
  final String? label;

  /// Formats a value as text, such as `(v) => '${v.round()} pt'`. The text
  /// of the current value is shown above the track at the end, in the
  /// monospaced style.
  final String Function(double value)? valueFormatter;

  /// The focus node of the slider; one is created when null.
  final FocusNode? focusNode;

  /// Whether the slider takes focus when first shown.
  final bool autofocus;

  @override
  State<RgSlider> createState() => _RgSliderState();
}

class _RgSliderState extends State<RgSlider> {
  FocusNode? _ownedFocusNode;
  bool _focused = false;

  FocusNode get _focusNode =>
      widget.focusNode ?? (_ownedFocusNode ??= FocusNode());

  bool get _enabled => widget.onChanged != null;

  double get _step => widget.step ?? (widget.max - widget.min) / 100;

  double get _fraction =>
      ((widget.value - widget.min) / (widget.max - widget.min)).clamp(0.0, 1.0);

  @override
  void dispose() {
    _ownedFocusNode?.dispose();
    super.dispose();
  }

  double _snap(double raw) {
    final snapped = widget.min + ((raw - widget.min) / _step).round() * _step;
    return snapped.clamp(widget.min, widget.max);
  }

  double _next(int steps) => _snap(widget.value + steps * _step);

  void _set(double raw) {
    final onChanged = widget.onChanged;
    if (onChanged == null) return;
    final next = _snap(raw);
    if (next != widget.value) onChanged(next);
  }

  void _nudge(int steps) => _set(widget.value + steps * _step);

  void _setFromPosition(double dx, double width) {
    final travel = width - RgSlider.thumbSize;
    final fraction = ((dx - RgSlider.thumbSize / 2) / travel).clamp(0.0, 1.0);
    _set(widget.min + fraction * (widget.max - widget.min));
  }

  Widget _track() {
    return LayoutBuilder(
      builder: (context, constraints) {
        final width = constraints.maxWidth;
        final left = _fraction * (width - RgSlider.thumbSize);
        final filledColor = _enabled
            ? RgColors.accentDefault
            : RgColors.bgHover;
        return GestureDetector(
          behavior: HitTestBehavior.opaque,
          excludeFromSemantics: true,
          onTapDown: _enabled
              ? (details) {
                  _focusNode.requestFocus();
                  _setFromPosition(details.localPosition.dx, width);
                }
              : null,
          onHorizontalDragUpdate: _enabled
              ? (details) => _setFromPosition(details.localPosition.dx, width)
              : null,
          child: SizedBox(
            height: RgSlider.thumbSize,
            child: Stack(
              clipBehavior: Clip.none,
              children: [
                const Positioned(
                  left: 0,
                  right: 0,
                  top: (RgSlider.thumbSize - RgSlider.trackThickness) / 2,
                  height: RgSlider.trackThickness,
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      color: RgColors.borderDefault,
                      borderRadius: _trackRadius,
                    ),
                  ),
                ),
                Positioned(
                  left: 0,
                  width: left + RgSlider.thumbSize / 2,
                  top: (RgSlider.thumbSize - RgSlider.trackThickness) / 2,
                  height: RgSlider.trackThickness,
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      color: filledColor,
                      borderRadius: _trackRadius,
                    ),
                  ),
                ),
                Positioned(
                  left: left,
                  top: 0,
                  child: RgFocusRing(
                    visible:
                        _focused &&
                        FocusManager.instance.highlightMode ==
                            FocusHighlightMode.traditional,
                    radius: RgSlider.thumbSize / 2,
                    child: DecoratedBox(
                      decoration: BoxDecoration(
                        shape: BoxShape.circle,
                        color: _enabled
                            ? RgColors.textPrimary
                            : RgColors.textDisabled,
                      ),
                      child: const SizedBox.square(
                        dimension: RgSlider.thumbSize,
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),
        );
      },
    );
  }

  static const BorderRadius _trackRadius = BorderRadius.all(Radius.circular(2));

  @override
  Widget build(BuildContext context) {
    final format = widget.valueFormatter;
    final hasHead = widget.label != null || format != null;
    final enabledColor = _enabled
        ? RgColors.textSecondary
        : RgColors.textDisabled;
    return Semantics(
      container: true,
      slider: true,
      enabled: _enabled,
      label: widget.label,
      value: format?.call(widget.value) ?? widget.value.toString(),
      increasedValue: format?.call(_next(1)) ?? _next(1).toString(),
      decreasedValue: format?.call(_next(-1)) ?? _next(-1).toString(),
      onIncrease: _enabled ? () => _nudge(1) : null,
      onDecrease: _enabled ? () => _nudge(-1) : null,
      child: CallbackShortcuts(
        bindings: {
          const SingleActivator(LogicalKeyboardKey.arrowLeft): () => _nudge(-1),
          const SingleActivator(LogicalKeyboardKey.arrowDown): () => _nudge(-1),
          const SingleActivator(LogicalKeyboardKey.arrowRight): () => _nudge(1),
          const SingleActivator(LogicalKeyboardKey.arrowUp): () => _nudge(1),
          const SingleActivator(LogicalKeyboardKey.pageDown): () =>
              _nudge(-RgSlider.pageSteps),
          const SingleActivator(LogicalKeyboardKey.pageUp): () =>
              _nudge(RgSlider.pageSteps),
          const SingleActivator(LogicalKeyboardKey.home): () =>
              _set(widget.min),
          const SingleActivator(LogicalKeyboardKey.end): () => _set(widget.max),
        },
        child: Focus(
          focusNode: _focusNode,
          autofocus: widget.autofocus,
          canRequestFocus: _enabled,
          onFocusChange: (value) => setState(() => _focused = value),
          child: MouseRegion(
            cursor: _enabled
                ? SystemMouseCursors.click
                : SystemMouseCursors.basic,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: RgSlider.headGap,
              children: [
                if (hasHead)
                  ExcludeSemantics(
                    child: Row(
                      children: [
                        Expanded(
                          child: widget.label == null
                              ? const SizedBox.shrink()
                              : Text(
                                  widget.label!,
                                  style: RgTextStyles.small.copyWith(
                                    color: enabledColor,
                                  ),
                                ),
                        ),
                        if (format != null)
                          Text(
                            format(widget.value),
                            style: RgTextStyles.codeSmall.copyWith(
                              color: _enabled
                                  ? RgColors.textPrimary
                                  : RgColors.textDisabled,
                            ),
                          ),
                      ],
                    ),
                  ),
                _track(),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
