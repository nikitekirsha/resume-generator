import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// Asks for a new name in a dialog called [title] with a field called [label], and returns
/// it, or `null` when cancelled or unchanged.
Future<String?> showNameDialog(
  BuildContext context, {
  required String title,
  required String label,
  required String name,
}) => showRgDialog<String>(
  context,
  (_) => NameDialog(title: title, label: label, name: name),
);

/// A dialog with one field, the name of something: "Version settings", "Rename resume".
class NameDialog extends StatefulWidget {
  /// Creates the dialog for something called [name].
  const NameDialog({
    required this.title,
    required this.label,
    required this.name,
    super.key,
  });

  /// Width of the small forms in the design.
  static const double width = 440;

  /// The title of the dialog.
  final String title;

  /// The label of the field.
  final String label;

  /// The current name.
  final String name;

  @override
  State<NameDialog> createState() => _NameDialogState();
}

class _NameDialogState extends State<NameDialog> {
  late final TextEditingController _name = TextEditingController(
    text: widget.name,
  );

  @override
  void initState() {
    super.initState();
    _name.addListener(() => setState(() {}));
    _name.selection = TextSelection(
      baseOffset: 0,
      extentOffset: widget.name.length,
    );
  }

  @override
  void dispose() {
    _name.dispose();
    super.dispose();
  }

  bool get _canSave {
    final name = _name.text.trim();
    return name.isNotEmpty && name != widget.name;
  }

  void _save() {
    if (_canSave) Navigator.of(context).pop(_name.text.trim());
  }

  @override
  Widget build(BuildContext context) {
    return RgDialog(
      width: NameDialog.width,
      title: widget.title,
      actions: [
        RgButton(
          label: 'Cancel',
          kind: RgButtonKind.ghost,
          onPressed: () => Navigator.of(context).pop(),
        ),
        RgButton(
          label: 'Save',
          kind: RgButtonKind.primary,
          onPressed: _canSave ? _save : null,
        ),
      ],
      child: RgTextField(
        controller: _name,
        label: widget.label,
        autofocus: true,
        onSubmitted: (_) => _save(),
      ),
    );
  }
}
