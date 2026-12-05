import 'package:flutter/widgets.dart';
import 'package:resume_generator/src/bridge/api/views.dart';
import 'package:rg_ui/rg_ui.dart';

/// The sections that can be added, in the order of the menu.
List<AddableSection> get addableSections => [
  AddableSection(tr('Projects'), SectionKindView.projects, RgIcons.briefcase),
  AddableSection(
    tr('Certifications'),
    SectionKindView.certifications,
    RgIcons.doc,
  ),
  AddableSection(
    tr('Publications and talks'),
    SectionKindView.publications,
    RgIcons.doc,
  ),
  AddableSection(tr('Volunteering'), SectionKindView.volunteering, RgIcons.doc),
  AddableSection(tr('Awards'), SectionKindView.awards, RgIcons.doc),
  AddableSection(tr('Text block'), SectionKindView.textBlock, RgIcons.pencil),
  AddableSection(
    tr('List of items'),
    SectionKindView.itemList,
    RgIcons.bullets,
  ),
];

/// A kind of section the menu offers.
class AddableSection {
  /// Offers [kind] under [label].
  const AddableSection(this.label, this.kind, this.icon);

  /// The name in the menu.
  final String label;

  /// The kind.
  final SectionKindView kind;

  /// Its icon.
  final RgIcons icon;
}

/// "Add section": a search row and the kinds of section; the new section goes into the open
/// version only.
class AddSectionMenu extends StatefulWidget {
  /// A menu that calls [onPick] with the chosen kind and [onClose] on Escape.
  const AddSectionMenu({
    required this.onPick,
    required this.onClose,
    super.key,
  });

  /// A kind was chosen.
  final ValueChanged<SectionKindView> onPick;

  /// The menu asks to close.
  final VoidCallback onClose;

  /// Width of the menu.
  static const double width = 260;

  @override
  State<AddSectionMenu> createState() => _AddSectionMenuState();
}

class _AddSectionMenuState extends State<AddSectionMenu> {
  final TextEditingController _query = TextEditingController();

  @override
  void dispose() {
    _query.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final query = _query.text.trim().toLowerCase();
    final shown = [
      for (final section in addableSections)
        if (section.label.toLowerCase().contains(query)) section,
    ];
    return RgMenu(
      width: AddSectionMenu.width,
      autofocus: false,
      onClose: widget.onClose,
      children: [
        RgSearchField(
          controller: _query,
          placeholder: tr('Find a section'),
          autofocus: true,
          onChanged: (_) => setState(() {}),
          onSubmitted: (_) {
            if (shown.isNotEmpty) widget.onPick(shown.first.kind);
          },
        ),
        for (final section in shown)
          RgMenuItem(
            label: section.label,
            icon: section.icon,
            onPressed: () => widget.onPick(section.kind),
          ),
      ],
    );
  }
}
