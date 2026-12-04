import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/features/fill_form/model/fill_form_launch.dart';
import 'package:resume_generator/features/page_editing/controller/clipboard_access.dart';
import 'package:resume_generator/src/bridge/api/fill_form.dart';

import 'fill_form_instances.dart';
import 'fill_form_window.dart';

/// What the window of this process lists; the entry point overrides it.
final fillFormLaunchProvider = Provider<FillFormLaunch>(
  (ref) => throw UnimplementedError('fillFormLaunchProvider needs an override'),
);

/// How often the window looks for a changed file and for a request to come to the front.
const Duration fillFormCheckInterval = Duration(seconds: 1);

/// How long a row and the "Copy all as text" button say "Copied".
const Duration fillFormCopiedFor = Duration(milliseconds: 1500);

/// What the Fill a form window shows.
@immutable
final class FillFormState {
  /// A state of the window.
  const FillFormState({
    required this.title,
    required this.versions,
    required this.versionId,
    required this.fields,
    this.jobIndex = 0,
    this.schoolIndex = 0,
    this.keepOnTop = true,
    this.copied,
    this.copiedAll = false,
  });

  /// The title of the resume.
  final String title;

  /// The versions to choose from.
  final List<FormVersionView> versions;

  /// The version whose fields are listed.
  final String versionId;

  /// The fields of that version.
  final FormFieldsView fields;

  /// Which job is listed.
  final int jobIndex;

  /// Which school is listed.
  final int schoolIndex;

  /// Whether the window stays above the others.
  final bool keepOnTop;

  /// The key of the row that was just copied.
  final String? copied;

  /// Whether "Copy all as text" was just pressed.
  final bool copiedAll;

  /// The listed job's fields; empty when the resume has no jobs.
  List<FormFieldView> get job =>
      fields.jobs.isEmpty ? const [] : fields.jobs[jobIndex];

  /// The listed school's fields; empty when the resume has no schools.
  List<FormFieldView> get school =>
      fields.schools.isEmpty ? const [] : fields.schools[schoolIndex];

  /// This state with the given parts replaced.
  FillFormState copyWith({
    String? title,
    List<FormVersionView>? versions,
    String? versionId,
    FormFieldsView? fields,
    int? jobIndex,
    int? schoolIndex,
    bool? keepOnTop,
    String? copied,
    bool clearCopied = false,
    bool? copiedAll,
  }) => FillFormState(
    title: title ?? this.title,
    versions: versions ?? this.versions,
    versionId: versionId ?? this.versionId,
    fields: fields ?? this.fields,
    jobIndex: jobIndex ?? this.jobIndex,
    schoolIndex: schoolIndex ?? this.schoolIndex,
    keepOnTop: keepOnTop ?? this.keepOnTop,
    copied: clearCopied ? null : copied ?? this.copied,
    copiedAll: copiedAll ?? this.copiedAll,
  );
}

/// The keys that name the rows of [FillFormState] for "Copied".
abstract final class FillFormRowKey {
  /// A row of the contact group.
  static String contact(String label) => 'contact:$label';

  /// A row of the job at [index].
  static String job(int index, String label) => 'job:$index:$label';

  /// A row of the school at [index].
  static String school(int index, String label) => 'school:$index:$label';
}

/// The state of the Fill a form window: the resume read without an editing session, the version
/// chosen, the page of jobs and schools, and what was copied.
///
/// The resume file is looked at once a second; when the editor saved a change the fields are
/// read again.
class FillFormController extends AsyncNotifier<FillFormState> {
  late CoreFillForm _form;
  late FillFormLaunch _launch;
  Timer? _checking;
  Timer? _copiedTimer;
  bool _checkRunning = false;

  @override
  Future<FillFormState> build() async {
    _launch = ref.read(fillFormLaunchProvider);
    ref.onDispose(() {
      _checking?.cancel();
      _copiedTimer?.cancel();
    });
    final library = await ref
        .read(resumeCoreProvider)
        .openLibrary(_launch.folder);
    _form = await library.openFillForm(_launch.resumeId);
    final versions = await _form.versions();
    final versionId = _chosen(versions, _launch.versionId);
    final initial = FillFormState(
      title: await _form.name(),
      versions: versions,
      versionId: versionId,
      fields: await _fieldsOf(versionId),
    );
    _checking = Timer.periodic(
      fillFormCheckInterval,
      (_) => unawaited(check()),
    );
    return initial;
  }

  String _chosen(List<FormVersionView> versions, String? wanted) =>
      versions.any((version) => version.id == wanted)
      ? wanted!
      : (versions.isEmpty ? '' : versions.first.id);

  Future<FormFieldsView> _fieldsOf(String versionId) => _form.fields(
    version: versionId.isEmpty ? null : versionId,
    language: _launch.language,
  );

  /// Looks at the resume file and at requests to come to the front; reads the fields again when
  /// the file changed. Runs by itself once a second.
  Future<void> check() async {
    if (_checkRunning) return;
    _checkRunning = true;
    try {
      if (await ref.read(fillFormInstancesProvider).take(_launch.resumeId)) {
        await ref.read(fillFormWindowProvider).bringToFront();
      }
      final current = state.value;
      if (current == null || !await _form.reloadIfChanged()) return;
      final versions = await _form.versions();
      final versionId = _chosen(versions, current.versionId);
      final fields = await _fieldsOf(versionId);
      if (!ref.mounted) return;
      state = AsyncData(
        FillFormState(
          title: await _form.name(),
          versions: versions,
          versionId: versionId,
          fields: fields,
          jobIndex: _clamped(current.jobIndex, fields.jobs.length),
          schoolIndex: _clamped(current.schoolIndex, fields.schools.length),
          keepOnTop: current.keepOnTop,
        ),
      );
    } on Object catch (error, stack) {
      if (ref.mounted) state = AsyncError(error, stack);
    } finally {
      _checkRunning = false;
    }
  }

  static int _clamped(int index, int length) =>
      length == 0 ? 0 : index.clamp(0, length - 1);

  /// Lists the fields of another version, starting at its first job and school.
  Future<void> selectVersion(String versionId) async {
    final current = state.value;
    if (current == null || current.versionId == versionId) return;
    try {
      final fields = await _fieldsOf(versionId);
      if (!ref.mounted) return;
      state = AsyncData(
        current.copyWith(
          versionId: versionId,
          fields: fields,
          jobIndex: 0,
          schoolIndex: 0,
          clearCopied: true,
          copiedAll: false,
        ),
      );
    } on Object catch (error, stack) {
      if (ref.mounted) state = AsyncError(error, stack);
    }
  }

  /// Moves the listed job by [step] (−1 or 1); it stops at the first and the last.
  void stepJob(int step) {
    final current = state.value;
    if (current == null) return;
    state = AsyncData(
      current.copyWith(
        jobIndex: _clamped(current.jobIndex + step, current.fields.jobs.length),
        clearCopied: true,
      ),
    );
  }

  /// Moves the listed school by [step] (−1 or 1); it stops at the first and the last.
  void stepSchool(int step) {
    final current = state.value;
    if (current == null) return;
    state = AsyncData(
      current.copyWith(
        schoolIndex: _clamped(
          current.schoolIndex + step,
          current.fields.schools.length,
        ),
        clearCopied: true,
      ),
    );
  }

  /// Copies [value] and marks the row [key] as copied for a moment.
  Future<void> copy(String key, String value) async {
    await ref.read(clipboardProvider).writeText(value);
    final current = state.value;
    if (current == null || !ref.mounted) return;
    state = AsyncData(current.copyWith(copied: key, copiedAll: false));
    _forgetCopiedSoon();
  }

  /// Copies every field as plain text.
  Future<void> copyAll() async {
    final current = state.value;
    if (current == null) return;
    await ref.read(clipboardProvider).writeText(current.fields.text);
    final after = state.value;
    if (after == null || !ref.mounted) return;
    state = AsyncData(after.copyWith(clearCopied: true, copiedAll: true));
    _forgetCopiedSoon();
  }

  void _forgetCopiedSoon() {
    _copiedTimer?.cancel();
    _copiedTimer = Timer(fillFormCopiedFor, () {
      final current = state.value;
      if (ref.mounted && current != null) {
        state = AsyncData(
          current.copyWith(clearCopied: true, copiedAll: false),
        );
      }
    });
  }

  /// Keeps the window above the others, or stops doing so.
  Future<void> setKeepOnTop(bool value) async {
    await ref.read(fillFormWindowProvider).setAlwaysOnTop(value);
    final current = state.value;
    if (current == null || !ref.mounted) return;
    state = AsyncData(current.copyWith(keepOnTop: value));
  }
}

/// The state of the Fill a form window.
final fillFormControllerProvider =
    AsyncNotifierProvider<FillFormController, FillFormState>(
      FillFormController.new,
      // A resume that cannot be read is shown as it is, not read again behind the user's back.
      retry: (_, _) => null,
    );
