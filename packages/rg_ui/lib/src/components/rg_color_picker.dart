import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../i18n/rg_strings.dart';
import '../interaction/rg_focus_ring.dart';
import '../tokens/radii.dart';
import '../tokens/spacing.dart';

/// Picks a color by eye: an area of saturation (left to right) and brightness (bottom to top)
/// over a strip of hues.
///
/// Both parts follow a click or a drag and take keyboard focus. In the area, Left and Right
/// change the saturation and Up and Down the brightness; on the strip, Left and Right change the
/// hue. A step is 1 % (1° of hue); with Shift it is 10 %. Every change is reported at once.
class RgColorPicker extends StatefulWidget {
  /// Creates a picker showing [color] and reporting picked colors to [onChanged].
  const RgColorPicker({
    required this.color,
    required this.onChanged,
    this.autofocus = false,
    super.key,
  });

  /// Height of the saturation and brightness area.
  static const double areaHeight = 140;

  /// Height of the hue strip.
  static const double hueHeight = 12;

  /// Diameter of the handles.
  static const double handleSize = 14;

  /// Width of the white ring of a handle.
  static const double handleRing = 2;

  /// The colors around the hue circle, red to red, that the strip shows.
  static const List<Color> hueStops = [
    Color(0xFFFF0000),
    Color(0xFFFFFF00),
    Color(0xFF00FF00),
    Color(0xFF00FFFF),
    Color(0xFF0000FF),
    Color(0xFFFF00FF),
    Color(0xFFFF0000),
  ];

  /// The color shown.
  final Color color;

  /// Called with every color picked.
  final ValueChanged<Color> onChanged;

  /// Whether the area takes focus when first shown.
  final bool autofocus;

  @override
  State<RgColorPicker> createState() => _RgColorPickerState();
}

/// The ring and the shadow of a handle: white and black are part of what a picker shows, not
/// colors of the interface.
const Color _handleRingColor = Color(0xFFFFFFFF);
const Color _black = Color(0xFF000000);
const Color _clearBlack = Color(0x00000000);
const List<BoxShadow> _handleShadow = [
  BoxShadow(color: Color(0x66000000), offset: Offset(0, 1), blurRadius: 3),
];

class _RgColorPickerState extends State<RgColorPicker> {
  /// Kept as HSV so that the hue survives a pick of grey, where the color alone loses it.
  late HSVColor _hsv = HSVColor.fromColor(widget.color);

  @override
  void didUpdateWidget(RgColorPicker oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.color.toARGB32() != _hsv.toColor().toARGB32()) {
      _hsv = HSVColor.fromColor(widget.color);
    }
  }

  void _set(HSVColor next) {
    if (next == _hsv) return;
    setState(() => _hsv = next);
    widget.onChanged(next.toColor());
  }

  void _setArea(double saturation, double value) => _set(
    _hsv
        .withSaturation(saturation.clamp(0.0, 1.0))
        .withValue(value.clamp(0.0, 1.0)),
  );

  void _setHue(double hue) => _set(_hsv.withHue(hue.clamp(0.0, 360.0)));

  @override
  Widget build(BuildContext context) {
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: RgSpacing.x3,
      children: [
        _Area(hsv: _hsv, onChanged: _setArea, autofocus: widget.autofocus),
        _HueStrip(hsv: _hsv, onChanged: _setHue),
      ],
    );
  }
}

/// Saturation along the width and brightness up the height of the picked hue.
class _Area extends StatefulWidget {
  const _Area({
    required this.hsv,
    required this.onChanged,
    required this.autofocus,
  });

  final HSVColor hsv;
  final void Function(double saturation, double value) onChanged;
  final bool autofocus;

  @override
  State<_Area> createState() => _AreaState();
}

class _AreaState extends State<_Area> {
  bool _focused = false;

  void _nudge(double saturation, double value) => widget.onChanged(
    widget.hsv.saturation + saturation,
    widget.hsv.value + value,
  );

  void _pointAt(Offset point, Size size) =>
      widget.onChanged(point.dx / size.width, 1 - point.dy / size.height);

  @override
  Widget build(BuildContext context) {
    final hsv = widget.hsv;
    final hue = HSVColor.fromAHSV(1, hsv.hue, 1, 1).toColor();
    return Semantics(
      container: true,
      slider: true,
      label: tr('Saturation and brightness'),
      value: _areaValue(hsv.saturation, hsv.value),
      increasedValue: _areaValue(hsv.saturation, hsv.value + 0.01),
      decreasedValue: _areaValue(hsv.saturation, hsv.value - 0.01),
      onIncrease: () => _nudge(0, 0.01),
      onDecrease: () => _nudge(0, -0.01),
      child: _keys(
        decrease: (step) => _nudge(-step, 0),
        increase: (step) => _nudge(step, 0),
        down: (step) => _nudge(0, -step),
        up: (step) => _nudge(0, step),
        child: Focus(
          autofocus: widget.autofocus,
          onFocusChange: (value) => setState(() => _focused = value),
          child: MouseRegion(
            cursor: SystemMouseCursors.click,
            child: SizedBox(
              height: RgColorPicker.areaHeight,
              child: LayoutBuilder(
                builder: (context, constraints) {
                  final size = constraints.biggest;
                  return GestureDetector(
                    behavior: HitTestBehavior.opaque,
                    excludeFromSemantics: true,
                    onPanDown: (details) {
                      Focus.of(context).requestFocus();
                      _pointAt(details.localPosition, size);
                    },
                    onPanUpdate: (details) =>
                        _pointAt(details.localPosition, size),
                    child: Stack(
                      clipBehavior: Clip.none,
                      children: [
                        Positioned.fill(
                          child: DecoratedBox(
                            decoration: BoxDecoration(
                              borderRadius: RgRadii.control,
                              gradient: LinearGradient(
                                colors: [_handleRingColor, hue],
                              ),
                            ),
                          ),
                        ),
                        const Positioned.fill(
                          child: DecoratedBox(
                            decoration: BoxDecoration(
                              borderRadius: RgRadii.control,
                              gradient: LinearGradient(
                                begin: Alignment.topCenter,
                                end: Alignment.bottomCenter,
                                colors: [_clearBlack, _black],
                              ),
                            ),
                          ),
                        ),
                        _handle(
                          center: Offset(
                            hsv.saturation * size.width,
                            (1 - hsv.value) * size.height,
                          ),
                          color: hsv.toColor(),
                          focused: _focused,
                        ),
                      ],
                    ),
                  );
                },
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// The hues, red to red, with the picked one under the handle.
class _HueStrip extends StatefulWidget {
  const _HueStrip({required this.hsv, required this.onChanged});

  final HSVColor hsv;
  final ValueChanged<double> onChanged;

  @override
  State<_HueStrip> createState() => _HueStripState();
}

class _HueStripState extends State<_HueStrip> {
  bool _focused = false;

  void _nudge(double degrees) => widget.onChanged(widget.hsv.hue + degrees);

  @override
  Widget build(BuildContext context) {
    final hue = widget.hsv.hue;
    return Semantics(
      container: true,
      slider: true,
      label: tr('Hue'),
      value: _degrees(hue),
      increasedValue: _degrees(hue + 1),
      decreasedValue: _degrees(hue - 1),
      onIncrease: () => _nudge(1),
      onDecrease: () => _nudge(-1),
      child: _keys(
        decrease: (step) => _nudge(-step * 100),
        increase: (step) => _nudge(step * 100),
        child: Focus(
          onFocusChange: (value) => setState(() => _focused = value),
          child: MouseRegion(
            cursor: SystemMouseCursors.click,
            child: SizedBox(
              height: RgColorPicker.hueHeight,
              child: LayoutBuilder(
                builder: (context, constraints) {
                  final width = constraints.maxWidth;
                  void pointAt(Offset point) =>
                      widget.onChanged(point.dx / width * 360);
                  return GestureDetector(
                    behavior: HitTestBehavior.opaque,
                    excludeFromSemantics: true,
                    onPanDown: (details) {
                      Focus.of(context).requestFocus();
                      pointAt(details.localPosition);
                    },
                    onPanUpdate: (details) => pointAt(details.localPosition),
                    child: Stack(
                      clipBehavior: Clip.none,
                      children: [
                        const Positioned.fill(
                          child: DecoratedBox(
                            decoration: BoxDecoration(
                              borderRadius: BorderRadius.all(
                                Radius.circular(RgColorPicker.hueHeight / 2),
                              ),
                              gradient: LinearGradient(
                                colors: RgColorPicker.hueStops,
                              ),
                            ),
                          ),
                        ),
                        _handle(
                          center: Offset(
                            hue / 360 * width,
                            RgColorPicker.hueHeight / 2,
                          ),
                          color: HSVColor.fromAHSV(1, hue, 1, 1).toColor(),
                          focused: _focused,
                        ),
                      ],
                    ),
                  );
                },
              ),
            ),
          ),
        ),
      ),
    );
  }
}

String _percent(double fraction) =>
    '${(fraction.clamp(0.0, 1.0) * 100).round()}%';

String _areaValue(double saturation, double value) => tr(
  '{saturation} saturation, {brightness} brightness',
  {'saturation': _percent(saturation), 'brightness': _percent(value)},
);

String _degrees(double hue) => '${hue.clamp(0.0, 360.0).round()}°';

/// Arrow keys for one part of the picker; each callback gets a step of 1 %, or 10 % with Shift.
Widget _keys({
  required void Function(double step) decrease,
  required void Function(double step) increase,
  void Function(double step)? down,
  void Function(double step)? up,
  required Widget child,
}) {
  const small = 0.01;
  const large = 0.1;
  return CallbackShortcuts(
    bindings: {
      const SingleActivator(LogicalKeyboardKey.arrowLeft): () =>
          decrease(small),
      const SingleActivator(LogicalKeyboardKey.arrowRight): () =>
          increase(small),
      const SingleActivator(LogicalKeyboardKey.arrowLeft, shift: true): () =>
          decrease(large),
      const SingleActivator(LogicalKeyboardKey.arrowRight, shift: true): () =>
          increase(large),
      if (down != null) ...{
        const SingleActivator(LogicalKeyboardKey.arrowDown): () => down(small),
        const SingleActivator(LogicalKeyboardKey.arrowDown, shift: true): () =>
            down(large),
      },
      if (up != null) ...{
        const SingleActivator(LogicalKeyboardKey.arrowUp): () => up(small),
        const SingleActivator(LogicalKeyboardKey.arrowUp, shift: true): () =>
            up(large),
      },
    },
    child: child,
  );
}

/// A white ring filled with [color], centred on [center].
Widget _handle({
  required Offset center,
  required Color color,
  required bool focused,
}) {
  const size = RgColorPicker.handleSize;
  return Positioned(
    left: center.dx - size / 2,
    top: center.dy - size / 2,
    child: IgnorePointer(
      child: RgFocusRing(
        visible:
            focused &&
            FocusManager.instance.highlightMode ==
                FocusHighlightMode.traditional,
        radius: size / 2,
        child: DecoratedBox(
          decoration: BoxDecoration(
            shape: BoxShape.circle,
            color: color,
            border: Border.all(
              color: _handleRingColor,
              width: RgColorPicker.handleRing,
            ),
            boxShadow: _handleShadow,
          ),
          child: const SizedBox.square(dimension: size),
        ),
      ),
    ),
  );
}
