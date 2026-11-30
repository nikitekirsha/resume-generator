import 'package:flutter/widgets.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:rg_ui/rg_ui.dart';

import '../../../core/language_names.dart';

/// The warning above the page in a language that lacks some texts.
class UntranslatedBanner extends StatelessWidget {
  /// Shows what [missing] says, [width] logical pixels wide like the page below it.
  const UntranslatedBanner({
    required this.missing,
    required this.width,
    super.key,
  });

  /// The texts the open language lacks.
  final UntranslatedView missing;

  /// The width of the page.
  final double width;

  /// Height from the design (`Banner / Warning`).
  static const double height = 40;

  @override
  Widget build(BuildContext context) {
    final count = missing.count;
    final texts = count == 1 ? 'text is' : 'texts are';
    final language = LanguageNames.of(missing.language);
    return Container(
      width: width,
      height: height,
      padding: const EdgeInsets.only(left: 14, right: RgSpacing.x3),
      decoration: BoxDecoration(
        color: RgColors.statusWarningBg,
        border: Border.all(color: RgColors.statusWarning),
        borderRadius: RgRadii.popover,
      ),
      child: Row(
        spacing: 10,
        children: [
          const RgIcon(RgIcons.alert, tone: RgIconTone.warning),
          Expanded(
            child: Text(
              '$count $texts not translated to $language',
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: RgTextStyles.body.copyWith(color: RgColors.textPrimary),
            ),
          ),
        ],
      ),
    );
  }
}
