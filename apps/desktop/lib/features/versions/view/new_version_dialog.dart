import 'package:flutter/widgets.dart';
import 'package:resume_generator/features/versions/controller/version_actions.dart';
import 'package:resume_generator/src/bridge/api/versions.dart';
import 'package:rg_ui/rg_ui.dart';

/// Asks how a new version starts and returns the request, or `null` when cancelled.
///
/// The first choice copies the version [openVersionId], which the editor shows now.
Future<NewVersionRequest?> showNewVersionDialog(
  BuildContext context, {
  required String openVersionId,
  required String openVersionName,
}) => showRgDialog<NewVersionRequest>(
  context,
  (_) => NewVersionDialog(
    openVersionId: openVersionId,
    openVersionName: openVersionName,
  ),
);

/// The "New version" dialog: a name, what the version starts from and an optional job post.
class NewVersionDialog extends StatefulWidget {
  /// Creates the dialog whose first choice is a copy of the version [openVersionId].
  const NewVersionDialog({
    required this.openVersionId,
    required this.openVersionName,
    super.key,
  });

  /// Width of the dialog.
  static const double width = 520;

  /// The version a new one can copy.
  final String openVersionId;

  /// Its name, for the first choice.
  final String openVersionName;

  @override
  State<NewVersionDialog> createState() => _NewVersionDialogState();
}

class _NewVersionDialogState extends State<NewVersionDialog> {
  static const double _jobHeight = 72;

  final TextEditingController _name = TextEditingController();
  final TextEditingController _job = TextEditingController();
  VersionStartView _start = VersionStartView.like;

  @override
  void initState() {
    super.initState();
    _name.addListener(() => setState(() {}));
  }

  @override
  void dispose() {
    _name.dispose();
    _job.dispose();
    super.dispose();
  }

  bool get _canCreate => _name.text.trim().isNotEmpty;

  void _create() {
    if (!_canCreate) return;
    Navigator.of(context).pop(
      NewVersionRequest(
        name: _name.text.trim(),
        start: _start,
        like: _start == VersionStartView.like ? widget.openVersionId : null,
        jobText: _job.text,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    return RgDialog(
      width: NewVersionDialog.width,
      title: tr('New version'),
      description: tr(
        'The same texts with a different set of entries and look. Nothing to retype.',
      ),
      actions: [
        RgButton(
          label: tr('Cancel'),
          kind: RgButtonKind.ghost,
          onPressed: () => Navigator.of(context).pop(),
        ),
        RgButton(
          label: tr('Create and choose content'),
          kind: RgButtonKind.primary,
          onPressed: _canCreate ? _create : null,
        ),
      ],
      child: SingleChildScrollView(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: RgSpacing.x4,
          children: [
            RgTextField(
              controller: _name,
              label: tr('Version name'),
              placeholder: tr('For example, Platform · Stripe'),
              autofocus: true,
              onSubmitted: (_) => _create(),
            ),
            Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: RgSpacing.x1,
              children: [
                Text(
                  tr('Start from'),
                  style: RgTextStyles.small.copyWith(
                    color: RgColors.textSecondary,
                  ),
                ),
                RgRadioGroup<VersionStartView>(
                  value: _start,
                  semanticLabel: tr('Start from'),
                  onChanged: (value) => setState(() => _start = value),
                  child: Column(
                    spacing: RgSpacing.x2,
                    children: [
                      RgRadioCard(
                        value: VersionStartView.like,
                        title: tr('Like "{name}"', {
                          'name': widget.openVersionName,
                        }),
                        hint: tr('The same entries and look'),
                      ),
                      RgRadioCard(
                        value: VersionStartView.everything,
                        title: tr('Everything'),
                        hint: tr(
                          "All entries ticked, untick what you don't need",
                        ),
                      ),
                      RgRadioCard(
                        value: VersionStartView.blank,
                        title: tr('A blank page'),
                        hint: tr('Nothing ticked, you pick'),
                      ),
                    ],
                  ),
                ),
              ],
            ),
            RgTextArea(
              controller: _job,
              label: tr('Job description (optional)'),
              placeholder: tr(
                'Paste the job post to see which keywords your resume lacks. It stays on this Mac.',
              ),
              height: _jobHeight,
            ),
          ],
        ),
      ),
    );
  }
}
