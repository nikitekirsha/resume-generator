import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/app/app_config.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/features/settings/model/settings_edit.dart';
import 'package:resume_generator/shell/app_notices.dart';
import 'package:resume_generator/src/bridge/api/agents.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:rg_ui/rg_ui.dart';

/// What the interface knows of the agent server.
@immutable
final class AgentServerState {
  /// A state of the server.
  const AgentServerState({
    this.starting = false,
    this.running = false,
    this.port,
    this.agents = const [],
    this.activity = const [],
  });

  /// The server that is not running.
  static const AgentServerState off = AgentServerState();

  /// Whether the server was asked to start and has not reported yet.
  final bool starting;

  /// Whether the server listens.
  final bool running;

  /// The port on 127.0.0.1 while it listens.
  final int? port;

  /// The agents seen since the server started, most recently seen first.
  final List<AgentView> agents;

  /// The last calls and decisions, newest first.
  final List<AgentActivityView> activity;
}

/// What the agent server and the proposals report, for everything in the application that
/// reacts to agents: the review of a proposal, the open editor, the toasts.
final class AgentEvents {
  final StreamController<AgentEventView> _events =
      StreamController<AgentEventView>.broadcast();

  /// The events, as they arrive.
  Stream<AgentEventView> get stream => _events.stream;

  /// Passes [event] on to the listeners.
  void add(AgentEventView event) {
    if (!_events.isClosed) _events.add(event);
  }

  /// Ends the stream.
  void close() => unawaited(_events.close());
}

/// The agent events of the running application.
final agentEventsProvider = Provider<AgentEvents>((ref) {
  final events = AgentEvents();
  ref.onDispose(events.close);
  return events;
});

/// Runs the agent server while the settings say it is on, and tells what it does.
///
/// The server starts when the settings are loaded with the switch on or when it is turned on,
/// and stops when it is turned off or the library it belongs to is replaced. A server that
/// cannot start (the port, a permission) is an error toast and the switch goes back off.
final agentServerProvider =
    NotifierProvider<AgentServerController, AgentServerState>(
      AgentServerController.new,
    );

/// Controller behind [agentServerProvider].
class AgentServerController extends Notifier<AgentServerState> {
  Future<void> _lifecycle = Future.value();
  StreamSubscription<AgentEventView>? _subscription;
  int _generation = 0;
  CoreLibrary? _running;

  @override
  AgentServerState build() {
    final generation = ++_generation;
    final wanted = ref.watch(
      settingsProvider.select((settings) => settings.value?.agents.serverOn),
    );
    if (wanted != true) return AgentServerState.off;
    final library = ref.watch(libraryProvider).value;
    if (library == null) return AgentServerState.off;
    ref.onDispose(() => unawaited(_stop(library)));
    unawaited(_start(library, generation));
    return const AgentServerState(starting: true);
  }

  /// Turns the server on or off in the settings; the server follows.
  void setServerOn(bool on) => ref
      .read(settingsProvider.notifier)
      .change(
        (settings) =>
            settings.copyWith(agents: settings.agents.copyWith(serverOn: on)),
      );

  /// Sets what agents may do.
  void setMode(AgentModeView mode) => ref
      .read(settingsProvider.notifier)
      .change(
        (settings) =>
            settings.copyWith(agents: settings.agents.copyWith(mode: mode)),
      );

  /// Stops the server now, for the application quitting. Completes when it has stopped.
  Future<void> shutDown() {
    final library = _running;
    return library == null ? _lifecycle : _stop(library);
  }

  /// Runs [step] after the earlier starts and stops: the core is told in the order of the calls.
  Future<void> _chain(Future<void> Function() step) {
    final run = _lifecycle.then((_) => step());
    _lifecycle = run.then((_) {}, onError: (Object _) {});
    return run;
  }

  Future<void> _stop(CoreLibrary library) {
    _subscription?.cancel();
    _subscription = null;
    if (_running == library) _running = null;
    return _chain(() async {
      try {
        await library.stopAgentServer();
      } on BridgeError {
        // A server that cannot be told to stop is gone with the library.
      }
    });
  }

  Future<void> _start(CoreLibrary library, int generation) => _chain(() async {
    if (generation != _generation || !ref.mounted) return;
    final reported = Completer<void>();
    void report() {
      if (!reported.isCompleted) reported.complete();
    }

    final folder = ref.read(appConfigProvider).dataFolder;
    _running = library;
    _subscription = library
        .startAgentServer(folder)
        .listen(
          (event) {
            if (generation != _generation) return;
            ref.read(agentEventsProvider).add(event);
            unawaited(_onEvent(library, event));
            report();
          },
          onError: (Object error) {
            report();
            if (generation == _generation) _failed(error);
          },
          onDone: report,
        );
    await reported.future;
  });

  Future<void> _onEvent(CoreLibrary library, AgentEventView event) async {
    switch (event.kind) {
      case AgentEventKindView.serverStopped:
        if (ref.mounted) state = AgentServerState.off;
      case AgentEventKindView.serverStarted ||
          AgentEventKindView.agentConnected ||
          AgentEventKindView.agentDisconnected ||
          AgentEventKindView.activity:
        await _refresh(library);
      case AgentEventKindView.proposalArrived ||
          AgentEventKindView.proposalUpdated ||
          AgentEventKindView.proposalResolved ||
          AgentEventKindView.resumeChanged ||
          AgentEventKindView.resumeCreated ||
          AgentEventKindView.importCreated:
        break;
    }
  }

  Future<void> _refresh(CoreLibrary library) async {
    try {
      final status = await library.agentServerStatus();
      if (!ref.mounted || _running != library) return;
      state = AgentServerState(
        running: status.on_,
        port: status.port,
        agents: status.agents,
        activity: status.activity,
      );
    } on BridgeError {
      // The next event reads the status again.
    }
  }

  void _failed(Object error) {
    final reason = error is BridgeError ? error.message : '$error';
    ref
        .read(appNoticesProvider.notifier)
        .postError(
          tr('The agent server could not start. {reason}', {'reason': reason}),
        );
    setServerOn(false);
  }
}
