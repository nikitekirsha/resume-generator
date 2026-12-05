import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/page_controls/controller/page_controls_controller.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:resume_generator/src/bridge/api/views.dart';
import 'package:rg_ui/rg_ui.dart';

/// The settings of a section: how items are shown, the label before the keywords of each
/// entry, hide in this version and delete.
class SectionSettingsPopover extends ConsumerStatefulWidget {
  /// Settings of [section].
  const SectionSettingsPopover({
    required this.section,
    required this.onClose,
    super.key,
  });

  /// The section.
  final String section;

  /// Closes the popover.
  final VoidCallback onClose;

  /// Width of the panel.
  static const double width = 268;

  @override
  ConsumerState<SectionSettingsPopover> createState() =>
      _SectionSettingsPopoverState();
}

class _SectionSettingsPopoverState
    extends ConsumerState<SectionSettingsPopover> {
  final TextEditingController _label = TextEditingController();
  late SectionInfoView? _info;

  CoreSession get _session =>
      ref.read(editorControllerProvider).requireValue.session;

  @override
  void initState() {
    super.initState();
    _info = _session.sectionInfo(widget.section);
    _label.text = _info?.keywordsLabel ?? '';
  }

  @override
  void dispose() {
    _label.dispose();
    super.dispose();
  }

  String get _title {
    final kind = _info?.kind;
    final name = kind == null
        ? tr('Section')
        : switch (kind) {
            SectionKindView.summary => tr('Summary'),
            SectionKindView.experience => tr('Experience'),
            SectionKindView.education => tr('Education'),
            SectionKindView.skills => tr('Skills'),
            SectionKindView.languages => tr('Languages'),
            SectionKindView.projects => tr('Projects'),
            SectionKindView.certifications => tr('Certifications'),
            SectionKindView.publications => tr('Publications'),
            SectionKindView.volunteering => tr('Volunteering'),
            SectionKindView.awards => tr('Awards'),
            SectionKindView.textBlock => tr('Text block'),
            SectionKindView.itemList => tr('List'),
          };
    return tr('{name} settings', {'name': name});
  }

  Future<void> _setInRow(bool inRow) async {
    await ref
        .read(editorControllerProvider.notifier)
        .edit((session) => session.setItemsInRow(widget.section, inRow: inRow));
    if (mounted) setState(() => _info = _session.sectionInfo(widget.section));
  }

  void _setLabel(String text) => ref
      .read(editorControllerProvider.notifier)
      .edit(
        (session) => session.setText(
          '${widget.section}.keywords_label',
          text,
          own: false,
        ),
        viewsLater: true,
      );

  @override
  Widget build(BuildContext context) {
    final info = _info;
    final controls = ref.read(pageControlsProvider.notifier);
    final showsItems =
        info != null &&
        (info.body == BodyKindView.skillGroups ||
            info.body == BodyKindView.items);
    final hasKeywords =
        info != null &&
        (info.body == BodyKindView.entries ||
            info.body == BodyKindView.skillGroups);
    return SizedBox(
      width: SectionSettingsPopover.width,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: RgSpacing.x3,
        children: [
          Text(
            _title,
            style: RgTextStyles.bodyStrong.copyWith(
              color: RgColors.textPrimary,
            ),
          ),
          if (showsItems)
            Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: RgSpacing.x1,
              children: [
                Text(
                  tr('Show the items'),
                  style: RgTextStyles.small.copyWith(
                    color: RgColors.textSecondary,
                  ),
                ),
                RgSegmentedControl<bool>(
                  semanticLabel: tr('Show the items'),
                  value: info.itemsInRow,
                  onChanged: _setInRow,
                  segments: [
                    RgSegment(value: true, label: tr('In a row')),
                    RgSegment(value: false, label: tr('As bullets')),
                  ],
                ),
              ],
            ),
          if (hasKeywords)
            RgTextField(
              controller: _label,
              label: tr('Label before keywords'),
              placeholder: tr('Tools'),
              hint: tr('Printed before the keywords of each entry'),
              onChanged: _setLabel,
            ),
          const RgDivider(),
          RgMenuItem(
            label: tr('Hide in "{version}"', {'version': controls.versionName}),
            icon: RgIcons.eyeOff,
            onPressed: () {
              final block = controls.blockOf(widget.section);
              if (block != null) controls.hide(block);
              widget.onClose();
            },
          ),
          Builder(
            builder: (context) => RgMenuItem(
              label: tr('Delete this section...'),
              icon: RgIcons.trash,
              kind: RgMenuItemKind.danger,
              onPressed: () {
                final block = controls.blockOf(widget.section);
                if (block != null) controls.confirmDelete(context, block);
                widget.onClose();
              },
            ),
          ),
        ],
      ),
    );
  }
}
