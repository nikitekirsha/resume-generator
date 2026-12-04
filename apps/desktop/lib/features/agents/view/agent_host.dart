import 'dart:async';
import 'dart:ui';

import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/agents/controller/agent_notices.dart';
import 'package:resume_generator/features/agents/controller/agent_server_controller.dart';

/// Keeps the agent server running for the whole application: it starts it with the window (when
/// the settings say so), turns what agents do into toasts and stops the server when the
/// application quits. Wrap the window's content in it.
class AgentHost extends ConsumerStatefulWidget {
  /// Wraps [child].
  const AgentHost({required this.child, super.key});

  /// The window content.
  final Widget child;

  @override
  ConsumerState<AgentHost> createState() => _AgentHostState();
}

class _AgentHostState extends ConsumerState<AgentHost> {
  late final AppLifecycleListener _lifecycle;
  StreamSubscription<Object?>? _events;

  @override
  void initState() {
    super.initState();
    _lifecycle = AppLifecycleListener(onExitRequested: _shutDown);
    _events = ref
        .read(agentEventsProvider)
        .stream
        .listen(
          (event) => unawaited(ref.read(agentNoticesProvider).handle(event)),
        );
  }

  @override
  void dispose() {
    _lifecycle.dispose();
    unawaited(_events?.cancel());
    super.dispose();
  }

  Future<AppExitResponse> _shutDown() async {
    await ref.read(agentServerProvider.notifier).shutDown();
    return AppExitResponse.exit;
  }

  @override
  Widget build(BuildContext context) {
    // Reading the state is what creates the controller, which starts the server.
    ref.watch(agentServerProvider.select((state) => state.running));
    return widget.child;
  }
}
