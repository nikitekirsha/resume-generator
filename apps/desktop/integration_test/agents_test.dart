import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:resume_generator/app/run_app.dart';
import 'package:resume_generator/features/agents/controller/agent_server_controller.dart';
import 'package:resume_generator/features/agents/controller/proposal_review_controller.dart';
import 'package:resume_generator/features/agents/view/proposal_overlay.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/features/page_editing/view/page_editing_surface.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/features/settings/view/settings_panel.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/shell/app_shell.dart';
import 'package:rg_page/rg_page.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/open_resume.dart';
import 'support/test_config.dart';

/// A bare MCP client: the token as the first line, then newline-delimited JSON-RPC, as the
/// `resume-generator mcp` bridge speaks to the app.
final class _Agent {
  _Agent._(this._socket, this._lines);

  final Socket _socket;
  final StreamIterator<String> _lines;
  int _id = 0;

  static Future<_Agent> connect(int port, String token) async {
    final socket = await Socket.connect('127.0.0.1', port);
    socket.write('$token\n');
    final lines = StreamIterator(
      utf8.decoder.bind(socket).transform(const LineSplitter()),
    );
    return _Agent._(socket, lines);
  }

  void _send(Map<String, Object?> message) =>
      _socket.write('${jsonEncode({'jsonrpc': '2.0', ...message})}\n');

  Future<Map<String, Object?>> request(
    String method,
    Map<String, Object?> params,
  ) async {
    final id = ++_id;
    _send({'id': id, 'method': method, 'params': params});
    while (await _lines.moveNext().timeout(const Duration(seconds: 30))) {
      final message = jsonDecode(_lines.current) as Map<String, Object?>;
      if (message['id'] == id) return message;
    }
    throw StateError('The server closed the connection before it answered.');
  }

  Future<void> initialize(String name) async {
    await request('initialize', {
      'protocolVersion': '2025-06-18',
      'capabilities': <String, Object?>{},
      'clientInfo': {'name': name, 'version': '1.0'},
    });
    _send({'method': 'notifications/initialized'});
  }

  /// Calls a tool and returns what it answered, parsed when it is JSON.
  Future<Map<String, Object?>> call(
    String tool,
    Map<String, Object?> arguments,
  ) async {
    final answer = await request('tools/call', {
      'name': tool,
      'arguments': arguments,
    });
    final result = answer['result']! as Map<String, Object?>;
    expect(result['isError'], isNot(true), reason: '$result');
    final content = (result['content']! as List).first as Map<String, Object?>;
    return jsonDecode(content['text']! as String) as Map<String, Object?>;
  }

  Future<void> close() async {
    await _socket.close();
    _socket.destroy();
  }
}

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets(
    'an agent proposes changes over the local socket: the banner and the marks '
    'show, Accept all applies them as one undo step and Undo reverts them',
    (tester) async {
      final folder = Directory.systemTemp.createTempSync('rg_agents');
      addTearDown(() => folder.deleteSync(recursive: true));
      final semantics = tester.ensureSemantics();

      await tester.pumpWidget(
        await prepareApp(config: testConfig(folder.path, createSample: true)),
      );
      await openFirstResume(tester);
      final container = ProviderScope.containerOf(
        tester.element(find.byType(AppShell)),
      );
      EditorState editor() =>
          container.read(editorControllerProvider).requireValue;
      await pumpUntil(
        tester,
        () => container.read(editorControllerProvider).hasValue,
        reason: 'the editor to load',
      );
      final resumeId = container.read(editorResumeIdProvider)!;
      final versionId = editor().openVersion!.id;

      // Turn the server on in Settings → Agents; the connection file appears.
      container.read(settingsPanelProvider.notifier).show(SettingsPane.agents);
      await pumpUntil(
        tester,
        () => find.text('Run the local agent server').evaluate().isNotEmpty,
        reason: 'the Agents pane',
      );
      expect(
        find.textContaining('claude mcp add resume-generator -- '),
        findsOneWidget,
      );
      await tester.tap(
        find.descendant(
          of: find.byType(SettingsPanel),
          matching: find.byType(RgSwitch),
        ),
      );
      final connection = File('${folder.path}/.agent-server.json');
      await pumpUntil(
        tester,
        () =>
            connection.existsSync() &&
            container.read(agentServerProvider).running,
        reason: 'the agent server to listen',
      );
      container.read(settingsPanelProvider.notifier).close();
      await tester.pump(const Duration(milliseconds: 200));

      // An agent connects with the token of the connection file.
      final info = jsonDecode(connection.readAsStringSync()) as Map;
      final agent = await _Agent.connect(
        info['port']! as int,
        info['token']! as String,
      );
      addTearDown(agent.close);
      await agent.initialize('Claude Code');
      final resume = await agent.call('get_resume', {
        'resume_id': resumeId,
        'version_id': versionId,
      });
      final entry =
          (((resume['sections']! as List)
                          .cast<Map<String, Object?>>()
                          .map((section) => section['content']! as Map)
                          .firstWhere(
                            (content) => content.containsKey('entries'),
                          )['entries']!
                      as List)
                  .first)
              as Map<String, Object?>;
      final bullet = (entry['bullets']! as List).first as Map<String, Object?>;

      const newText = 'Cut warehouse cost by 85% with a streaming ingest';
      final proposed = await agent.call('propose_changes', {
        'resume_id': resumeId,
        'version_id': versionId,
        'changes': [
          {
            'kind': 'set_field',
            'title': 'Lead with the result',
            'reason': 'Added the figure from your notes.',
            'node': bullet['id'],
            'field': 'bullet',
            'text': newText,
          },
          {
            'kind': 'add_bullet',
            'title': 'Mention the mentoring',
            'reason': 'The job post asks for it.',
            'entry': entry['id'],
            'text': 'Mentored two engineers through their first on-call week',
          },
        ],
      });
      expect(proposed['status'], 'waiting_for_review');

      // The banner, the marks and the popover show; nothing in the resume changed yet.
      await pumpUntil(
        tester,
        () => find
            .text('Claude Code proposed 2 changes to “Senior”')
            .evaluate()
            .isNotEmpty,
        reason: 'the review banner',
      );
      await pumpUntil(
        tester,
        () => find.text('Lead with the result').evaluate().isNotEmpty,
        reason: 'the popover',
      );
      expect(find.byType(ProposalOverlay), findsOneWidget);
      expect(find.byType(PageEditingSurface), findsNothing);
      final review = container.read(proposalReviewProvider).requireValue!;
      expect(review.page.marks, hasLength(2));
      expect(review.page.marks.first.rects, isNotEmpty);
      expect(_texts(review.scene), contains(newText));
      expect(_texts(editor().scene), isNot(contains(newText)));
      final revision = editor().revision;

      // Accept all: the page is the resume again, with the change, and one undo step.
      await tester.tap(find.text('Accept all'));
      await pumpUntil(
        tester,
        () => find.text('Accepted 2').evaluate().isNotEmpty,
        reason: 'the toast of the review',
      );
      expect(find.text('Accept all'), findsNothing);
      await pumpUntil(
        tester,
        () => _texts(editor().scene).contains(newText),
        reason: 'the page to show the accepted change',
      );
      expect(editor().revision, greaterThan(revision));
      expect(editor().undoLabel, '2 changes from Claude Code');
      expect(find.byType(PageEditingSurface), findsWidgets);

      // Undo reverts both changes in one step.
      await tester.tap(
        find.bySemanticsLabel('Undo 2 changes from Claude Code'),
      );
      await pumpUntil(
        tester,
        () => !_texts(editor().scene).contains(newText),
        reason: 'Undo to take the change back',
      );
      expect(editor().undoLabel, isNull);
      expect(_texts(editor().scene), contains(_text(bullet)));

      await container.read(agentServerProvider.notifier).shutDown();
      await pumpUntil(
        tester,
        () => !connection.existsSync(),
        reason: 'the connection file to go with the server',
      );
      semantics.dispose();
    },
  );
}

String _text(Map<String, Object?> node) =>
    ((node['text']! as Map)['text']! as String);

/// The text of every run on the pages.
List<String> _texts(SceneDocument scene) => [
  for (final page in scene.pages)
    for (final item in page.items.whereType<SceneText>()) item.text,
];
