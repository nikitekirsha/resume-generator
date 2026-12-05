import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/language_names.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/shell/commands/shortcut_catalog.dart';
import 'package:resume_generator/src/bridge/api/versions.dart';
import 'package:rg_ui/rg_ui.dart';

import 'resume_languages_dialog.dart';

/// The language chip of the title bar and its menu: the languages of the resume (one that lacks
/// texts says how many), then "Edit languages...".
class LanguageChip extends ConsumerStatefulWidget {
  /// Shows the language of [editor].
  const LanguageChip({required this.editor, super.key});

  /// The open resume.
  final EditorState editor;

  @override
  ConsumerState<LanguageChip> createState() => _LanguageChipState();
}

class _LanguageChipState extends ConsumerState<LanguageChip> {
  final RgPopoverController _menu = RgPopoverController();
  List<LanguageRowView>? _rows;

  @override
  void dispose() {
    _menu.dispose();
    super.dispose();
  }

  /// Reads how many texts each language lacks, then opens the menu.
  Future<void> _open() async {
    final rows = await widget.editor.session.languageRows();
    if (!mounted) return;
    setState(() => _rows = rows);
    _menu.show();
  }

  @override
  Widget build(BuildContext context) {
    final languages = widget.editor.views.languages;
    final current = languages.current;
    return RgPopover(
      controller: _menu,
      framed: false,
      gap: RgSelect.menuGap,
      builder: (context) => RgMenu(
        onClose: _menu.hide,
        children: [
          for (final tag in languages.all)
            _languageItem(tag, current, _rows?.where((row) => row.tag == tag)),
          const RgMenuSeparator(),
          RgMenuItem(
            label: tr('Edit languages...'),
            icon: RgIcons.globe,
            onPressed: () {
              _menu.hide();
              showResumeLanguagesDialog(this.context);
            },
          ),
        ],
      ),
      child: RgTooltip(
        message: tr(
          'Resume language: {language}. Switch to see the other translation',
          {'language': LanguageNames.of(current)},
        ),
        shortcut: ref.watch(shortcutMapProvider).combo('next-language'),
        child: RgLanguageChip(
          code: LanguageNames.code(current),
          onPressed: () => _menu.isOpen ? _menu.hide() : _open(),
        ),
      ),
    );
  }

  Widget _languageItem(
    String tag,
    String current,
    Iterable<LanguageRowView>? known,
  ) {
    final missing = known?.firstOrNull?.untranslated ?? 0;
    final name = LanguageNames.of(tag);
    final icon = tag == current
        ? RgIcons.check
        : (missing > 0 ? RgIcons.alert : null);
    return RgMenuItem(
      label: missing > 0
          ? tr('{name} · {count} not translated', {
              'name': name,
              'count': missing,
            })
          : name,
      icon: icon,
      reserveIconSpace: true,
      autofocus: tag == current,
      onPressed: () {
        _menu.hide();
        ref.read(editorControllerProvider.notifier).selectLanguage(tag);
      },
    );
  }
}
