import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/app/app_config.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/src/bridge/api/views.dart';

import 'support/fake_resume_core.dart';

ProviderContainer containerFor(
  FakeResumeCore core, {
  bool createSample = false,
}) {
  final container = ProviderContainer(
    overrides: [
      appConfigProvider.overrideWithValue(
        AppConfig(
          dataFolder: '/data',
          createSample: createSample,
          manageWindow: false,
        ),
      ),
      resumeCoreProvider.overrideWithValue(core),
    ],
  );
  addTearDown(container.dispose);
  return container;
}

void main() {
  test(
    'opening loads the first resume with its page, status and outline',
    () async {
      final core = FakeResumeCore();
      final container = containerFor(core);

      final state = await container.read(editorControllerProvider.future);

      expect(core.openedFolders, ['/data']);
      expect(state.resumeName, 'Data engineer');
      expect(state.scene.pages, hasLength(1));
      expect(state.status, savedStatus);
      expect(state.outline.versions.single.name, 'Senior');
    },
  );

  test(
    'the glyphs of the first page are fetched before the state is published',
    () async {
      final core = FakeResumeCore();
      final container = containerFor(core);

      await container.read(editorControllerProvider.future);

      expect(core.glyphBatches.expand((batch) => batch), hasLength(3));
    },
  );

  test(
    'the sample resume is requested only when the configuration asks for it',
    () async {
      final without = FakeResumeCore();
      await containerFor(without).read(editorControllerProvider.future);
      expect(without.sampleRequested, isFalse);

      final with_ = FakeResumeCore();
      await containerFor(
        with_,
        createSample: true,
      ).read(editorControllerProvider.future);
      expect(with_.sampleRequested, isTrue);
    },
  );

  test('an empty library is reported instead of opening a session', () async {
    final container = containerFor(FakeResumeCore(entries: const []));
    container.listen(editorControllerProvider, (_, _) {});

    await expectLater(
      container.read(editorControllerProvider.future),
      throwsA(isA<NoResumeToOpen>()),
    );
  });

  test('moving a node sends the intent and keeps the undo label', () async {
    final core = FakeResumeCore();
    final container = containerFor(core);
    await container.read(editorControllerProvider.future);
    core.session.nextChange = changeOf(revision: 1, undoLabel: 'Move section');

    await container
        .read(editorControllerProvider.notifier)
        .moveDown('section0001');

    expect(core.session.calls, contains('moveDown section0001'));
    final state = container.read(editorControllerProvider).requireValue;
    expect(state.undoLabel, 'Move section');
    expect(state.redoLabel, isNull);
    expect(state.revision, 1);
  });

  test(
    'an edit that changes the page loads only the glyphs it has not seen',
    () async {
      final core = FakeResumeCore();
      final container = containerFor(core);
      await container.read(editorControllerProvider.future);
      core.glyphBatches.clear();
      core.session
        ..sceneJson = sampleSceneJson(glyphCount: 5)
        ..nextChange = changeOf(revision: 2);

      await container
          .read(editorControllerProvider.notifier)
          .setSharedText('header.name', 'Alexandra');

      final requested = core.glyphBatches
          .expand((batch) => batch)
          .map((request) => request.glyphId);
      expect(requested, unorderedEquals([4, 5]));
      expect(container.read(editorControllerProvider).requireValue.revision, 2);
    },
  );

  test('undo and redo update the labels from the core', () async {
    final core = FakeResumeCore();
    final container = containerFor(core);
    final controller = container.read(editorControllerProvider.notifier);
    await container.read(editorControllerProvider.future);

    core.session.nextChange = changeOf(revision: 3, redoLabel: 'Typing');
    await controller.undo();
    expect(
      container.read(editorControllerProvider).requireValue.redoLabel,
      'Typing',
    );

    core.session.nextChange = changeOf(revision: 4, undoLabel: 'Typing');
    await controller.redo();
    final state = container.read(editorControllerProvider).requireValue;
    expect(state.undoLabel, 'Typing');
    expect(state.redoLabel, isNull);
    expect(core.session.calls, containsAllInOrder(['undo', 'redo']));
  });

  test(
    'the autosave timer asks the core to flush and publishes a new status',
    () async {
      final core = FakeResumeCore();
      final container = containerFor(core);
      await container.read(editorControllerProvider.future);

      core.session.status = const StatusBarView(
        save: SaveStatusView(state: SaveState.saving),
        pages: 1,
        words: 195,
        screeningScore: 92,
      );
      await Future<void>.delayed(autosaveInterval * 3);

      expect(core.session.calls, contains('flushIfDue'));
      expect(
        container.read(editorControllerProvider).requireValue.status.save.state,
        SaveState.saving,
      );
    },
  );
}
