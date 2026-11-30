import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/app/app_config.dart';

import 'resume_core.dart';

/// The Rust core; the entry point overrides it with the native one, tests with a fake.
final resumeCoreProvider = Provider<ResumeCore>(
  (ref) => throw UnimplementedError('resumeCoreProvider needs an override'),
);

/// The library of the data folder, opened once and shared by the library window and the editor.
///
/// When the configuration asks for it, an empty library gets the sample resume.
final libraryProvider = FutureProvider<CoreLibrary>((ref) async {
  final config = ref.read(appConfigProvider);
  final library = await ref
      .read(resumeCoreProvider)
      .openLibrary(config.dataFolder);
  if (config.createSample) await library.createSampleIfEmpty();
  return library;
});
