import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:path/path.dart' as p;

import 'settings_controller.dart';

/// The folder PDFs are written to: the one chosen in "Save PDFs to", else `exports` in the
/// data folder.
final pdfFolderProvider = Provider<String>((ref) {
  final chosen = ref.watch(currentSettingsProvider).export_.pdfFolder;
  final data = ref.watch(activeDataFolderProvider);
  return chosen ?? p.join(data, exportsFolderName);
});

/// The folder inside the data folder that exports go to unless the settings say otherwise.
const String exportsFolderName = 'exports';
