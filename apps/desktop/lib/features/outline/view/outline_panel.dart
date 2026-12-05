import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/editor/controller/scene_positions.dart';
import 'package:resume_generator/features/page_controls/controller/page_controls_controller.dart';
import 'package:resume_generator/features/page_controls/view/add_section_anchor.dart';
import 'package:resume_generator/features/versions/controller/version_flows.dart';
import 'package:resume_generator/src/bridge/api/views.dart';
import 'package:rg_ui/rg_ui.dart';

import 'section_icons.dart';
import 'version_row.dart';

/// The outline on the left: the header, the contacts and the sections of the open version with
/// an eye each, and the versions with their screening scores.
///
/// Clicking a section brings it into view on the canvas, the eye hides or shows it in the open
/// version, clicking a version opens it. While the outline is closed [OutlineRail] stands in.
class OutlinePanel extends ConsumerWidget {
  /// Creates the outline for [editor].
  const OutlinePanel({required this.editor, super.key});

  /// The open resume.
  final EditorState editor;

  /// Width from the design (`Sidebar`).
  static const double width = 232;

  static const Object _sectionsGroup = 'outline sections';
  static const Object _versionsGroup = 'outline versions';

  static const EdgeInsets _padding = EdgeInsets.fromLTRB(8, 14, 8, 12);

  /// Extra space above "Add section" and "New version", and above the divider between the
  /// outline and the versions (design: the `Gap` layers of the sidebar).
  static const double _addButtonGap = RgSpacing.x1;
  static const double _dividerGap = 6;
  static const EdgeInsets _versionsHeaderPadding = EdgeInsets.fromLTRB(
    RgSpacing.x2,
    10,
    RgSpacing.x2,
    RgSpacing.x1,
  );

  Widget _sectionRow(
    SectionRowView row, {
    required String? next,
    required bool selected,
    required EditorUiController ui,
    required EditorController controller,
  }) {
    RgOutlineRow rowOf() => RgOutlineRow(
      icon: iconOfSection(row.kind),
      label: row.label,
      meta: row.count?.toString(),
      selected: selected,
      hidden: row.hidden,
      reorderable: true,
      onPressed: () => ui.scrollTo(row.id),
      onToggleVisibility: () =>
          controller.setIncluded(row.id, included: row.hidden),
    );
    return RgReorderable<String>(
      group: _sectionsGroup,
      value: row.id,
      next: next,
      onReorder: controller.moveSectionBefore,
      feedback: rowOf(),
      child: rowOf(),
    );
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final outline = editor.outline;
    final selected = ref.watch(
      editorUiProvider.select((ui) => ui.selectedSection),
    );
    final ui = ref.read(editorUiProvider.notifier);
    final controller = ref.read(editorControllerProvider.notifier);
    return Container(
      width: width,
      decoration: const BoxDecoration(
        color: RgColors.bgSidebar,
        border: Border(right: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: SingleChildScrollView(
        padding: _padding,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 2,
          children: [
            const RgGroupHeader(label: 'OUTLINE'),
            RgOutlineRow(
              icon: RgIcons.user,
              label: 'Header',
              selected: selected == ScenePositions.headerId,
              onPressed: () => ui.scrollTo(ScenePositions.headerId),
              onToggleVisibility: null,
            ),
            RgOutlineRow(
              icon: RgIcons.mail,
              label: 'Contacts',
              meta: '${outline.contactsCount}',
              selected: selected == ScenePositions.contactsId,
              hidden: outline.contactsHidden,
              onPressed: () => _showContacts(ref),
              onToggleVisibility: () => controller.setIncluded(
                ScenePositions.contactsId,
                included: outline.contactsHidden,
              ),
            ),
            for (var i = 0; i < outline.sections.length; i++)
              _sectionRow(
                outline.sections[i],
                next: i + 1 < outline.sections.length
                    ? outline.sections[i + 1].id
                    : null,
                selected: selected == outline.sections[i].id,
                ui: ui,
                controller: controller,
              ),
            const SizedBox(height: _addButtonGap),
            Align(
              alignment: Alignment.centerLeft,
              child: AddSectionAnchor(
                builder: (context, open) => RgButton(
                  label: 'Add section',
                  icon: RgIcons.plus,
                  kind: RgButtonKind.ghost,
                  onPressed: open,
                ),
              ),
            ),
            const SizedBox(height: _dividerGap),
            const RgDivider(),
            const RgGroupHeader(
              label: 'VERSIONS',
              padding: _versionsHeaderPadding,
            ),
            for (var i = 0; i < outline.versions.length; i++)
              RgReorderable<String>(
                group: _versionsGroup,
                value: outline.versions[i].id,
                next: i + 1 < outline.versions.length
                    ? outline.versions[i + 1].id
                    : null,
                onReorder: controller.moveVersionBefore,
                feedback: RgOutlineRow(
                  icon: RgIcons.doc,
                  label: outline.versions[i].name,
                  meta: '${outline.versions[i].score}',
                  selected: outline.versions[i].open,
                  reorderable: true,
                  onPressed: () {},
                  onToggleVisibility: null,
                ),
                child: VersionRow(
                  version: outline.versions[i],
                  onMoveUp: i == 0
                      ? null
                      : () => controller.moveVersionBefore(
                          outline.versions[i].id,
                          outline.versions[i - 1].id,
                        ),
                  onMoveDown: i + 1 >= outline.versions.length
                      ? null
                      : () => controller.moveVersionBefore(
                          outline.versions[i].id,
                          i + 2 < outline.versions.length
                              ? outline.versions[i + 2].id
                              : null,
                        ),
                ),
              ),
            const SizedBox(height: _addButtonGap),
            Align(
              alignment: Alignment.centerLeft,
              child: RgButton(
                label: 'New version',
                icon: RgIcons.plus,
                kind: RgButtonKind.ghost,
                onPressed: () => VersionFlows.create(context, ref),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Brings the contact line into view; with no contact yet it opens the popover that adds one.
void _showContacts(WidgetRef ref) {
  ref.read(editorUiProvider.notifier).scrollTo(ScenePositions.contactsId);
  ref.read(pageControlsProvider.notifier).addFirstContactIfNone();
}

/// The closed outline: one icon per row, the section in view and the open version marked.
class OutlineRail extends ConsumerWidget {
  /// Creates the rail for [editor].
  const OutlineRail({required this.editor, super.key});

  /// The open resume.
  final EditorState editor;

  /// Width from the design (`Sidebar (collapsed)`).
  static const double width = 52;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final outline = editor.outline;
    final selected = ref.watch(
      editorUiProvider.select((ui) => ui.selectedSection),
    );
    final ui = ref.read(editorUiProvider.notifier);
    final controller = ref.read(editorControllerProvider.notifier);
    Widget button(
      RgIcons icon,
      String label,
      bool selected,
      VoidCallback? onPressed,
    ) => RgTooltip(
      message: label,
      child: RgIconButton(
        icon: icon,
        label: label,
        selected: selected,
        onPressed: onPressed,
      ),
    );
    return Container(
      width: width,
      padding: const EdgeInsets.symmetric(vertical: RgSpacing.x3),
      decoration: const BoxDecoration(
        color: RgColors.bgSidebar,
        border: Border(right: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: SingleChildScrollView(
        child: Column(
          spacing: RgSpacing.x1,
          children: [
            button(
              RgIcons.user,
              'Header',
              selected == ScenePositions.headerId,
              () => ui.scrollTo(ScenePositions.headerId),
            ),
            button(
              RgIcons.mail,
              'Contacts',
              selected == ScenePositions.contactsId,
              () => _showContacts(ref),
            ),
            for (final row in outline.sections)
              button(
                iconOfSection(row.kind),
                row.label,
                selected == row.id,
                () => ui.scrollTo(row.id),
              ),
            AddSectionAnchor(
              builder: (context, open) =>
                  button(RgIcons.plus, 'Add section', false, open),
            ),
            const SizedBox(width: 24, child: RgDivider()),
            for (final version in outline.versions)
              button(
                RgIcons.doc,
                version.name,
                version.open,
                () => controller.selectVersion(version.id),
              ),
            button(
              RgIcons.plus,
              'New version',
              false,
              () => VersionFlows.create(context, ref),
            ),
          ],
        ),
      ),
    );
  }
}
