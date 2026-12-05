import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/app/display_path.dart';
import 'package:resume_generator/features/settings/controller/export_folder.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/features/settings/controller/settings_pickers.dart';
import 'package:resume_generator/features/settings/model/settings_edit.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:rg_ui/rg_ui.dart';

import 'settings_pane_scaffold.dart';

/// Width of the file name field.
const double fileNameFieldWidth = 260;

/// The Import & export pane: how PDFs are named and written, and what importing keeps.
class ImportExportPane extends ConsumerWidget {
  /// Creates the pane.
  const ImportExportPane({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final settings = ref.watch(currentSettingsProvider);
    final controller = ref.read(settingsProvider.notifier);
    final export = settings.export_;

    void changeExport(ExportSettingsView Function(ExportSettingsView) edit) =>
        controller.change((all) => all.copyWith(export: edit(all.export_)));

    Future<void> choosePdfFolder() async {
      final folder = await ref
          .read(settingsPickerProvider)
          .chooseFolder(initialFolder: ref.read(pdfFolderProvider));
      if (folder != null) changeExport((e) => e.copyWith(pdfFolder: folder));
    }

    return SettingsPaneScaffold(
      title: tr('Import & export'),
      hint: tr('How resumes come in and how PDFs go out.'),
      padding: SettingsPaneScaffold.hintedPadding,
      gap: 16,
      children: [
        RgSettingsCard(
          title: tr('Export defaults'),
          children: [
            RgSettingsRow(
              title: tr('File name'),
              hint: tr(
                '{name}, {version}, {language} and {date} are filled in.',
              ),
              trailing: SizedBox(
                width: fileNameFieldWidth,
                child: _FileNameField(
                  value: export.fileNameTemplate,
                  onChanged: (text) =>
                      changeExport((e) => e.copyWith(fileNameTemplate: text)),
                ),
              ),
            ),
            RgSettingsRow(
              title: tr('Embed structured data'),
              hint: tr(
                'Adds machine-readable contacts and dates for screening tools.',
              ),
              trailing: RgSwitch(
                value: export.embedStructuredData,
                onChanged: (on) =>
                    changeExport((e) => e.copyWith(embedStructuredData: on)),
              ),
            ),
            RgSettingsRow(
              title: tr('Make links clickable'),
              hint: tr('The address is always printed as text too.'),
              trailing: RgSwitch(
                value: export.clickableLinks,
                onChanged: (on) =>
                    changeExport((e) => e.copyWith(clickableLinks: on)),
              ),
            ),
            RgSettingsRow(
              title: tr('Save PDFs to'),
              hint: displayPath(ref.watch(pdfFolderProvider)),
              monospaceHint: true,
              trailing: Row(
                mainAxisSize: MainAxisSize.min,
                spacing: RgSpacing.x2,
                children: [
                  if (export.pdfFolder != null)
                    RgButton(
                      label: tr('Use default'),
                      kind: RgButtonKind.ghost,
                      onPressed: () =>
                          changeExport((e) => e.copyWith(clearPdfFolder: true)),
                    ),
                  RgButton(label: tr('Change...'), onPressed: choosePdfFolder),
                ],
              ),
            ),
          ],
        ),
        RgSettingsCard(
          title: tr('Import'),
          children: [
            RgSettingsRow(
              title: tr('Keep the original file'),
              hint: tr(
                'Stores a copy of the imported PDF or ZIP with the resume.',
              ),
              trailing: RgSwitch(
                value: settings.import_.keepOriginal,
                onChanged: (on) => controller.change(
                  (all) => all.copyWith(
                    import: ImportSettingsView(keepOriginal: on),
                  ),
                ),
              ),
            ),
            RgSettingsRow(
              title: tr('Supported files'),
              hint: tr('PDF, DOCX, plain text, JSON backups.'),
            ),
          ],
        ),
      ],
    );
  }
}

/// The file name template: every keystroke is a setting, so the next export uses it.
class _FileNameField extends StatefulWidget {
  const _FileNameField({required this.value, required this.onChanged});

  final String value;
  final ValueChanged<String> onChanged;

  @override
  State<_FileNameField> createState() => _FileNameFieldState();
}

class _FileNameFieldState extends State<_FileNameField> {
  late final TextEditingController _controller = TextEditingController(
    text: widget.value,
  );

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return RgTextField(
      controller: _controller,
      placeholder: tr('File name'),
      onChanged: widget.onChanged,
    );
  }
}
