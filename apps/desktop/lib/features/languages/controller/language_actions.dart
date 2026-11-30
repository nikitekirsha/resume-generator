import 'package:resume_generator/features/editor/controller/editor_controller.dart';

/// The languages of the open resume, as actions of the editor.
extension LanguageActions on EditorController {
  /// Adds a language, a separate translation of the same resume.
  Future<void> addLanguage(String language) =>
      edit((session) => session.addLanguage(language));

  /// Removes a language and everything written in it.
  Future<void> removeLanguage(String language) =>
      edit((session) => session.removeLanguage(language));

  /// Chooses the languages "Export all versions" includes.
  Future<void> setExportedLanguages(List<String> languages) =>
      edit((session) => session.setExportedLanguages(languages));
}
