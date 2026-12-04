import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/import/controller/import_controller.dart';
import 'package:resume_generator/features/library/controller/library_controller.dart';
import 'package:resume_generator/features/library/controller/library_flows.dart';
import 'package:resume_generator/features/library/model/library_item.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/shell/commands/app_command.dart';
import 'package:resume_generator/shell/commands/command_palette.dart';
import 'package:resume_generator/shell/commands/shortcut_catalog.dart';
import 'package:resume_generator/shell/window_chrome.dart';
import 'package:resume_generator/src/bridge/api/library.dart';
import 'package:resume_generator/shell/window_title_bar.dart';
import 'package:rg_ui/rg_ui.dart';

import 'library_main.dart';
import 'library_sidebar.dart';

/// The library window: a title bar with the search box, the sidebar and the main area.
///
/// Keys: ⌘F the search, the arrow keys move the selection, Return opens the selected card, ⌘D
/// duplicates it, ⌘E exports it, ⌘⌫ moves it to the trash (after asking), 1, 2, 3, 4 and 5 start an
/// import, a paste, a LinkedIn import, an agent (Settings → Agents) and a blank resume, ⌘K the command palette. Esc in the
/// search box clears it.
class LibraryWindow extends ConsumerStatefulWidget {
  /// The library window for [chrome].
  const LibraryWindow({
    this.chrome = WindowChrome.macos,
    this.draggable = true,
    super.key,
  });

  /// Which platform draws the title bar's window controls.
  final WindowChrome chrome;

  /// Whether the title bar moves the window when dragged.
  final bool draggable;

  /// Width of the search box in the title bar (design: `Command bar`).
  static const double searchWidth = 220;

  @override
  ConsumerState<LibraryWindow> createState() => _LibraryWindowState();
}

class _LibraryWindowState extends ConsumerState<LibraryWindow> {
  final TextEditingController _search = TextEditingController();
  final FocusNode _searchFocus = FocusNode();
  final FocusNode _bodyFocus = FocusNode();
  final ValueNotifier<int> _columns = ValueNotifier(1);

  @override
  void initState() {
    super.initState();
    // The library may have changed while another screen was up.
    Future.microtask(() {
      if (mounted) _controller.reload();
    });
  }

  @override
  void dispose() {
    _search.dispose();
    _searchFocus.dispose();
    _bodyFocus.dispose();
    _columns.dispose();
    super.dispose();
  }

  LibraryController get _controller =>
      ref.read(libraryControllerProvider.notifier);

  void _clearSearch() {
    _search.clear();
    _controller.setQuery('');
    _bodyFocus.requestFocus();
  }

  void _withSelected(
    void Function(BuildContext context, WidgetRef ref, LibraryEntry entry)
    action,
  ) {
    final entry = ref.read(libraryControllerProvider).value?.selectedEntry;
    if (entry != null) action(context, ref, entry);
  }

  Map<ShortcutActivator, VoidCallback> _bindings() {
    final apple = usesCommandKey;
    SingleActivator command(LogicalKeyboardKey key) =>
        SingleActivator(key, meta: apple, control: !apple);
    void openSelected() => _withSelected(
      (context, ref, entry) => LibraryFlows.open(context, ref, entry),
    );
    final flow = ref.read(importFlowProvider.notifier);
    return {
      const SingleActivator(LogicalKeyboardKey.arrowLeft): () =>
          _controller.moveSelection(-1),
      const SingleActivator(LogicalKeyboardKey.arrowRight): () =>
          _controller.moveSelection(1),
      const SingleActivator(LogicalKeyboardKey.arrowUp): () =>
          _controller.moveSelection(-_columns.value),
      const SingleActivator(LogicalKeyboardKey.arrowDown): () =>
          _controller.moveSelection(_columns.value),
      const SingleActivator(LogicalKeyboardKey.enter): openSelected,
      const SingleActivator(LogicalKeyboardKey.numpadEnter): openSelected,
      command(LogicalKeyboardKey.keyD): () => _withSelected(
        (context, ref, entry) => LibraryFlows.duplicate(context, ref, entry),
      ),
      command(LogicalKeyboardKey.keyE): () => _withSelected(
        (context, ref, entry) => LibraryFlows.exportPdf(context, ref, entry),
      ),
      command(LogicalKeyboardKey.backspace): _trashSelected,
      command(LogicalKeyboardKey.delete): _trashSelected,
      const SingleActivator(LogicalKeyboardKey.digit1): flow.showDrop,
      const SingleActivator(LogicalKeyboardKey.digit2): flow.showPaste,
      const SingleActivator(LogicalKeyboardKey.digit3): flow.showLinkedIn,
      const SingleActivator(LogicalKeyboardKey.digit4): () =>
          ref.read(settingsPanelProvider.notifier).show(SettingsPane.agents),
      const SingleActivator(LogicalKeyboardKey.digit5): () =>
          LibraryFlows.newResume(context, ref),
    };
  }

  void _trashSelected() {
    final entry = ref.read(libraryControllerProvider).value?.selectedEntry;
    if (entry == null) return;
    if (kindOf(entry) == LibraryItemKind.pendingImport) {
      LibraryFlows.discardImport(context, ref, entry);
    } else {
      LibraryFlows.moveToTrash(context, ref, entry);
    }
  }

  @override
  Widget build(BuildContext context) {
    final library = ref.watch(libraryControllerProvider);
    final state = library.value;
    return CallbackShortcuts(
      bindings: {
        SingleActivator(
          LogicalKeyboardKey.keyF,
          meta: usesCommandKey,
          control: !usesCommandKey,
        ): _searchFocus.requestFocus,
        ?ref
            .watch(shortcutMapProvider)
            .of('search')
            ?.activator(apple: usesCommandKey): () =>
            showCommandPalette(context, ref),
      },
      child: Column(
        children: [
          WindowTitleBar(
            chrome: widget.chrome,
            draggable: widget.draggable,
            content: _titleBarContent(),
          ),
          Expanded(
            child: state == null
                ? _Loading(error: library.hasError ? '${library.error}' : null)
                : CallbackShortcuts(
                    bindings: _bindings(),
                    child: Focus(
                      focusNode: _bodyFocus,
                      autofocus: true,
                      child: Row(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          LibrarySidebar(
                            state: state,
                            onFilter: _controller.setFilter,
                          ),
                          Expanded(
                            child: LibraryMain(
                              state: state,
                              columns: _columns,
                              onClearSearch: _clearSearch,
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
          ),
        ],
      ),
    );
  }

  Widget _titleBarContent() {
    return Row(
      children: [
        const Spacer(),
        Text(
          'Resume Generator',
          style: RgTextStyles.bodyStrong.copyWith(
            color: RgColors.textSecondary,
          ),
        ),
        const Spacer(),
        SizedBox(
          width: LibraryWindow.searchWidth,
          child: Focus(
            canRequestFocus: false,
            onKeyEvent: (node, event) {
              if (event is KeyDownEvent &&
                  event.logicalKey == LogicalKeyboardKey.escape) {
                _clearSearch();
                return KeyEventResult.handled;
              }
              if (event is KeyDownEvent &&
                  event.logicalKey == LogicalKeyboardKey.enter) {
                _bodyFocus.requestFocus();
                return KeyEventResult.handled;
              }
              return KeyEventResult.ignored;
            },
            child: RgSearchField(
              controller: _search,
              focusNode: _searchFocus,
              placeholder: 'Search resumes',
              onChanged: _controller.setQuery,
            ),
          ),
        ),
      ],
    );
  }
}

class _Loading extends StatelessWidget {
  const _Loading({this.error});

  final String? error;

  @override
  Widget build(BuildContext context) {
    return ColoredBox(
      color: RgColors.bgWindow,
      child: Center(
        child: Text(
          error ?? 'Opening the library…',
          style: RgTextStyles.body.copyWith(color: RgColors.textSecondary),
        ),
      ),
    );
  }
}
