import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/app/app_config.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/src/bridge/api/error.dart';

import 'resume_core.dart';

/// The Rust core; the entry point overrides it with the native one, tests with a fake.
final resumeCoreProvider = Provider<ResumeCore>(
  (ref) => throw UnimplementedError('resumeCoreProvider needs an override'),
);

/// The library of the data folder the settings choose, opened once and shared by the library
/// window and the editor. It is opened again when the data folder moves.
///
/// The library is given the settings after it opens and after every change. When the
/// configuration asks for it, an empty library gets the sample resume. Old history and trash are
/// cleared when it opens.
final libraryProvider = FutureProvider<CoreLibrary>((ref) async {
  final config = ref.read(appConfigProvider);
  final folder = await ref.watch(dataFolderProvider.future);
  final library = await ref.read(resumeCoreProvider).openLibrary(folder);
  await library.applySettings(await ref.read(settingsProvider.future));
  ref.listen(settingsProvider, (_, next) {
    final settings = next.value;
    if (settings != null) unawaited(library.applySettings(settings));
  });
  if (config.createSample) await library.createSampleIfEmpty();
  try {
    await library.cleanUp();
  } on BridgeError {
    // Clearing old files is housekeeping; a failure must not keep the library closed.
  }
  return library;
});
