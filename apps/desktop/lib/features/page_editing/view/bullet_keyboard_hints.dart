import 'package:flutter/widgets.dart';
import 'package:resume_generator/features/page_editing/model/page_editing_command.dart';
import 'package:rg_ui/rg_ui.dart';

/// The strip under the bullet being edited: what Return, Backspace, ⌥↑↓ and ⌘V do (design:
/// `Keyboard hints`). The keys follow the platform's names.
class BulletKeyboardHints extends StatelessWidget {
  /// Shows the hints of the bullet editor.
  const BulletKeyboardHints({super.key});

  /// Height of the strip.
  static const double height = 24;

  static const double _gap = 14;
  static const double _horizontalPadding = RgSpacing.x2;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      container: true,
      label: 'Keyboard hints for editing a bullet',
      child: Container(
        height: height,
        padding: const EdgeInsets.symmetric(horizontal: _horizontalPadding),
        decoration: BoxDecoration(
          color: RgColors.bgRaised,
          border: Border.all(color: RgColors.borderDefault),
          borderRadius: RgRadii.control,
          boxShadow: RgShadows.toolbar,
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: _gap,
          children: [
            for (final hint in PageEditingKeymap.bulletHints)
              Row(
                mainAxisSize: MainAxisSize.min,
                spacing: RgSpacing.x2,
                children: [
                  Row(
                    mainAxisSize: MainAxisSize.min,
                    spacing: RgSpacing.x1,
                    children: [for (final keys in hint.keys) RgShortcut(keys)],
                  ),
                  Text(
                    hint.label,
                    style: RgTextStyles.caption.copyWith(
                      color: RgColors.textSecondary,
                    ),
                  ),
                ],
              ),
          ],
        ),
      ),
    );
  }
}
