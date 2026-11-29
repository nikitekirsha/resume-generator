import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'resume_core.dart';

/// The Rust core; the entry point overrides it with the native one, tests with a fake.
final resumeCoreProvider = Provider<ResumeCore>(
  (ref) => throw UnimplementedError('resumeCoreProvider needs an override'),
);
