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

/// The popover behind the dashed "Custom…" swatch: a hex field that checks what is typed and a
/// few hues to start from. Every valid color is reported at once, so the page follows.
class CustomAccentPopover extends StatefulWidget {
  /// Creates the popover showing [current] (`#RRGGBB`, or `null` for none) and reporting colors
  /// to [onChanged].
  const CustomAccentPopover({
    required this.current,
    required this.onChanged,
    super.key,
  });

  /// Width of the popover content.
  static const double width = 232;

  /// The hues offered, with names for assistive technology and tooltips.
  static const List<RgSwatchOption<String>> hues = [
    RgSwatchOption(value: '#C2410C', name: 'Rust', color: Color(0xFFC2410C)),
    RgSwatchOption(value: '#B45309', name: 'Amber', color: Color(0xFFB45309)),
    RgSwatchOption(value: '#4D7C0F', name: 'Olive', color: Color(0xFF4D7C0F)),
    RgSwatchOption(value: '#047857', name: 'Green', color: Color(0xFF047857)),
    RgSwatchOption(value: '#0E7490', name: 'Cyan', color: Color(0xFF0E7490)),
    RgSwatchOption(value: '#1D4ED8', name: 'Royal', color: Color(0xFF1D4ED8)),
    RgSwatchOption(value: '#6D28D9', name: 'Purple', color: Color(0xFF6D28D9)),
    RgSwatchOption(
      value: '#BE185D',
      name: 'Raspberry',
      color: Color(0xFFBE185D),
    ),
  ];

  /// The accent now, if it is custom.
  final String? current;

  /// Called with a normalized `#RRGGBB` color.
  final ValueChanged<String> onChanged;

  @override
  State<CustomAccentPopover> createState() => _CustomAccentPopoverState();
}

class _CustomAccentPopoverState extends State<CustomAccentPopover> {
  late final TextEditingController _hex = TextEditingController(
    text: widget.current ?? '',
  );
  String? _error;

  @override
  void dispose() {
    _hex.dispose();
    super.dispose();
  }

  void _typed(String text) {
    if (text.trim().isEmpty) {
      setState(() => _error = null);
      return;
    }
    final hex = normalizeHexColor(text);
    setState(() => _error = hex == null ? 'Use a color like #2F6BDB' : null);
    if (hex != null) widget.onChanged(hex);
  }

  void _pick(String hex) {
    _hex.text = hex;
    setState(() => _error = null);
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
          RgTextField(
            controller: _hex,
            label: 'Hex color',
            placeholder: '#2F6BDB',
            errorText: _error,
            autofocus: true,
            onChanged: _typed,
          ),
          RgSwatchPicker<String>(
            semanticLabel: 'Hues',
            options: CustomAccentPopover.hues,
            value: CustomAccentPopover.hues.any((hue) => hue.value == current)
                ? current
                : null,
            onChanged: _pick,
          ),
        ],
      ),
    );
  }
}
