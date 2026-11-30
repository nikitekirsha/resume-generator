import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// Asks for the new name of a version and returns it, or `null` when cancelled or unchanged.
Future<String?> showVersionSettingsDialog(
  BuildContext context, {
  required String name,
}) => showRgDialog<String>(context, (_) => VersionSettingsDialog(name: name));

/// "Version settings": the name of a version.
class VersionSettingsDialog extends StatefulWidget {
  /// Creates the dialog for a version called [name].
  const VersionSettingsDialog({required this.name, super.key});

  /// Width of the small forms in the design.
  static const double width = 440;

  /// The current name.
  final String name;

  @override
  State<VersionSettingsDialog> createState() => _VersionSettingsDialogState();
}

class _VersionSettingsDialogState extends State<VersionSettingsDialog> {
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
      width: VersionSettingsDialog.width,
      title: 'Version settings',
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
        label: 'Version name',
        autofocus: true,
        onSubmitted: (_) => _save(),
      ),
    );
  }
}
