import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../i18n/rg_strings.dart';
import '../icons/rg_icons.dart';
import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';
import 'rg_button.dart';

/// A block of code or a command in the code face with a "Copy" button that puts the whole text
/// on the clipboard.
///
/// The text wraps; the button stays at the right and reads "Copied" for a moment after a press.
/// A one-line block is 50 px high.
class RgCodeBlock extends StatefulWidget {
  /// A block showing [text].
  const RgCodeBlock({
    required this.text,
    this.semanticLabel,
    this.copiedFor = const Duration(milliseconds: 1500),
    super.key,
  });

  /// The text, which may span lines.
  final String text;

  /// Names the block for assistive technology.
  final String? semanticLabel;

  /// How long the button reads "Copied".
  final Duration copiedFor;

  @override
  State<RgCodeBlock> createState() => _RgCodeBlockState();
}

class _RgCodeBlockState extends State<RgCodeBlock> {
  Timer? _reset;
  bool _copied = false;

  @override
  void dispose() {
    _reset?.cancel();
    super.dispose();
  }

  Future<void> _copy() async {
    await Clipboard.setData(ClipboardData(text: widget.text));
    if (!mounted) return;
    setState(() => _copied = true);
    _reset?.cancel();
    _reset = Timer(widget.copiedFor, () {
      if (mounted) setState(() => _copied = false);
    });
  }

  @override
  Widget build(BuildContext context) {
    return Semantics(
      container: true,
      label: widget.semanticLabel,
      child: Container(
        padding: const EdgeInsets.symmetric(
          horizontal: RgSpacing.x3,
          vertical: 10,
        ),
        decoration: BoxDecoration(
          color: RgColors.bgCanvas,
          border: Border.all(color: RgColors.borderSubtle),
          borderRadius: RgRadii.control,
        ),
        child: Row(
          spacing: 10,
          children: [
            Expanded(
              child: Text(
                widget.text,
                style: RgTextStyles.codeParagraph.copyWith(
                  color: RgColors.textPrimary,
                ),
              ),
            ),
            RgButton(
              label: _copied ? tr('Copied') : tr('Copy'),
              icon: _copied ? RgIcons.check : RgIcons.copy,
              onPressed: _copy,
            ),
          ],
        ),
      ),
    );
  }
}
