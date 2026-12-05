import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/import/controller/import_controller.dart';
import 'package:rg_ui/rg_ui.dart';

import 'import_drop_screen.dart';

/// The steps to get the copy of LinkedIn data, with the zone to drop its ZIP on.
class ImportLinkedInScreen extends ConsumerWidget {
  /// The LinkedIn data screen.
  const ImportLinkedInScreen({super.key});

  static const double _padding = 32;
  static const double _stepGap = 18;
  static const double _numberSize = 24;

  static const List<String> _steps = [
    'On linkedin.com open Settings & Privacy, then Data privacy, then "Get a copy of your data".',
    'Choose "Want something in particular?" and tick Profile, Positions, Education and Skills. Request the archive.',
    'LinkedIn emails a link within minutes. Download the ZIP and drop it on the right.',
  ];

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final flow = ref.read(importFlowProvider.notifier);
    return Padding(
      padding: const EdgeInsets.all(_padding),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: _padding,
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: _stepGap,
              children: [
                Text(
                  'Import from LinkedIn',
                  style: RgTextStyles.heading.copyWith(
                    color: RgColors.textPrimary,
                  ),
                ),
                Text(
                  'LinkedIn does not allow other apps to read your profile, so use '
                  'the copy of your data it can give you. No sign-in, nothing is '
                  'uploaded.',
                  style: RgTextStyles.bodyLargeParagraph.copyWith(
                    color: RgColors.textSecondary,
                  ),
                ),
                for (var i = 0; i < _steps.length; i++)
                  Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: RgSpacing.x3,
                    children: [
                      Container(
                        width: _numberSize,
                        height: _numberSize,
                        alignment: Alignment.center,
                        decoration: const BoxDecoration(
                          color: RgColors.bgSelected,
                          shape: BoxShape.circle,
                        ),
                        child: Text(
                          '${i + 1}',
                          style: RgTextStyles.captionStrong.copyWith(
                            color: RgColors.textAccent,
                          ),
                        ),
                      ),
                      Expanded(
                        child: Text(
                          _steps[i],
                          style: RgTextStyles.bodyLargeParagraph.copyWith(
                            color: RgColors.textPrimary,
                          ),
                        ),
                      ),
                    ],
                  ),
              ],
            ),
          ),
          Expanded(
            child: RgDropZone(
              radius: RgRadii.dialogValue + 2,
              child: DropZoneContent(
                title: 'Drop the ZIP here',
                hint: 'Basic_LinkedInDataExport_....zip',
                hintStyle: RgTextStyles.code,
                iconSize: 16,
                titleStyle: RgTextStyles.dialogTitle,
                actions: [
                  RgButton(
                    label: 'Choose a file...',
                    icon: RgIcons.folder,
                    onPressed: flow.chooseFile,
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
