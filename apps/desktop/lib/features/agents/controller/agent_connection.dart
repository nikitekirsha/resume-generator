import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/app/app_config.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/src/bridge/api/agents.dart';

/// The command line an agent's configuration needs to reach this app, or `null` when the bridge
/// program cannot be found. A development build also passes the folder it keeps its data in,
/// because the agent server writes its connection file there.
final agentBridgeCommandProvider = FutureProvider<BridgeCommandView?>((ref) {
  final config = ref.read(appConfigProvider);
  return ref
      .read(resumeCoreProvider)
      .agentBridgeCommand(
        appExecutable: Platform.resolvedExecutable,
        developmentFolder: kDebugMode ? config.dataFolder : null,
        searchFrom: Directory.current.path,
      );
});
