import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// What the privacy lines call this computer: "this Mac" on macOS, "this computer" elsewhere.
String get thisComputer => defaultTargetPlatform == TargetPlatform.macOS
    ? 'this Mac'
    : 'this computer';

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
            'Files are read on $thisComputer. Nothing is uploaded. Scanned PDFs '
            'without text can’t be read yet.',
            style: RgTextStyles.small.copyWith(color: RgColors.textTertiary),
          ),
        ),
      ],
    );
  }
}
