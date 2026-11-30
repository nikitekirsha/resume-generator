import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:rg_ui/rg_ui.dart';

import 'agent_tab.dart';
import 'check_tab.dart';
import 'content_tab.dart';
import 'design_tab.dart';

/// The inspector on the right: tabs for the design, the content, the screening check and the
/// agent.
class InspectorPanel extends ConsumerWidget {
  /// Creates the inspector for [editor].
  const InspectorPanel({required this.editor, super.key});

  /// The open resume.
  final EditorState editor;

  /// Width from the design (`Inspector`).
  static const double width = 288;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final tab = ref.watch(editorUiProvider.select((ui) => ui.tab));
    final body = switch (tab) {
      InspectorTab.design => DesignTab(editor: editor),
      InspectorTab.content => ContentTab(editor: editor),
      InspectorTab.check => CheckTab(editor: editor),
      InspectorTab.agent => const AgentTab(),
    };
    return Container(
      width: width,
      decoration: const BoxDecoration(
        color: RgColors.bgSidebar,
        border: Border(left: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 6),
            decoration: const BoxDecoration(
              border: Border(bottom: BorderSide(color: RgColors.borderSubtle)),
            ),
            child: Align(
              alignment: Alignment.centerLeft,
              child: RgTabBar(
                labels: [for (final tab in InspectorTab.values) tab.label],
                selectedIndex: tab.index,
                onChanged: (index) => ref
                    .read(editorUiProvider.notifier)
                    .showTab(InspectorTab.values[index]),
              ),
            ),
          ),
          Expanded(
            child: SingleChildScrollView(
              padding: const EdgeInsets.all(RgSpacing.inspectorPadding),
              child: KeyedSubtree(key: ValueKey(tab), child: body),
            ),
          ),
        ],
      ),
    );
  }
}
