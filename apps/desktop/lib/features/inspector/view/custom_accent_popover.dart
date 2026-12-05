import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// Parses `#RRGGBB` (the `#` is optional, case does not matter) into its normalized upper-case
/// form, or returns `null` when [text] is not a six-digit hex color.
String? normalizeHexColor(String text) {
  final trimmed = text.trim();
  final digits = trimmed.startsWith('#') ? trimmed.substring(1) : trimmed;
  if (!RegExp(r'^[0-9a-fA-F]{6}$').hasMatch(digits)) return null;
  return '#${digits.toUpperCase()}';
}

/// The color of a normalized `#RRGGBB` text.
Color colorOfHex(String hex) =>
    Color(0xFF000000 | int.parse(hex.substring(1), radix: 16));

/// The normalized `#RRGGBB` text of [color]; its opacity is dropped.
String hexOfColor(Color color) =>
    '#${(color.toARGB32() & 0xFFFFFF).toRadixString(16).padLeft(6, '0').toUpperCase()}';

/// The popover behind the dashed "Custom..." swatch: a color area with a hue strip, the hex of
/// the color (which can also be typed or pasted) and a few hues to start from. Every color is
/// reported at once, so the page follows.
class CustomAccentPopover extends StatefulWidget {
  /// Creates the popover showing [current] (`#RRGGBB`, or `null` for none, when the picker
  /// starts from [start]) and reporting colors to [onChanged].
  const CustomAccentPopover({
    required this.current,
    required this.start,
    required this.onChanged,
    super.key,
  });

  /// Width of the popover content.
  static const double width = 232;

  /// Side of the square that shows the picked color next to its hex.
  static const double previewSize = 28;

  /// The hues offered, with names for assistive technology and tooltips.
  static List<RgSwatchOption<String>> get hues => [
    RgSwatchOption(
      value: '#C2410C',
      name: tr('Rust'),
      color: const Color(0xFFC2410C),
    ),
    RgSwatchOption(
      value: '#B45309',
      name: tr('Amber'),
      color: const Color(0xFFB45309),
    ),
    RgSwatchOption(
      value: '#4D7C0F',
      name: tr('Olive'),
      color: const Color(0xFF4D7C0F),
    ),
    RgSwatchOption(
      value: '#047857',
      name: tr('Green'),
      color: const Color(0xFF047857),
    ),
    RgSwatchOption(
      value: '#0E7490',
      name: tr('Cyan'),
      color: const Color(0xFF0E7490),
    ),
    RgSwatchOption(
      value: '#1D4ED8',
      name: tr('Royal'),
      color: const Color(0xFF1D4ED8),
    ),
    RgSwatchOption(
      value: '#6D28D9',
      name: tr('Purple'),
      color: const Color(0xFF6D28D9),
    ),
    RgSwatchOption(
      value: '#BE185D',
      name: tr('Raspberry'),
      color: const Color(0xFFBE185D),
    ),
  ];

  /// The accent now, if it is custom.
  final String? current;

  /// The color the picker shows while there is no custom accent: the accent in use.
  final Color start;

  /// Called with a normalized `#RRGGBB` color.
  final ValueChanged<String> onChanged;

  @override
  State<CustomAccentPopover> createState() => _CustomAccentPopoverState();
}

class _CustomAccentPopoverState extends State<CustomAccentPopover> {
  late Color _color = widget.current == null
      ? widget.start
      : colorOfHex(widget.current!);
  late final TextEditingController _hex = TextEditingController(
    text: hexOfColor(_color),
  );
  String? _error;

  @override
  void dispose() {
    _hex.dispose();
    super.dispose();
  }

  void _typed(String text) {
    final hex = normalizeHexColor(text);
    setState(() {
      _error = hex == null ? tr('Use a color like #2F6BDB') : null;
      if (hex != null) _color = colorOfHex(hex);
    });
    if (hex != null) widget.onChanged(hex);
  }

  void _picked(Color color) {
    final hex = hexOfColor(color);
    _hex.text = hex;
    setState(() {
      _color = color;
      _error = null;
    });
    widget.onChanged(hex);
  }

  @override
  Widget build(BuildContext context) {
    final current = widget.current;
    return SizedBox(
      width: CustomAccentPopover.width,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: RgSpacing.x3,
        children: [
          RgColorPicker(color: _color, onChanged: _picked, autofocus: true),
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: RgSpacing.x2,
            children: [
              DecoratedBox(
                decoration: BoxDecoration(
                  color: _color,
                  borderRadius: RgRadii.control,
                ),
                child: const SizedBox.square(
                  dimension: CustomAccentPopover.previewSize,
                ),
              ),
              Expanded(
                child: Semantics(
                  label: tr('Hex color'),
                  child: RgTextField(
                    controller: _hex,
                    placeholder: '#2F6BDB',
                    errorText: _error,
                    code: true,
                    onChanged: _typed,
                  ),
                ),
              ),
            ],
          ),
          RgSwatchPicker<String>(
            semanticLabel: tr('Hues'),
            options: CustomAccentPopover.hues,
            value: CustomAccentPopover.hues.any((hue) => hue.value == current)
                ? current
                : null,
            onChanged: (hex) => _picked(colorOfHex(hex)),
          ),
        ],
      ),
    );
  }
}
