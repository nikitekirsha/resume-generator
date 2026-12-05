import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/language_names.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/languages/controller/language_actions.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/versions.dart';
import 'package:rg_ui/rg_ui.dart';

/// Opens the "Resume languages" dialog.
Future<void> showResumeLanguagesDialog(BuildContext context) =>
    showRgDialog<void>(context, (_) => const ResumeLanguagesDialog());

/// "Resume languages": each language with how complete it is and whether "Export all versions"
/// includes it, removing a language and adding one from a list of common languages.
class ResumeLanguagesDialog extends ConsumerStatefulWidget {
  /// Creates the dialog.
  const ResumeLanguagesDialog({super.key});

  /// Width of the dialog.
  static const double width = 500;

  @override
  ConsumerState<ResumeLanguagesDialog> createState() =>
      _ResumeLanguagesDialogState();
}

class _ResumeLanguagesDialogState extends ConsumerState<ResumeLanguagesDialog> {
  static const double _addSelectWidth = 220;
  static const double _tile = 30;

  List<LanguageRowView> _rows = const [];
  String? _failure;

  @override
  void initState() {
    super.initState();
    _reload();
  }

  Future<void> _reload() async {
    final session = ref.read(editorControllerProvider).value?.session;
    if (session == null) return;
    final rows = await session.languageRows();
    if (mounted) setState(() => _rows = rows);
  }

  Future<void> _change(Future<void> Function() action) async {
    try {
      await action();
      _failure = null;
    } on BridgeError catch (error) {
      _failure = error.message;
    }
    await _reload();
  }

  Future<void> _toggleExported(LanguageRowView row, bool exported) {
    final tags = [
      for (final other in _rows)
        if (other.tag == row.tag ? exported : other.exported) other.tag,
    ];
    return _change(
      () => ref
          .read(editorControllerProvider.notifier)
          .setExportedLanguages(tags),
    );
  }

  Future<void> _remove(LanguageRowView row) async {
    final name = LanguageNames.of(row.tag);
    final confirmed = await showRgConfirmDialog(
      context,
      title: tr('Remove {name}?', {'name': name}),
      message: tr(
        'Everything written in {name} is removed from every version. You can undo this with ⌘Z.',
        {'name': name},
      ),
      confirmLabel: tr('Remove'),
      kind: RgConfirmKind.danger,
    );
    if (!confirmed || !mounted) return;
    await _change(
      () => ref.read(editorControllerProvider.notifier).removeLanguage(row.tag),
    );
  }

  List<RgSelectOption<String>> get _addable => [
    for (final (tag, name) in LanguageNames.common)
      if (!_rows.any((row) => row.tag == tag))
        RgSelectOption(value: tag, label: '$name · $tag'),
  ];

  @override
  Widget build(BuildContext context) {
    return RgDialog(
      width: ResumeLanguagesDialog.width,
      title: tr('Resume languages'),
      description: tr(
        'Each language is a separate translation of the same resume. Switch between them in the title bar.',
      ),
      actions: [
        SizedBox(
          width: _addSelectWidth,
          child: RgSelect<String>(
            options: _addable,
            value: null,
            placeholder: tr('Add a language...'),
            onChanged: (tag) => _change(
              () =>
                  ref.read(editorControllerProvider.notifier).addLanguage(tag),
            ),
          ),
        ),
        const Spacer(),
        RgButton(
          label: tr('Done'),
          kind: RgButtonKind.primary,
          onPressed: () => Navigator.of(context).pop(),
        ),
      ],
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: RgSpacing.x3,
        children: [
          DecoratedBox(
            decoration: BoxDecoration(
              color: RgColors.bgWindow,
              border: Border.all(color: RgColors.borderSubtle),
              borderRadius: RgRadii.popover,
            ),
            child: Column(
              children: [
                for (var i = 0; i < _rows.length; i++)
                  _row(_rows[i], first: i == 0),
              ],
            ),
          ),
          Text(
            tr('The checkbox includes a language in "Export all versions".'),
            style: RgTextStyles.small.copyWith(color: RgColors.textTertiary),
          ),
          if (_failure != null)
            Text(
              _failure!,
              style: RgTextStyles.small.copyWith(color: RgColors.statusDanger),
            ),
        ],
      ),
    );
  }

  Widget _row(LanguageRowView row, {required bool first}) {
    final name = LanguageNames.of(row.tag);
    final complete = row.untranslated == 0;
    return Container(
      padding: const EdgeInsets.symmetric(
        vertical: 10,
        horizontal: RgSpacing.x3,
      ),
      decoration: BoxDecoration(
        border: first
            ? null
            : const Border(top: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: Row(
        spacing: RgSpacing.x3,
        children: [
          Container(
            width: _tile,
            height: _tile,
            alignment: Alignment.center,
            decoration: const BoxDecoration(
              color: RgColors.bgRaised,
              borderRadius: RgRadii.control,
            ),
            child: Text(
              LanguageNames.code(row.tag),
              style: RgTextStyles.codeStrong.copyWith(
                color: RgColors.textSecondary,
              ),
            ),
          ),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 1,
              children: [
                Text(
                  name,
                  style: RgTextStyles.bodyStrong.copyWith(
                    color: RgColors.textPrimary,
                  ),
                ),
                Text(
                  row.primary
                      ? tr('Main language of this resume')
                      : tr('Translate the texts yourself'),
                  style: RgTextStyles.small.copyWith(
                    color: RgColors.textTertiary,
                  ),
                ),
              ],
            ),
          ),
          RgBadge(
            label: complete
                ? tr('Complete')
                : tr('{count} not translated', {'count': row.untranslated}),
            kind: complete ? RgBadgeKind.success : RgBadgeKind.warning,
          ),
          Semantics(
            label: tr('Export {name}', {'name': name}),
            child: RgCheckbox(
              value: row.exported,
              onChanged: (value) => _toggleExported(row, value),
            ),
          ),
          if (!row.primary)
            RgTooltip(
              message: tr('Remove {name}', {'name': name}),
              child: RgIconButton(
                icon: RgIcons.trash,
                label: tr('Remove {name}', {'name': name}),
                onPressed: () => _remove(row),
              ),
            ),
        ],
      ),
    );
  }
}
