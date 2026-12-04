import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:rg_page/rg_page.dart';
import 'package:rg_ui/rg_ui.dart';

import 'page_tag_chip.dart';

/// A line of skills, keywords or items turned into tags with an inline input (design: `Skills
/// tag input`). Typing shows suggestions from the vocabulary and "Add “py” as new"; Return adds,
/// Backspace on an empty input removes the last tag, ← and → select a tag and ⌥← ⌥→ move it,
/// dragging a tag onto another puts it in front; Esc or a click outside closes. Every change is
/// an intent at once.
class TagEditor extends ConsumerStatefulWidget {
  /// Edits the line that holds [node], on a page drawn at [scale].
  const TagEditor({
    required this.node,
    required this.scale,
    required this.onClose,
    super.key,
  });

  /// A tag, or the group, entry or section that owns the line.
  final String node;

  /// Logical pixels per point.
  final double scale;

  /// Closes the editor.
  final VoidCallback onClose;

  /// Most suggestions shown.
  static const int suggestionLimit = 6;

  /// Width of the suggestions.
  static const double suggestionsWidth = 232;

  @override
  ConsumerState<TagEditor> createState() => _TagEditorState();
}

class _TagEditorState extends ConsumerState<TagEditor> {
  final TextEditingController _draft = TextEditingController();
  final FocusNode _focus = FocusNode(debugLabel: 'Tag input');
  late TagLineView? _line;
  late final String _owner;
  int _highlight = 0;
  int _selected = -1;

  CoreSession get _session =>
      ref.read(editorControllerProvider).requireValue.session;

  EditorController get _editor => ref.read(editorControllerProvider.notifier);

  @override
  void initState() {
    super.initState();
    _line = _session.tagLine(widget.node);
    _owner = _line?.owner ?? widget.node;
    _draft.addListener(() => setState(() => _highlight = 0));
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) _focus.requestFocus();
    });
  }

  @override
  void dispose() {
    _draft.dispose();
    _focus.dispose();
    super.dispose();
  }

  void _reload() {
    if (mounted) setState(() => _line = _session.tagLine(_owner) ?? _line);
  }

  List<TagView> get _tags => _line?.tags ?? const [];

  /// The suggestions for the draft: vocabulary terms that are not tags yet, then "Add as new".
  List<_Suggestion> get _suggestions {
    final text = _draft.text.trim();
    if (text.isEmpty) return const [];
    final lower = text.toLowerCase();
    final present = {for (final tag in _tags) tag.text.toLowerCase()};
    final suggest = ref.read(currentSettingsProvider).editing.suggestValues;
    final terms =
        (suggest
                ? ref
                      .read(resumeCoreProvider)
                      .suggestTerms(text, limit: TagEditor.suggestionLimit)
                : const <SuggestionView>[])
            .where((term) => !present.contains(term.name.toLowerCase()));
    return [
      for (final term in terms) _Suggestion(term.name, isNew: false),
      if (!terms.any((term) => term.name.toLowerCase() == lower) &&
          !present.contains(lower))
        _Suggestion(text, isNew: true),
    ];
  }

  Future<void> _add(String text) async {
    final clean = text.trim();
    final line = _line;
    if (clean.isEmpty || line == null) return;
    if (_tags.any((tag) => tag.text.toLowerCase() == clean.toLowerCase())) {
      _draft.clear();
      return;
    }
    _draft.clear();
    await _editor.edit(
      (session) => session.addTag(line.owner, line.kind, clean),
    );
    _reload();
  }

  Future<void> _remove(TagView tag) async {
    await _editor.edit((session) => session.removeNode(tag.id));
    _selected = -1;
    _reload();
  }

  Future<void> _moveSelected({required bool right}) async {
    final tag = _tags[_selected];
    await _editor.edit(
      (session) => right ? session.moveDown(tag.id) : session.moveUp(tag.id),
    );
    _selected += right ? 1 : -1;
    _reload();
  }

  Future<void> _dropBefore(String dragged, String? before) async {
    if (dragged == before) return;
    await _editor.edit((session) => session.moveBefore(dragged, before));
    _reload();
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (event is KeyUpEvent) return KeyEventResult.ignored;
    final key = event.logicalKey;
    final keyboard = HardwareKeyboard.instance;
    final suggestions = _suggestions;
    if (key == LogicalKeyboardKey.escape || key == LogicalKeyboardKey.tab) {
      widget.onClose();
      return KeyEventResult.handled;
    }
    if (key == LogicalKeyboardKey.enter ||
        key == LogicalKeyboardKey.numpadEnter) {
      if (suggestions.isNotEmpty) {
        _add(suggestions[_highlight.clamp(0, suggestions.length - 1)].text);
      } else if (_draft.text.trim().isEmpty) {
        widget.onClose();
      }
      return KeyEventResult.handled;
    }
    if (key == LogicalKeyboardKey.arrowDown && suggestions.isNotEmpty) {
      setState(() => _highlight = (_highlight + 1) % suggestions.length);
      return KeyEventResult.handled;
    }
    if (key == LogicalKeyboardKey.arrowUp && suggestions.isNotEmpty) {
      setState(
        () => _highlight =
            (_highlight - 1 + suggestions.length) % suggestions.length,
      );
      return KeyEventResult.handled;
    }
    final empty = _draft.text.isEmpty;
    if (key == LogicalKeyboardKey.backspace ||
        key == LogicalKeyboardKey.delete) {
      if (_selected >= 0 && _selected < _tags.length) {
        _remove(_tags[_selected]);
        return KeyEventResult.handled;
      }
      if (empty && _tags.isNotEmpty && key == LogicalKeyboardKey.backspace) {
        _remove(_tags.last);
        return KeyEventResult.handled;
      }
    }
    if (empty && key == LogicalKeyboardKey.arrowLeft && _tags.isNotEmpty) {
      if (_selected >= 0 && keyboard.isAltPressed) {
        if (_selected > 0) _moveSelected(right: false);
      } else {
        setState(
          () => _selected = _selected < 0
              ? _tags.length - 1
              : (_selected - 1).clamp(0, _tags.length - 1),
        );
      }
      return KeyEventResult.handled;
    }
    if (empty && key == LogicalKeyboardKey.arrowRight && _selected >= 0) {
      if (keyboard.isAltPressed) {
        if (_selected < _tags.length - 1) _moveSelected(right: true);
      } else {
        setState(
          () => _selected = _selected + 1 >= _tags.length ? -1 : _selected + 1,
        );
      }
      return KeyEventResult.handled;
    }
    return KeyEventResult.ignored;
  }

  double get _zoom => widget.scale / RgPageView.pixelsPerPoint;

  static const Color _paper = Color(0xFFFFFFFF);
  static const Color _labelInk = Color(0xFF2A2A33);
  static const Color _typedInk = Color(0xFF14141A);
  static const double _rowHeight = 20;
  static const double _rowPadding = 4;
  static const double _rowGap = 4;
  static const double _rowRadius = 4;
  static const double _rowBorder = 1.5;
  static const double _textSize = 11.5;
  static const double _inputWidth = 64;

  @override
  Widget build(BuildContext context) {
    final line = _line;
    final suggestions = _suggestions;
    final label = line?.label;
    final zoom = _zoom;
    return TapRegion(
      onTapOutside: (_) => widget.onClose(),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: RgSpacing.x1,
        children: [
          Container(
            constraints: BoxConstraints(minHeight: _rowHeight * zoom),
            padding: EdgeInsets.symmetric(horizontal: _rowPadding * zoom),
            decoration: BoxDecoration(
              color: _paper,
              border: Border.all(
                color: RgColors.borderFocus,
                width: _rowBorder * zoom,
              ),
              borderRadius: BorderRadius.circular(_rowRadius * zoom),
            ),
            child: Wrap(
              crossAxisAlignment: WrapCrossAlignment.center,
              spacing: _rowGap * zoom,
              runSpacing: 2 * zoom,
              children: [
                if (label != null)
                  Text(
                    '$label:',
                    style: RgTextStyles.small.copyWith(
                      fontSize: _textSize * zoom,
                      color: _labelInk,
                    ),
                  ),
                for (var i = 0; i < _tags.length; i++) _tag(i),
                _input(),
              ],
            ),
          ),
          if (suggestions.isNotEmpty) _menu(suggestions),
        ],
      ),
    );
  }

  Widget _tag(int index) {
    final tag = _tags[index];
    final zoom = _zoom;
    final chip = PageTagChip(
      label: tag.text,
      zoom: zoom,
      selected: index == _selected,
      onRemove: () => _remove(tag),
    );
    return DragTarget<String>(
      onWillAcceptWithDetails: (details) => details.data != tag.id,
      onAcceptWithDetails: (details) => _dropBefore(details.data, tag.id),
      builder: (context, candidates, _) => Draggable<String>(
        data: tag.id,
        feedback: Opacity(
          opacity: 0.8,
          child: PageTagChip(label: tag.text, zoom: zoom),
        ),
        childWhenDragging: Opacity(opacity: 0.4, child: chip),
        child: Container(
          decoration: BoxDecoration(
            border: candidates.isEmpty
                ? null
                : Border(
                    left: BorderSide(
                      color: RgColors.accentDefault,
                      width: 2 * zoom,
                    ),
                  ),
          ),
          child: chip,
        ),
      ),
    );
  }

  Widget _input() => DragTarget<String>(
    onAcceptWithDetails: (details) => _dropBefore(details.data, null),
    builder: (context, _, _) => SizedBox(
      width: _inputWidth * _zoom,
      height: _rowHeight * _zoom - 2,
      child: Focus(
        onKeyEvent: _key,
        child: EditableText(
          controller: _draft,
          focusNode: _focus,
          style: RgTextStyles.small.copyWith(
            fontSize: _textSize * _zoom,
            color: _typedInk,
          ),
          cursorColor: RgColors.borderFocus,
          cursorWidth: 1.5,
          backgroundCursorColor: RgColors.bgHover,
          selectionColor: RgColors.accentDefault.withValues(alpha: 0.35),
          onTapOutside: (_) {},
        ),
      ),
    ),
  );

  Widget _menu(List<_Suggestion> suggestions) {
    return Container(
      width: TagEditor.suggestionsWidth,
      padding: const EdgeInsets.all(RgMenu.padding),
      decoration: BoxDecoration(
        color: RgColors.bgRaised,
        border: Border.all(color: RgColors.borderDefault),
        borderRadius: RgRadii.popover,
        boxShadow: RgShadows.popover,
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: RgMenu.itemGap,
        children: [
          for (var i = 0; i < suggestions.length; i++)
            _row(suggestions[i], highlighted: i == _highlight),
        ],
      ),
    );
  }

  Widget _row(_Suggestion suggestion, {required bool highlighted}) {
    return RgPressable(
      onPressed: () => _add(suggestion.text),
      mouseCursor: SystemMouseCursors.click,
      builder: (context, interaction) => Container(
        height: RgMenuItem.height,
        padding: const EdgeInsets.symmetric(horizontal: RgSpacing.x2),
        decoration: BoxDecoration(
          color: highlighted || interaction.hovered ? RgColors.bgPressed : null,
          borderRadius: const BorderRadius.all(
            Radius.circular(RgMenuItem.radius),
          ),
        ),
        child: Row(
          spacing: RgSpacing.x2,
          children: [
            if (suggestion.isNew)
              const RgIcon(RgIcons.plus, tone: RgIconTone.secondary),
            Expanded(
              child: Text(
                suggestion.isNew
                    ? 'Add “${suggestion.text}” as new'
                    : suggestion.text,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: RgTextStyles.body.copyWith(color: RgColors.textPrimary),
              ),
            ),
            if (highlighted)
              Text(
                '↵',
                style: RgTextStyles.caption.copyWith(
                  color: RgColors.textTertiary,
                ),
              ),
          ],
        ),
      ),
    );
  }
}

class _Suggestion {
  const _Suggestion(this.text, {required this.isNew});

  final String text;
  final bool isNew;
}
