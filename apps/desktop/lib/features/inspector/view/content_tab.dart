import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/inspector/controller/fit_to_job.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:rg_ui/rg_ui.dart';

import 'inspector_group.dart';

/// The job post of the open version with its keyword match, and the tree of what the version
/// includes.
class ContentTab extends ConsumerStatefulWidget {
  /// Creates the tab for [editor].
  const ContentTab({required this.editor, super.key});

  /// The open resume.
  final EditorState editor;

  @override
  ConsumerState<ContentTab> createState() => _ContentTabState();
}

class _ContentTabState extends ConsumerState<ContentTab> {
  late final TextEditingController _job = TextEditingController(
    text: widget.editor.views.jobText,
  );
  String _sent = '';

  @override
  void initState() {
    super.initState();
    _sent = _job.text;
  }

  @override
  void didUpdateWidget(ContentTab oldWidget) {
    super.didUpdateWidget(oldWidget);
    // An undo, a redo or another version changes the post behind the field's back.
    final stored = widget.editor.views.jobText;
    if (stored != _sent && stored != _job.text) {
      _job.text = stored;
      _sent = stored;
    }
  }

  @override
  void dispose() {
    _job.dispose();
    super.dispose();
  }

  void _typed(String text) {
    _sent = text;
    ref.read(editorControllerProvider.notifier).setJobText(text);
  }

  @override
  Widget build(BuildContext context) {
    final views = widget.editor.views;
    final showMatch = ref.watch(
      editorUiProvider.select((ui) => ui.matchKeywords),
    );
    final keywords = views.keywords;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 18,
      children: [
        InspectorGroup(
          label: tr('TARGET A JOB'),
          children: [
            RgTextArea(
              controller: _job,
              placeholder: tr(
                'Paste a job post or its link. Keywords are matched on this Mac.',
              ),
              onChanged: _typed,
            ),
            Align(
              alignment: Alignment.centerLeft,
              child: RgButton(
                label: tr('Match keywords'),
                icon: RgIcons.target,
                onPressed: () =>
                    ref.read(editorUiProvider.notifier).matchKeywords(),
              ),
            ),
            if (showMatch)
              keywords == null
                  ? Text(
                      tr('Paste a job post to see its keywords.'),
                      style: RgTextStyles.small.copyWith(
                        color: RgColors.textTertiary,
                      ),
                    )
                  : _KeywordMatch(match: keywords),
          ],
        ),
        _IncludedTree(editor: widget.editor),
      ],
    );
  }
}

class _KeywordMatch extends ConsumerStatefulWidget {
  const _KeywordMatch({required this.match});

  final KeywordMatchView match;

  @override
  ConsumerState<_KeywordMatch> createState() => _KeywordMatchState();
}

class _KeywordMatchState extends ConsumerState<_KeywordMatch> {
  bool _matchesOpen = false;

  @override
  Widget build(BuildContext context) {
    final match = widget.match;
    final editor = ref.read(editorControllerProvider.notifier);
    final fraction = match.total == 0 ? 0.0 : match.matched / match.total;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 12,
      children: [
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 6,
          children: [
            Text(
              tr('{matched} of {total} keywords are in this version', {
                'matched': match.matched,
                'total': match.total,
              }),
              style: RgTextStyles.bodyStrong.copyWith(
                color: RgColors.textPrimary,
              ),
            ),
            RgProgressBar(
              value: fraction,
              tone: RgProgressTone.success,
              semanticLabel: tr('Keywords in this version'),
            ),
          ],
        ),
        if (match.titleMissing.isNotEmpty)
          Container(
            padding: const EdgeInsets.symmetric(
              horizontal: 10,
              vertical: RgSpacing.x2,
            ),
            decoration: BoxDecoration(
              color: RgColors.statusWarningBg,
              border: Border.all(color: RgColors.statusWarning),
              borderRadius: RgRadii.control,
            ),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: RgSpacing.x2,
              children: [
                const RgIcon(RgIcons.alert, tone: RgIconTone.warning),
                Expanded(
                  child: Text(
                    tr(
                      'Your title lacks {words}. It weighs most; each version can '
                      'have its own title.',
                      {
                        'words': match.titleMissing
                            .map((word) => '"$word"')
                            .join(', '),
                      },
                    ),
                    style: RgTextStyles.smallParagraph.copyWith(
                      color: RgColors.textPrimary,
                    ),
                  ),
                ),
              ],
            ),
          ),
        if (match.missing.isNotEmpty) ...[
          RgGroupHeader(
            label: tr('NOT IN THE RESUME · {count}', {
              'count': match.missing.length,
            }),
            padding: EdgeInsets.zero,
          ),
          Wrap(
            spacing: 6,
            runSpacing: 6,
            children: [
              for (final keyword in match.missing)
                RgTag.suggestion(
                  label: keyword,
                  onPressed: null,
                  dismissLabel: tr('Do not count this word'),
                  onDismiss: () => editor.ignoreKeyword(keyword),
                ),
            ],
          ),
          Text(
            tr(
              'Add only what you have really done, to the skills and to the bullets. '
              'The cross ignores a word that does not matter.',
            ),
            style: RgTextStyles.smallParagraph.copyWith(
              color: RgColors.textTertiary,
            ),
          ),
        ],
        if (match.elsewhere.isNotEmpty) ...[
          RgGroupHeader(
            label: tr('YOU HAVE IT, BUT NOT IN THIS VERSION · {count}', {
              'count': match.elsewhere.length,
            }),
            padding: EdgeInsets.zero,
          ),
          for (final hidden in match.elsewhere)
            Row(
              spacing: RgSpacing.x2,
              children: [
                Expanded(
                  child: Text(
                    hidden.place.isEmpty
                        ? hidden.keyword
                        : tr('{keyword} · in "{place}"', {
                            'keyword': hidden.keyword,
                            'place': hidden.place,
                          }),
                    style: RgTextStyles.body.copyWith(
                      color: RgColors.textPrimary,
                    ),
                  ),
                ),
                RgButton(
                  label: tr('Include'),
                  icon: RgIcons.plus,
                  kind: RgButtonKind.ghost,
                  onPressed: () => editor.includeKeyword(hidden.keyword),
                ),
              ],
            ),
        ],
        if (match.matchedKeywords.isNotEmpty)
          _MatchesRow(
            keywords: match.matchedKeywords,
            open: _matchesOpen,
            onToggle: () => setState(() => _matchesOpen = !_matchesOpen),
          ),
        RgButton(
          label: tr('Fit to the job'),
          icon: RgIcons.zap,
          kind: RgButtonKind.primary,
          expand: true,
          onPressed: () => fitToTheJob(ref, context),
        ),
      ],
    );
  }
}

class _MatchesRow extends StatelessWidget {
  const _MatchesRow({
    required this.keywords,
    required this.open,
    required this.onToggle,
  });

  final List<String> keywords;
  final bool open;
  final VoidCallback onToggle;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: RgSpacing.x2,
      children: [
        RgPressable(
          onPressed: onToggle,
          semanticLabel: tr('Matches · {count}', {'count': keywords.length}),
          mouseCursor: SystemMouseCursors.click,
          builder: (context, interaction) => Row(
            spacing: RgSpacing.x2,
            children: [
              RgIcon(open ? RgIcons.chevronDown : RgIcons.chevronRight),
              Text(
                tr('Matches · {count}', {'count': keywords.length}),
                style: RgTextStyles.body.copyWith(
                  color: RgColors.textSecondary,
                ),
              ),
            ],
          ),
        ),
        if (open)
          Wrap(
            spacing: 6,
            runSpacing: 6,
            children: [
              for (final keyword in keywords)
                Container(
                  height: 22,
                  padding: const EdgeInsets.symmetric(horizontal: 8),
                  alignment: Alignment.center,
                  decoration: const BoxDecoration(
                    color: RgColors.bgHover,
                    borderRadius: RgRadii.chip,
                  ),
                  child: Text(
                    keyword,
                    style: RgTextStyles.small.copyWith(
                      color: RgColors.textPrimary,
                    ),
                  ),
                ),
            ],
          ),
      ],
    );
  }
}

class _IncludedTree extends ConsumerWidget {
  const _IncludedTree({required this.editor});

  final EditorState editor;

  static const double _indent = 24;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final tree = editor.views.included;
    final controller = ref.read(editorControllerProvider.notifier);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 2,
      children: [
        RgGroupHeader(
          label: tr('INCLUDED IN "{version}"', {
            'version': tree.versionName.toUpperCase(),
          }),
          trailing: tr('{shown} of {total}', {
            'shown': tree.shown,
            'total': tree.total,
          }),
          padding: RgGroupHeader.inspectorPadding,
        ),
        for (final node in tree.nodes)
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: () =>
                controller.setIncluded(node.id, included: !node.ticked),
            child: Padding(
              padding: EdgeInsets.only(
                left: node.depth == 0 ? 0 : _indent,
                top: 5,
                bottom: 5,
              ),
              child: Row(
                spacing: RgSpacing.x2,
                children: [
                  RgCheckbox(
                    value: node.ticked,
                    onChanged: (value) =>
                        controller.setIncluded(node.id, included: value),
                  ),
                  Expanded(
                    child: Text(
                      node.label,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: RgTextStyles.body.copyWith(
                        color: !node.ticked
                            ? RgColors.textTertiary
                            : node.depth == 0
                            ? RgColors.textPrimary
                            : RgColors.textSecondary,
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
      ],
    );
  }
}
