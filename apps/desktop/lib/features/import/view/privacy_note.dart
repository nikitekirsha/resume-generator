import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// What the privacy lines call this computer: "this Mac" on macOS, "this computer" elsewhere.
String get thisComputer => defaultTargetPlatform == TargetPlatform.macOS
    ? tr('this Mac')
    : tr('this computer');

/// The line at the foot of the import screens: files are read on this computer.
class PrivacyNote extends StatelessWidget {
  /// The note.
  const PrivacyNote({super.key});

  @override
  Widget build(BuildContext context) {
    return Row(
      spacing: RgSpacing.x2,
      children: [
        const RgIcon(RgIcons.lock, tone: RgIconTone.tertiary),
        Expanded(
          child: Text(
            tr('Files are read on {computer}. Nothing is uploaded.', {
              'computer': thisComputer,
            }),
            style: RgTextStyles.small.copyWith(color: RgColors.textTertiary),
          ),
        ),
      ],
    );
  }
}
